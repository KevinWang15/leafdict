use crate::mdict::resource_key;
use gpui::{FontStyle, FontWeight, HighlightStyle, RenderImage, rgba};
use simplecss::{AttributeOperator, DeclarationTokenizer, Element, PseudoClass, StyleSheet};
use std::{io, ops::Range, sync::Arc};
use tl::{HTMLTag, Node, NodeHandle, Parser};

pub enum Block {
    Text(String, Vec<(Range<usize>, HighlightStyle)>),
    Picture(Arc<RenderImage>, f32, f32),
    Sound(String),
}

#[derive(Default)]
pub struct Article(pub Vec<Block>);

impl Article {
    pub fn message(text: String) -> Self {
        Self(vec![Block::Text(text, vec![])])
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
            .is_some_and(|val| op.matches(val))
    }
    fn pseudo_class_matches(&self, class: PseudoClass<'_>) -> bool {
        matches!(class, PseudoClass::FirstChild) && self.prev_sibling_element().is_none()
    }
}

fn apply(style: &mut HighlightStyle, name: &str, value: &str) {
    match name {
        "color" | "background-color" => {
            if let Ok(color) = value.parse::<svgtypes::Color>() {
                let color = Some(
                    rgba(u32::from_be_bytes([
                        color.red,
                        color.green,
                        color.blue,
                        color.alpha,
                    ]))
                    .into(),
                );
                if name == "color" {
                    style.color = color;
                } else {
                    style.background_color = color;
                }
            }
        }
        "font-weight" => {
            style.font_weight = Some(
                if matches!(value, "bold" | "bolder" | "600" | "700" | "800" | "900") {
                    FontWeight::BOLD
                } else {
                    FontWeight::NORMAL
                },
            )
        }
        "font-style" => {
            style.font_style = Some(if matches!(value, "italic" | "oblique") {
                FontStyle::Italic
            } else {
                FontStyle::Normal
            })
        }
        _ => (),
    }
}

struct Layout<'a, F> {
    sheet: StyleSheet<'a>,
    fetch: F,
    article: Article,
    text: String,
    runs: Vec<(Range<usize>, HighlightStyle)>,
    image_bytes: usize,
    pixels: usize,
}

impl<F: FnMut(&str, usize) -> Option<Vec<u8>>> Layout<'_, F> {
    fn flush(&mut self) {
        if !self.text.trim().is_empty() {
            self.article.0.push(Block::Text(
                std::mem::take(&mut self.text),
                std::mem::take(&mut self.runs),
            ));
        } else {
            self.text.clear();
            self.runs.clear();
        }
    }

    fn append(&mut self, raw: &str, style: HighlightStyle) {
        let start = self.text.len();
        for ch in html_escape::decode_html_entities(raw).chars() {
            if ch.is_ascii_whitespace() {
                if !self.text.is_empty() && !self.text.ends_with(' ') {
                    self.text.push(' ');
                }
            } else {
                self.text.push(ch);
            }
        }
        if start != self.text.len() {
            self.runs.push((start..self.text.len(), style));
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

    fn visit(&mut self, node: CssNode<'_, '_>, mut style: HighlightStyle, depth: usize) {
        if depth > 64 {
            return;
        }
        let Some(raw) = node.handle.get(node.parser) else {
            return;
        };
        let tag = match raw {
            Node::Raw(bytes) => {
                self.append(&bytes.as_utf8_str(), style);
                return;
            }
            Node::Tag(tag) => tag,
            _ => return,
        };
        let name = tag.name().as_utf8_str().to_ascii_lowercase();
        if hidden(&name) {
            return;
        }
        match name.as_str() {
            "b" | "strong" | "h1" | "h2" | "h3" | "h4" => {
                style.font_weight = Some(FontWeight::BOLD)
            }
            "i" | "em" => style.font_style = Some(FontStyle::Italic),
            "font" => {
                if let Some(color) = attr(tag, "color") {
                    apply(&mut style, "color", color);
                }
            }
            _ => (),
        }
        for rule in &self.sheet.rules {
            if rule.selector.matches(&node) {
                for decl in &rule.declarations {
                    apply(&mut style, decl.name, decl.value);
                }
            }
        }
        for decl in DeclarationTokenizer::from(attr(tag, "style").unwrap_or("")) {
            apply(&mut style, decl.name, decl.value);
        }
        let block = matches!(
            name.as_str(),
            "p" | "div"
                | "section"
                | "article"
                | "li"
                | "h1"
                | "h2"
                | "h3"
                | "h4"
                | "br"
                | "tr"
                | "dt"
                | "dd"
                | "blockquote"
        );
        if block {
            self.flush();
        }
        if name == "img" {
            self.flush();
            let picture = self.image(tag).unwrap_or_else(|| {
                Block::Text(
                    format!("[{}]", attr(tag, "alt").unwrap_or("Image unavailable")),
                    vec![],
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
        for child in tag.children().top().iter() {
            self.visit(
                CssNode {
                    handle: *child,
                    ..node
                },
                style,
                depth + 1,
            );
        }
        if block {
            self.flush();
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
        if css.len() >= 128 << 10 {
            continue;
        }
        let limit = (128 << 10) - css.len();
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
    let mut sheet = StyleSheet::parse(&css);
    sheet.rules.truncate(512);
    let mut layout = Layout {
        sheet,
        fetch,
        article: Article::default(),
        text: String::new(),
        runs: Vec::new(),
        image_bytes: 0,
        pixels: 0,
    };
    for handle in dom.children() {
        layout.visit(
            CssNode {
                handle: *handle,
                parser,
                relations: &relations,
            },
            HighlightStyle::default(),
            0,
        );
    }
    layout.flush();
    Ok(layout.article)
}
