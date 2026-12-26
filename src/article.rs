use crate::mdict::resource_key;
use gpui::{
    FontStyle, FontWeight, HighlightStyle, Hsla, RenderImage, StrikethroughStyle, UnderlineStyle,
    px, rgba,
};
use simplecss::{
    AttributeOperator, Declaration, DeclarationTokenizer, Element, PseudoClass, StyleSheet,
};
use std::{collections::HashMap, io, ops::Range, str::FromStr, sync::Arc};
use tl::{HTMLTag, Node, NodeHandle, Parser};

const MAX_CSS_BYTES: usize = 512 << 10;
const MAX_CSS_RULES: usize = 4096;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct BlockStyle {
    pub font_size: Option<f32>,
    pub serif: bool,
    pub background: Option<Hsla>,
    pub border_left: Option<(f32, Hsla)>,
    pub border_color: Option<Hsla>,
    pub border_radius: f32,
    pub box_group: Option<u32>,
    pub indent: u8,
    pub list_marker: Option<String>,
    pub links: Vec<(Range<usize>, String)>,
}

pub enum Block {
    Notice(String),
    Text(String, Vec<(Range<usize>, HighlightStyle)>, BlockStyle),
    Divider(Option<Hsla>),
    Picture(Arc<RenderImage>, f32, f32),
    Sound(String),
}

#[derive(Default)]
pub struct Article(pub Vec<Block>);

impl Article {
    pub fn message(text: String) -> Self {
        Self(vec![Block::Notice(text)])
    }
    pub fn ready(&self) -> bool {
        !matches!(self.0.as_slice(), [Block::Notice(_)])
    }
    pub fn plain_text(&self) -> String {
        self.0
            .iter()
            .filter_map(|block| match block {
                Block::Text(text, _, _) => Some(text.as_str()),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join("\n")
    }
    pub fn first_sound(&self) -> Option<&str> {
        self.0.iter().find_map(|block| match block {
            Block::Sound(key) => Some(key.as_str()),
            _ => None,
        })
    }
}

fn attr<'a>(tag: &'a HTMLTag<'_>, key: &'a str) -> Option<&'a str> {
    std::str::from_utf8(tag.attributes().get(key)??.as_bytes()).ok()
}

fn hidden(name: &str) -> bool {
    matches!(
        name,
        "style"
            | "script"
            | "link"
            | "iframe"
            | "object"
            | "embed"
            | "template"
            | "noscript"
            | "head"
            | "title"
    )
}

pub fn plain(html: &str) -> String {
    let Ok(dom) = tl::parse(html, Default::default()) else {
        return String::new();
    };
    let mut text = String::new();
    let mut stack: Vec<_> = dom.children().iter().rev().copied().collect();
    while let Some(handle) = stack.pop() {
        match handle.get(dom.parser()) {
            Some(Node::Raw(bytes)) => {
                let raw = bytes.as_utf8_str();
                for word in html_escape::decode_html_entities(&raw).split_whitespace() {
                    if !text.is_empty() {
                        text.push(' ');
                    }
                    text.extend(word.chars().take(2048));
                    if text.len() >= 2048 {
                        return text;
                    }
                }
            }
            Some(Node::Tag(tag)) if !hidden(&tag.name().as_utf8_str().to_ascii_lowercase()) => {
                stack.extend(tag.children().top().as_slice().iter().rev().copied());
            }
            _ => (),
        }
    }
    text
}

type Relations = (Option<NodeHandle>, Option<NodeHandle>);

#[derive(Clone, Copy)]
struct CssNode<'a, 'b> {
    handle: NodeHandle,
    parser: &'a Parser<'b>,
    relations: &'a [Relations],
}

impl Element for CssNode<'_, '_> {
    fn parent_element(&self) -> Option<Self> {
        Some(Self {
            handle: self.relations[self.handle.get_inner() as usize].0?,
            ..*self
        })
    }
    fn prev_sibling_element(&self) -> Option<Self> {
        Some(Self {
            handle: self.relations[self.handle.get_inner() as usize].1?,
            ..*self
        })
    }
    fn has_local_name(&self, name: &str) -> bool {
        self.handle
            .get(self.parser)
            .and_then(Node::as_tag)
            .is_some_and(|tag| tag.name().as_bytes().eq_ignore_ascii_case(name.as_bytes()))
    }
    fn attribute_matches(&self, name: &str, op: AttributeOperator<'_>) -> bool {
        self.handle
            .get(self.parser)
            .and_then(Node::as_tag)
            .and_then(|tag| attr(tag, name))
            .is_some_and(|val| match (name, op) {
                ("class", AttributeOperator::Contains(expected)) => {
                    val.split_ascii_whitespace().any(|item| item == expected)
                }
                _ => op.matches(val),
            })
    }
    fn pseudo_class_matches(&self, class: PseudoClass<'_>) -> bool {
        match class {
            PseudoClass::FirstChild => self.prev_sibling_element().is_none(),
            PseudoClass::Link => {
                self.has_local_name("a")
                    && self.attribute_matches("href", AttributeOperator::Exists)
            }
            PseudoClass::Lang(lang) => {
                let mut current = Some(*self);
                while let Some(node) = current {
                    if let Some(value) = node
                        .handle
                        .get(node.parser)
                        .and_then(Node::as_tag)
                        .and_then(|tag| attr(tag, "lang"))
                    {
                        let value = value.to_ascii_lowercase();
                        let target = lang.to_ascii_lowercase();
                        return value == target
                            || value
                                .strip_prefix(&target)
                                .is_some_and(|rest| rest.starts_with('-'));
                    }
                    current = node.parent_element();
                }
                false
            }
            _ => false,
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum ParsedColor {
    Color(Hsla),
    Transparent,
}

fn resolve_vars(value: &str, vars: &HashMap<String, String>, depth: u8) -> String {
    if depth >= 4 || !value.contains("var(") {
        return value.to_owned();
    }
    let mut out = String::with_capacity(value.len());
    let mut rest = value;
    while let Some(idx) = rest.find("var(") {
        out.push_str(&rest[..idx]);
        let after = &rest[idx + 4..];
        let mut parens = 1usize;
        let mut end = None;
        for (offset, ch) in after.char_indices() {
            match ch {
                '(' => parens += 1,
                ')' => {
                    parens -= 1;
                    if parens == 0 {
                        end = Some(offset);
                        break;
                    }
                }
                _ => (),
            }
        }
        let Some(end) = end else {
            out.push_str(&rest[idx..]);
            return out;
        };
        let inner = after[..end].trim();
        let (name, fallback) = match inner.split_once(',') {
            Some((n, f)) => (n.trim(), Some(f.trim())),
            None => (inner, None),
        };
        if let Some(resolved) = vars.get(name) {
            out.push_str(&resolve_vars(resolved, vars, depth + 1));
        } else if let Some(fb) = fallback {
            out.push_str(&resolve_vars(fb, vars, depth + 1));
        }
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    out
}

fn parse_color_token(raw: &str) -> Option<ParsedColor> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.eq_ignore_ascii_case("transparent") {
        return Some(ParsedColor::Transparent);
    }
    let color = trimmed.parse::<svgtypes::Color>().ok()?;
    if color.alpha == 0 {
        return Some(ParsedColor::Transparent);
    }
    Some(ParsedColor::Color(
        rgba(u32::from_be_bytes([
            color.red,
            color.green,
            color.blue,
            color.alpha,
        ]))
        .into(),
    ))
}

fn split_css_tokens(input: &str) -> Vec<&str> {
    let mut tokens = Vec::new();
    let mut depth = 0usize;
    let mut start = None;
    for (idx, ch) in input.char_indices() {
        match ch {
            '(' => {
                if start.is_none() {
                    start = Some(idx);
                }
                depth += 1;
            }
            ')' => {
                depth = depth.saturating_sub(1);
            }
            c if c.is_ascii_whitespace() && depth == 0 => {
                if let Some(s) = start.take() {
                    tokens.push(&input[s..idx]);
                }
            }
            _ => {
                if start.is_none() {
                    start = Some(idx);
                }
            }
        }
    }
    if let Some(s) = start {
        tokens.push(&input[s..]);
    }
    tokens
}

fn gradient_color(token: &str) -> Option<ParsedColor> {
    let open = token.find('(')?;
    let close = token.rfind(')')?;
    if close <= open {
        return None;
    }
    let inner = &token[open + 1..close];
    let mut depth = 0usize;
    let mut part_start = 0usize;
    let mut parts = Vec::new();
    for (idx, ch) in inner.char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                parts.push(inner[part_start..idx].trim());
                part_start = idx + 1;
            }
            _ => (),
        }
    }
    parts.push(inner[part_start..].trim());
    for part in parts {
        for piece in split_css_tokens(part) {
            if let Some(ParsedColor::Color(color)) = parse_color_token(piece) {
                return Some(ParsedColor::Color(color));
            }
        }
    }
    None
}

fn parse_background(raw: &str) -> Option<ParsedColor> {
    if let Some(color) = parse_color_token(raw) {
        return Some(color);
    }
    let mut saw_clear = false;
    for token in split_css_tokens(raw) {
        if token.eq_ignore_ascii_case("none") || token.eq_ignore_ascii_case("transparent") {
            saw_clear = true;
            continue;
        }
        if let Some(color) = parse_color_token(token) {
            return Some(color);
        }
        let lower = token.to_ascii_lowercase();
        if (lower.starts_with("linear-gradient(") || lower.starts_with("radial-gradient("))
            && let Some(color) = gradient_color(token)
        {
            return Some(color);
        }
    }
    saw_clear.then_some(ParsedColor::Transparent)
}

fn parse_length_px(raw: &str, base: f32) -> Option<f32> {
    let raw = raw.trim().to_ascii_lowercase();
    if let Some(num) = raw.strip_suffix("px") {
        num.parse::<f32>().ok()
    } else if let Some(num) = raw.strip_suffix("pt") {
        num.parse::<f32>().ok().map(|v| v * 1.3333)
    } else if let Some(num) = raw.strip_suffix("rem") {
        num.parse::<f32>().ok().map(|v| v * 14.0)
    } else if let Some(num) = raw.strip_suffix("em") {
        num.parse::<f32>().ok().map(|v| v * base)
    } else if let Some(num) = raw.strip_suffix('%') {
        num.parse::<f32>().ok().map(|v| v * base / 100.0)
    } else if raw == "0" {
        Some(0.0)
    } else {
        None
    }
}

fn parse_font_size(raw: &str, inherited: f32) -> Option<f32> {
    let raw = raw.trim().to_ascii_lowercase();
    let size = match raw.as_str() {
        "xx-small" => 11.0,
        "x-small" => 11.5,
        "small" => 12.5,
        "medium" => 14.0,
        "large" => 16.0,
        "x-large" => 18.5,
        "xx-large" => 22.0,
        "smaller" => inherited * 0.88,
        "larger" => inherited * 1.15,
        _ => parse_length_px(&raw, inherited)?,
    };
    Some(size.clamp(11.0, 24.0))
}

fn parse_border(raw: &str) -> Option<Option<(f32, Hsla)>> {
    let trimmed = raw.trim();
    if trimmed.eq_ignore_ascii_case("none") || trimmed == "0" {
        return Some(None);
    }
    let mut width = 1.0f32;
    let mut color = None;
    let mut saw_none = false;
    for token in split_css_tokens(trimmed) {
        if token.eq_ignore_ascii_case("none") || token.eq_ignore_ascii_case("hidden") {
            saw_none = true;
            continue;
        }
        if token.eq_ignore_ascii_case("thin") {
            width = 1.0;
        } else if token.eq_ignore_ascii_case("medium") {
            width = 2.0;
        } else if token.eq_ignore_ascii_case("thick") {
            width = 3.0;
        } else if let Some(w) = parse_length_px(token, 14.0) {
            width = w;
        } else if let Some(ParsedColor::Color(c)) = parse_color_token(token) {
            color = Some(c);
        }
    }
    if saw_none || width <= 0.0 {
        return Some(None);
    }
    color.map(|c| Some((width.clamp(1.0, 5.0), c)))
}

fn strip_css_comments(css: &str) -> String {
    let mut out = String::with_capacity(css.len());
    let mut rest = css;
    while let Some(start) = rest.find("/*") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        if let Some(end) = after.find("*/") {
            rest = &after[end + 2..];
        } else {
            return out;
        }
    }
    out.push_str(rest);
    out
}

fn parse_raw_declarations(body: &str) -> impl Iterator<Item = (&str, &str)> {
    body.split(';').filter_map(|part| {
        let (name, value) = part.split_once(':')?;
        let name = name.trim();
        let value = value.trim();
        (!name.is_empty() && !value.is_empty()).then_some((name, value))
    })
}

fn preprocess_css(raw_css: &str) -> (String, HashMap<String, String>) {
    let clean = strip_css_comments(raw_css);
    let mut vars = HashMap::new();
    let mut rewritten = String::with_capacity(clean.len());
    let mut rest = clean.as_str();
    while let Some(open) = rest.find('{') {
        let header = &rest[..open];
        let after = &rest[open + 1..];
        let mut depth = 1usize;
        let mut close = None;
        for (idx, ch) in after.char_indices() {
            match ch {
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        close = Some(idx);
                        break;
                    }
                }
                _ => (),
            }
        }
        let Some(close) = close else {
            rewritten.push_str(rest);
            break;
        };
        let body = &after[..close];
        if body.contains('{') || header.trim_start().starts_with('@') {
            // Skip nested at-rules (@media, @keyframes, etc.) so dark-mode overrides
            // don't leak onto our light article surface.
            rest = &after[close + 1..];
            continue;
        }
        let selector = header.trim();
        let is_root = selector.split(',').any(|sel| {
            let s = sel.trim();
            s.eq_ignore_ascii_case(":root")
                || s.eq_ignore_ascii_case("html")
                || s.eq_ignore_ascii_case("body")
                || s == "*"
        });
        let mut kept_decls = String::new();
        for (name, value) in parse_raw_declarations(body) {
            if name.starts_with("--") {
                if is_root || !vars.contains_key(name) {
                    let trimmed = value.strip_suffix("!important").unwrap_or(value).trim();
                    vars.insert(name.to_owned(), trimmed.to_owned());
                }
            } else {
                kept_decls.push_str(name);
                kept_decls.push(':');
                kept_decls.push_str(value);
                kept_decls.push(';');
            }
        }
        if !kept_decls.is_empty() {
            rewritten.push_str(header);
            rewritten.push('{');
            rewritten.push_str(&kept_decls);
            rewritten.push('}');
        }
        rest = &after[close + 1..];
    }
    if !vars.is_empty() && rewritten.contains("var(") {
        rewritten = resolve_vars(&rewritten, &vars, 0);
    }
    (rewritten, vars)
}

#[derive(Clone, Copy, PartialEq)]
enum Flow {
    Inline,
    Separated,
    Block,
    Hidden,
}

struct NodeVisual {
    flow: Flow,
    margin: [bool; 2],
    padding: [bool; 2],
    font_size: Option<f32>,
    serif: bool,
    own_bg: Option<Option<Hsla>>,
    border_left: Option<Option<(f32, Hsla)>>,
    border_color: Option<Option<Hsla>>,
    border_radius: Option<f32>,
    decoration_color: Option<Hsla>,
}

impl NodeVisual {
    fn new(name: &str, tag: &HTMLTag<'_>) -> Self {
        let classes = attr(tag, "class").unwrap_or("").split_ascii_whitespace();
        let has = |names: &[&str]| {
            classes
                .clone()
                .any(|class| names.iter().any(|name| class.eq_ignore_ascii_case(name)))
        };
        let flow = match name {
            "p" | "div" | "section" | "article" | "li" | "ul" | "ol" | "h1" | "h2" | "h3"
            | "h4" | "h5" | "h6" | "br" | "hr" | "tr" | "dt" | "dd" | "blockquote" | "header"
            | "aside" | "figcaption" | "summary" => Flow::Block,
            "td" | "th" => Flow::Separated,
            "span"
                if has(&[
                    "sense",
                    "exa",
                    "example",
                    "exponent",
                    "subhead",
                    "secheading",
                ]) =>
            {
                Flow::Block
            }
            "span"
                if has(&[
                    "hwd",
                    "hyphenation",
                    "pos",
                    "gram",
                    "pron",
                    "lexunit",
                    "signpost",
                    "def",
                    "label",
                ]) =>
            {
                Flow::Separated
            }
            _ => Flow::Inline,
        };
        let font_size = match name {
            "h1" => Some(20.0),
            "h2" => Some(17.5),
            "h3" => Some(16.0),
            "h4" => Some(14.5),
            "h5" | "h6" => Some(13.5),
            "small" => Some(12.0),
            _ => None,
        };
        let serif = matches!(name, "h1" | "h2" | "h3" | "h4");
        let border_left = (name == "blockquote").then(|| Some((3.0, rgba(0x9eb0_a5ff).into())));
        Self {
            flow,
            margin: [false; 2],
            padding: [false; 2],
            font_size,
            serif,
            own_bg: None,
            border_left,
            border_color: None,
            border_radius: None,
            decoration_color: None,
        }
    }

    fn apply_decl(
        &mut self,
        style: &mut HighlightStyle,
        vars: &mut HashMap<String, String>,
        inherited_size: f32,
        name: &str,
        raw_value: &str,
    ) {
        if name.starts_with("--") {
            vars.insert(name.to_owned(), raw_value.trim().to_owned());
            return;
        }
        let resolved = resolve_vars(raw_value, vars, 0);
        let value = resolved.trim();
        match name {
            "color" => match parse_color_token(value) {
                Some(ParsedColor::Color(color)) => style.color = Some(color),
                Some(ParsedColor::Transparent) => style.color = Some(rgba(0x0000_0000).into()),
                None => (),
            },
            "background-color" => match parse_color_token(value) {
                Some(ParsedColor::Color(color)) => self.own_bg = Some(Some(color)),
                Some(ParsedColor::Transparent) => self.own_bg = Some(None),
                None => (),
            },
            "background" => match parse_background(value) {
                Some(ParsedColor::Color(color)) => self.own_bg = Some(Some(color)),
                Some(ParsedColor::Transparent) => self.own_bg = Some(None),
                None => (),
            },
            "font-weight" => {
                let lower = value.to_ascii_lowercase();
                style.font_weight = Some(
                    if matches!(
                        lower.as_str(),
                        "bold" | "bolder" | "600" | "700" | "800" | "900"
                    ) {
                        FontWeight::BOLD
                    } else if lower == "500" {
                        FontWeight::MEDIUM
                    } else {
                        FontWeight::NORMAL
                    },
                );
            }
            "font-style" => {
                let lower = value.to_ascii_lowercase();
                style.font_style = Some(if matches!(lower.as_str(), "italic" | "oblique") {
                    FontStyle::Italic
                } else {
                    FontStyle::Normal
                });
            }
            "font-size" => {
                if let Some(size) = parse_font_size(value, inherited_size) {
                    self.font_size = Some(size);
                }
            }
            "text-decoration-color" => {
                if let Some(ParsedColor::Color(color)) = parse_color_token(value) {
                    self.decoration_color = Some(color);
                    if let Some(u) = &mut style.underline {
                        u.color = Some(color);
                    }
                    if let Some(s) = &mut style.strikethrough {
                        s.color = Some(color);
                    }
                }
            }
            "text-decoration" | "text-decoration-line" => {
                let mut color = self.decoration_color;
                let mut has_underline = false;
                let mut has_strike = false;
                let mut is_none = false;
                for token in split_css_tokens(value) {
                    let lower = token.to_ascii_lowercase();
                    match lower.as_str() {
                        "none" => is_none = true,
                        "underline" => has_underline = true,
                        "line-through" => has_strike = true,
                        _ => {
                            if let Some(ParsedColor::Color(c)) = parse_color_token(token) {
                                color = Some(c);
                            }
                        }
                    }
                }
                if is_none {
                    style.underline = None;
                    style.strikethrough = None;
                } else {
                    if has_underline {
                        style.underline = Some(UnderlineStyle {
                            thickness: px(1.),
                            color,
                            wavy: false,
                        });
                    }
                    if has_strike {
                        style.strikethrough = Some(StrikethroughStyle {
                            thickness: px(1.),
                            color,
                        });
                    }
                }
            }
            "opacity" => {
                if let Ok(opacity) = value.parse::<f32>() {
                    let opacity = opacity.clamp(0.0, 1.0);
                    style.fade_out = (opacity < 0.99).then_some((1.0 - opacity).clamp(0.0, 0.85));
                }
            }
            "border-left" => {
                if let Some(parsed) = parse_border(value) {
                    self.border_left = Some(parsed);
                }
            }
            "border-left-color" => {
                if let Some(ParsedColor::Color(color)) = parse_color_token(value) {
                    let width = self.border_left.flatten().map_or(3.0, |(w, _)| w);
                    self.border_left = Some(Some((width, color)));
                }
            }
            "border" => {
                if let Some(parsed) = parse_border(value) {
                    self.border_color = Some(parsed.map(|(_, c)| c));
                }
            }
            "border-color" => {
                if let Some(ParsedColor::Color(color)) = parse_color_token(value) {
                    self.border_color = Some(Some(color));
                }
            }
            "border-radius" => {
                if let Some(first) = value.split_ascii_whitespace().next()
                    && let Some(r) = parse_length_px(first, 14.0)
                {
                    self.border_radius = Some(r.clamp(0.0, 12.0));
                }
            }
            "display" => {
                self.flow = match value.to_ascii_lowercase().as_str() {
                    "none" => Flow::Hidden,
                    "block" | "list-item" | "flex" | "grid" | "table" | "table-row"
                    | "flow-root" => Flow::Block,
                    "inline-block" | "inline-flex" | "inline-grid" | "table-cell" => {
                        Flow::Separated
                    }
                    "inline" | "contents" => Flow::Inline,
                    _ => return,
                };
            }
            _ => {
                let (property, side) = name.split_once('-').unwrap_or((name, ""));
                let edges = match property {
                    "margin" => &mut self.margin,
                    "padding" => &mut self.padding,
                    _ => return,
                };
                let mut values = value.split_ascii_whitespace().map(|value| {
                    svgtypes::Length::from_str(value).is_ok_and(|length| length.number > 0.)
                        || value
                            .strip_suffix("rem")
                            .and_then(|n| n.parse::<f32>().ok())
                            .is_some_and(|n| n > 0.)
                });
                let Some(first) = values.next() else {
                    return;
                };
                match side {
                    "left" | "inline-start" => edges[0] = first,
                    "right" | "inline-end" => edges[1] = first,
                    "inline" => *edges = [first, values.next().unwrap_or(first)],
                    "" => {
                        let right = values.next().unwrap_or(first);
                        let left = values.nth(1).unwrap_or(right);
                        *edges = [left, right];
                    }
                    _ => (),
                }
            }
        }
    }
}

#[derive(Clone, Copy)]
enum ListKind {
    Unordered,
    Ordered(usize),
}

struct Layout<'a, F> {
    sheet: StyleSheet<'a>,
    fetch: F,
    article: Article,
    text: String,
    pending_gap: bool,
    runs: Vec<(Range<usize>, HighlightStyle)>,
    current_links: Vec<(Range<usize>, String)>,
    current_block: BlockStyle,
    pending_marker: Option<String>,
    list_stack: Vec<ListKind>,
    next_box_group: u32,
    image_bytes: usize,
    pixels: usize,
}

impl<F: FnMut(&str, usize) -> Option<Vec<u8>>> Layout<'_, F> {
    fn flush(&mut self) {
        self.pending_gap = false;
        if !self.text.trim().is_empty() {
            let mut block = std::mem::take(&mut self.current_block);
            block.links = std::mem::take(&mut self.current_links);
            if block.list_marker.is_none() {
                block.list_marker = self.pending_marker.take();
            }
            self.article.0.push(Block::Text(
                std::mem::take(&mut self.text),
                std::mem::take(&mut self.runs),
                block,
            ));
        } else {
            self.text.clear();
            self.runs.clear();
            self.current_links.clear();
        }
    }

    fn append(
        &mut self,
        raw: &str,
        style: HighlightStyle,
        block_ctx: &BlockStyle,
        active_link: Option<&str>,
    ) {
        let decoded = html_escape::decode_html_entities(raw);
        if self.text.is_empty() && !decoded.trim().is_empty() {
            self.current_block = block_ctx.clone();
            if self.current_block.list_marker.is_none() {
                self.current_block.list_marker = self.pending_marker.take();
            }
        }
        if let Some(first) = decoded.chars().next()
            && std::mem::take(&mut self.pending_gap)
            && !first.is_whitespace()
            && !",.;:!?)]}’'，。；：！？、）】".contains(first)
            && self
                .text
                .chars()
                .next_back()
                .is_some_and(|last| !last.is_whitespace() && !"([{‘（【".contains(last))
        {
            self.text.push(' ');
        }
        let start = self.text.len();
        for ch in decoded.chars() {
            if ch.is_ascii_whitespace() {
                if !self.text.is_empty() && !self.text.ends_with(' ') {
                    self.text.push(' ');
                }
            } else {
                self.text.push(ch);
            }
        }
        if start != self.text.len() {
            let range = start..self.text.len();
            self.runs.push((range.clone(), style));
            if let Some(target) = active_link {
                if let Some(last) = self.current_links.last_mut()
                    && last.1 == target
                    && last.0.end == range.start
                {
                    last.0.end = range.end;
                } else {
                    self.current_links.push((range, target.to_owned()));
                }
            }
        }
    }

    fn image(&mut self, tag: &HTMLTag<'_>) -> Option<Block> {
        let key = resource_key(attr(tag, "src")?)?;
        let data = (self.fetch)(&key, (8 << 20).min((24 << 20usize) - self.image_bytes))?;
        use image::{ImageFormat, ImageReader};
        let format = image::guess_format(&data).ok()?;
        if !matches!(
            format,
            ImageFormat::Png
                | ImageFormat::Jpeg
                | ImageFormat::WebP
                | ImageFormat::Gif
                | ImageFormat::Bmp
        ) {
            return None;
        }
        let reader = || ImageReader::with_format(std::io::Cursor::new(&data), format);
        let (width, height) = reader().into_dimensions().ok()?;
        let pixels = (width as usize).checked_mul(height as usize)?;
        if pixels == 0 || pixels > 12_000_000 || self.pixels + pixels > 20_000_000 {
            return None;
        }
        self.pixels += pixels;
        self.image_bytes += data.len();
        let scale = (attr(tag, "width")
            .and_then(|s| s.parse::<u32>().ok())
            .unwrap_or(width)
            .clamp(1, 480) as f32
            / width as f32)
            .min(280. / height as f32);
        let mut pixels = reader().decode().ok()?.into_rgba8();
        for pixel in pixels.as_chunks_mut::<4>().0 {
            pixel.swap(0, 2);
        }
        Some(Block::Picture(
            Arc::new(RenderImage::new([image::Frame::new(pixels)])),
            width as f32 * scale,
            height as f32 * scale,
        ))
    }

    #[allow(clippy::too_many_arguments)]
    fn visit(
        &mut self,
        node: CssNode<'_, '_>,
        mut style: HighlightStyle,
        block_ctx: &BlockStyle,
        vars: &HashMap<String, String>,
        active_link: Option<&str>,
        depth: usize,
    ) {
        if depth > 64 {
            return;
        }
        let Some(raw) = node.handle.get(node.parser) else {
            return;
        };
        let tag = match raw {
            Node::Raw(bytes) => {
                self.append(&bytes.as_utf8_str(), style, block_ctx, active_link);
                return;
            }
            Node::Tag(tag) => tag,
            _ => return,
        };
        let name = tag.name().as_utf8_str().to_ascii_lowercase();
        if hidden(&name) || tag.attributes().contains("hidden") {
            return;
        }

        let mut visual = NodeVisual::new(&name, tag);
        let mut local_vars = vars.clone();
        let inherited_size = block_ctx.font_size.unwrap_or(14.0);
        let inherited_bg = style.background_color;

        match name.as_str() {
            "b" | "strong" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "th" | "dt" => {
                style.font_weight = Some(FontWeight::BOLD);
            }
            "i" | "em" | "cite" => style.font_style = Some(FontStyle::Italic),
            "u" | "ins" => {
                style.underline = Some(UnderlineStyle {
                    thickness: px(1.),
                    color: None,
                    wavy: false,
                });
            }
            "s" | "del" | "strike" => {
                style.strikethrough = Some(StrikethroughStyle {
                    thickness: px(1.),
                    color: None,
                });
            }
            "mark" => {
                visual.own_bg = Some(Some(rgba(0xf6e2_b3ff).into()));
                if style.color.is_none() {
                    style.color = Some(rgba(0x1f24_21ff).into());
                }
            }
            "code" | "kbd" => {
                visual.own_bg = Some(Some(rgba(0xefec_e4ff).into()));
            }
            "font" => {
                if let Some(color) = attr(tag, "color") {
                    visual.apply_decl(&mut style, &mut local_vars, inherited_size, "color", color);
                }
            }
            _ => (),
        }
        if let Some(bgcolor) = attr(tag, "bgcolor") {
            visual.apply_decl(
                &mut style,
                &mut local_vars,
                inherited_size,
                "background-color",
                bgcolor,
            );
        }

        let entry_link = if name == "a" {
            attr(tag, "href")
                .and_then(|href| href.strip_prefix("entry://"))
                .and_then(|raw| {
                    let target = raw.split('#').next().unwrap_or(raw).trim();
                    let decoded = percent_encoding::percent_decode_str(target)
                        .decode_utf8()
                        .ok()?;
                    let cleaned = decoded.trim();
                    (!cleaned.is_empty()).then(|| cleaned.to_owned())
                })
        } else {
            None
        };
        if entry_link.is_some() {
            style.color = Some(rgba(0x4a64_84ff).into());
            style.underline = Some(UnderlineStyle {
                thickness: px(1.),
                color: Some(rgba(0xafc2_d6ff).into()),
                wavy: false,
            });
        }

        let mut matched: Vec<([u8; 3], usize, &[Declaration<'_>])> = Vec::new();
        for (order, rule) in self.sheet.rules.iter().enumerate() {
            if rule.selector.matches(&node) {
                matched.push((rule.selector.specificity(), order, &rule.declarations));
            }
        }
        matched.sort_by_key(|(spec, order, _)| (*spec, *order));
        let inline_decls: Vec<Declaration<'_>> =
            DeclarationTokenizer::from(attr(tag, "style").unwrap_or("")).collect();

        // Standard CSS cascade:
        // 1. Normal stylesheet rules (specificity, order)
        // 2. Normal inline style declarations
        // 3. !important stylesheet rules (specificity, order)
        // 4. !important inline style declarations
        for (_, _, decls) in &matched {
            for decl in *decls {
                if !decl.important {
                    visual.apply_decl(
                        &mut style,
                        &mut local_vars,
                        inherited_size,
                        decl.name,
                        decl.value,
                    );
                }
            }
        }
        for decl in &inline_decls {
            if !decl.important {
                visual.apply_decl(
                    &mut style,
                    &mut local_vars,
                    inherited_size,
                    decl.name,
                    decl.value,
                );
            }
        }
        for (_, _, decls) in &matched {
            for decl in *decls {
                if decl.important {
                    visual.apply_decl(
                        &mut style,
                        &mut local_vars,
                        inherited_size,
                        decl.name,
                        decl.value,
                    );
                }
            }
        }
        for decl in &inline_decls {
            if decl.important {
                visual.apply_decl(
                    &mut style,
                    &mut local_vars,
                    inherited_size,
                    decl.name,
                    decl.value,
                );
            }
        }

        if visual.flow == Flow::Hidden {
            return;
        }

        if name == "hr" {
            self.flush();
            let divider_color = visual
                .border_color
                .flatten()
                .or_else(|| visual.own_bg.flatten());
            self.article.0.push(Block::Divider(divider_color));
            return;
        }

        let mut next_block = block_ctx.clone();
        if let Some(size) = visual.font_size {
            next_block.font_size = Some(size);
        }
        if visual.serif {
            next_block.serif = true;
        }

        let is_block = visual.flow == Flow::Block;
        if is_block {
            let mut starts_box = false;
            if let Some(bg) = visual.own_bg {
                next_block.background = bg;
                starts_box |= bg.is_some();
            }
            if let Some(border_left) = visual.border_left {
                next_block.border_left = border_left;
                starts_box |= border_left.is_some();
            }
            if let Some(border_color) = visual.border_color {
                next_block.border_color = border_color;
                starts_box |= border_color.is_some();
            }
            if let Some(radius) = visual.border_radius {
                next_block.border_radius = radius;
            }
            if starts_box {
                self.next_box_group = self.next_box_group.wrapping_add(1).max(1);
                next_block.box_group = Some(self.next_box_group);
            }
            if name == "blockquote" || name == "dd" {
                next_block.indent = next_block.indent.saturating_add(1).min(4);
            }
        } else if let Some(bg) = visual.own_bg {
            style.background_color = bg;
        }

        let separated = visual.flow == Flow::Separated || style.background_color != inherited_bg;
        if is_block {
            self.flush();
        } else if separated || visual.margin[0] || visual.padding[0] {
            self.pending_gap = true;
        }

        if name == "img" {
            self.flush();
            let picture = self.image(tag).unwrap_or_else(|| {
                Block::Text(
                    format!("[{}]", attr(tag, "alt").unwrap_or("Image unavailable")),
                    vec![],
                    BlockStyle::default(),
                )
            });
            self.article.0.push(picture);
            return;
        }
        let sound = match name.as_str() {
            "a" => attr(tag, "href").and_then(|href| href.strip_prefix("sound://")),
            "audio" | "source" => attr(tag, "src"),
            _ => None,
        };
        if let Some(sound) = sound {
            self.flush();
            if let Some(key) = resource_key(sound) {
                self.article.0.push(Block::Sound(key));
            }
            return;
        }

        let pushed_list = match name.as_str() {
            "ul" => {
                self.list_stack.push(ListKind::Unordered);
                next_block.indent = next_block.indent.saturating_add(1).min(4);
                true
            }
            "ol" => {
                self.list_stack.push(ListKind::Ordered(0));
                next_block.indent = next_block.indent.saturating_add(1).min(4);
                true
            }
            _ => false,
        };
        if name == "li" {
            let marker = match self.list_stack.last_mut() {
                Some(ListKind::Ordered(n)) => {
                    *n += 1;
                    format!("{n}.")
                }
                _ => "•".to_owned(),
            };
            self.pending_marker = Some(marker);
        }

        let link_target = entry_link.as_deref().or(active_link);
        for child in tag.children().top().iter() {
            self.visit(
                CssNode {
                    handle: *child,
                    ..node
                },
                style,
                &next_block,
                &local_vars,
                link_target,
                depth + 1,
            );
        }

        if pushed_list {
            self.list_stack.pop();
        }
        if is_block {
            self.flush();
            if name == "li" {
                self.pending_marker = None;
            }
        } else if separated || visual.margin[1] || visual.padding[1] {
            self.pending_gap = true;
        }
    }
}

pub fn parse(
    html: &str,
    mut fetch: impl FnMut(&str, usize) -> Option<Vec<u8>>,
) -> io::Result<Article> {
    let dom = tl::parse(html, Default::default()).map_err(io::Error::other)?;
    if dom.nodes().len() > 12_000 {
        return Err(io::Error::other("Entry exceeds native layout limit"));
    }
    let parser = dom.parser();
    let mut css = String::new();
    let mut relations = vec![(None, None); dom.nodes().len()];
    for (index, node) in dom.nodes().iter().enumerate() {
        let Some(tag) = node.as_tag() else { continue };
        let mut prev = None;
        for child in tag.children().top().iter().copied() {
            relations[child.get_inner() as usize] = (Some(NodeHandle::new(index as u32)), prev);
            if child.get(parser).and_then(Node::as_tag).is_some() {
                prev = Some(child);
            }
        }
        if css.len() >= MAX_CSS_BYTES {
            continue;
        }
        let limit = MAX_CSS_BYTES - css.len();
        match tag.name().as_bytes() {
            b"style" => {
                for child in tag.children().top().iter() {
                    if let Some(Node::Raw(text)) = child.get(parser)
                        && text.as_bytes().len() <= limit
                    {
                        css.push_str(&text.as_utf8_str());
                    }
                }
            }
            b"link"
                if attr(tag, "rel").is_some_and(|val| val.eq_ignore_ascii_case("stylesheet")) =>
            {
                if let Some(bytes) = attr(tag, "href")
                    .and_then(resource_key)
                    .and_then(|key| fetch(&key, limit))
                    && let Ok(text) = std::str::from_utf8(&bytes)
                {
                    css.push_str(text);
                }
            }
            _ => (),
        }
    }
    let (css, root_vars) = preprocess_css(&css);
    let mut sheet = StyleSheet::parse(&css);
    sheet.rules.truncate(MAX_CSS_RULES);
    let mut layout = Layout {
        sheet,
        fetch,
        article: Article::default(),
        text: String::new(),
        pending_gap: false,
        runs: Vec::new(),
        current_links: Vec::new(),
        current_block: BlockStyle::default(),
        pending_marker: None,
        list_stack: Vec::new(),
        next_box_group: 0,
        image_bytes: 0,
        pixels: 0,
    };
    let root_block = BlockStyle::default();
    for handle in dom.children() {
        layout.visit(
            CssNode {
                handle: *handle,
                parser,
                relations: &relations,
            },
            HighlightStyle::default(),
            &root_block,
            &root_vars,
            None,
            0,
        );
    }
    layout.flush();
    Ok(layout.article)
}
