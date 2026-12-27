use crate::lexicon::{self, Entry, Source};
use gpui::{FontWeight, HighlightStyle, UnderlineStyle, px, rgb};
use std::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PillStyle {
    pub bg: u32,
    pub border: u32,
    pub fg: u32,
}

impl PillStyle {
    pub const MONO: Self = Self {
        bg: 0xefece4,
        border: 0xdcd7cc,
        fg: 0x4f4e48,
    };

    pub const MONO_DARK: Self = Self {
        bg: 0x2b2f2a,
        border: 0x3e433d,
        fg: 0xc2c0b7,
    };

    pub const fn mono(dark: bool) -> Self {
        if dark { Self::MONO_DARK } else { Self::MONO }
    }

    pub const fn new(bg: u32, border: u32, fg: u32) -> Self {
        Self { bg, border, fg }
    }
}

pub fn tone_color(tone: u8, colorful: bool, dark: bool) -> u32 {
    if !colorful {
        return if dark { 0xb5b3aa } else { 0x5c5b55 };
    }
    if dark {
        match tone {
            1 => 0xe5867a, // 1st tone: warm coral-vermilion
            2 => 0x80c496, // 2nd tone: luminous botanical sage
            3 => 0x84b0e0, // 3rd tone: soft sky-cobalt
            4 => 0xc79cd8, // 4th tone: dusty lavender-plum
            5 => 0x9f9d94, // neutral tone: warm stone
            _ => 0xb5b3aa,
        }
    } else {
        match tone {
            1 => 0xb5483d, // 1st tone: warm vermilion
            2 => 0x3a7351, // 2nd tone: botanical green
            3 => 0x3b6294, // 3rd tone: slate cobalt
            4 => 0x7b4f8c, // 4th tone: dusty plum
            5 => 0x76746d, // neutral tone: warm stone
            _ => 0x5c5b55,
        }
    }
}

pub fn pos_style(pos: &str, colorful: bool, dark: bool) -> PillStyle {
    if !colorful {
        return PillStyle::mono(dark);
    }
    if dark {
        match pos.to_ascii_lowercase().as_str() {
            "n." | "pl." | "na." => PillStyle::new(0x24303d, 0x354759, 0x9bc0e6),
            "v." | "vt." | "vi." | "aux." | "vbl." => PillStyle::new(0x233327, 0x344c3a, 0x96cca0),
            "a." | "adj." => PillStyle::new(0x382b22, 0x523e30, 0xe5b088),
            "adv." | "ad." => PillStyle::new(0x302838, 0x463952, 0xcaa8de),
            "prep." | "conj." | "art." => PillStyle::new(0x213234, 0x314b4e, 0x8cccd1),
            _ => PillStyle::new(0x38272d, 0x523942, 0xe09eb2),
        }
    } else {
        match pos.to_ascii_lowercase().as_str() {
            "n." | "pl." | "na." => PillStyle::new(0xe6ecf2, 0xcfdbe6, 0x38516b),
            "v." | "vt." | "vi." | "aux." | "vbl." => PillStyle::new(0xe4ede4, 0xc8dac8, 0x3b5c42),
            "a." | "adj." => PillStyle::new(0xf5e9dd, 0xe4ceb9, 0x94542e),
            "adv." | "ad." => PillStyle::new(0xeee8f2, 0xdcd0e4, 0x624a76),
            "prep." | "conj." | "art." => PillStyle::new(0xe4eeef, 0xc8dcde, 0x375f66),
            _ => PillStyle::new(0xf4e8ec, 0xe3ccd4, 0x87455c),
        }
    }
}

pub fn domain_style(tag: &str, colorful: bool, dark: bool) -> PillStyle {
    if !colorful {
        return PillStyle::mono(dark);
    }
    if dark {
        match tag {
            "计" | "电" | "机" | "网" => PillStyle::new(0x23313e, 0x33485c, 0x93bee3),
            "医" | "生" | "症" | "药" | "植" | "动" | "鱼" => {
                PillStyle::new(0x38262a, 0x52383e, 0xe39aa8)
            }
            "法" | "军" | "政" => PillStyle::new(0x282b3d, 0x3b405b, 0xa8b0e3),
            "化" | "物" | "数" | "天" | "地" | "建" => {
                PillStyle::new(0x223330, 0x324c47, 0x8ad1c3)
            }
            "经" | "商" | "财" | "体" => PillStyle::new(0x383021, 0x524630, 0xe3c386),
            "古" | "语" | "音" | "文" | "口" | "俚" | "美俚" | "俗" => {
                PillStyle::new(0x312838, 0x483b52, 0xcca8e3)
            }
            _ => PillStyle::MONO_DARK,
        }
    } else {
        match tag {
            "计" | "电" | "机" | "网" => PillStyle::new(0xe6eef4, 0xcbdbe8, 0x335875),
            "医" | "生" | "症" | "药" | "植" | "动" | "鱼" => {
                PillStyle::new(0xf5e8ea, 0xe4cdd1, 0x8c3f4c)
            }
            "法" | "军" | "政" => PillStyle::new(0xe9ebf4, 0xd4d8e8, 0x454d7a),
            "化" | "物" | "数" | "天" | "地" | "建" => {
                PillStyle::new(0xe4efec, 0xc8ded9, 0x2f635a)
            }
            "经" | "商" | "财" | "体" => PillStyle::new(0xf6eedc, 0xe5d6b5, 0x856026),
            "古" | "语" | "音" | "文" | "口" | "俚" | "美俚" | "俗" => {
                PillStyle::new(0xefe9f3, 0xddd1e6, 0x664878)
            }
            _ => PillStyle::new(0xeeece6, 0xdad6cb, 0x56544e),
        }
    }
}

pub fn register_style(tag: &str, colorful: bool, dark: bool) -> PillStyle {
    if !colorful {
        return PillStyle::mono(dark);
    }
    if dark {
        match tag.to_ascii_lowercase().as_str() {
            "idiom" | "proverb" => PillStyle::new(0x302838, 0x463952, 0xcaa8de),
            "fig." | "lit." | "euphem." => PillStyle::new(0x382b22, 0x523e30, 0xe5b088),
            "coll." | "slang" | "internet slang" | "dialect" | "derog." => {
                PillStyle::new(0x38262a, 0x52383e, 0xe39aa8)
            }
            "literary" | "archaic" | "old" | "bound form" => {
                PillStyle::new(0x383021, 0x524630, 0xe3c386)
            }
            "tw" | "hk" | "loanword" => PillStyle::new(0x23313e, 0x33485c, 0x93bee3),
            "computing" | "math." | "physics" | "chemistry" | "medicine" | "tcm" | "botany"
            | "anatomy" | "military" | "sports" | "music" | "law" | "linguistics" => {
                PillStyle::new(0x223330, 0x324c47, 0x8ad1c3)
            }
            _ => PillStyle::MONO_DARK,
        }
    } else {
        match tag.to_ascii_lowercase().as_str() {
            "idiom" | "proverb" => PillStyle::new(0xeee8f2, 0xdcd0e4, 0x624a76),
            "fig." | "lit." | "euphem." => PillStyle::new(0xf5e9dd, 0xe4ceb9, 0x94542e),
            "coll." | "slang" | "internet slang" | "dialect" | "derog." => {
                PillStyle::new(0xf5e8ea, 0xe4cdd1, 0x8c3f4c)
            }
            "literary" | "archaic" | "old" | "bound form" => {
                PillStyle::new(0xf6eedc, 0xe5d6b5, 0x856026)
            }
            "tw" | "hk" | "loanword" => PillStyle::new(0xe6eef4, 0xcbdbe8, 0x335875),
            "computing" | "math." | "physics" | "chemistry" | "medicine" | "tcm" | "botany"
            | "anatomy" | "military" | "sports" | "music" | "law" | "linguistics" => {
                PillStyle::new(0xe4efec, 0xc8ded9, 0x2f635a)
            }
            _ => PillStyle::new(0xeeece6, 0xdad6cb, 0x56544e),
        }
    }
}

pub fn source_style(source: &Source, colorful: bool, dark: bool) -> PillStyle {
    if !colorful {
        return PillStyle::mono(dark);
    }
    if dark {
        match source {
            Source::Ecdict => PillStyle::new(0x25303d, 0x354659, 0xa2c3e6),
            Source::Cedict => PillStyle::new(0x243427, 0x364f3b, 0x9ad0a2),
            Source::Imported(name) if crate::mdict::is_book(name) => {
                PillStyle::new(0x2f2837, 0x453b50, 0xc6aedb)
            }
            Source::Imported(name) if name.to_ascii_lowercase().ends_with(".ifo") => {
                PillStyle::new(0x382b22, 0x523f31, 0xe3b18a)
            }
            Source::Imported(_) => PillStyle::new(0x223336, 0x324b4f, 0x8ecbd1),
        }
    } else {
        match source {
            Source::Ecdict => PillStyle::new(0xe8ecf3, 0xd5dde8, 0x435269),
            Source::Cedict => PillStyle::new(0xe4ede4, 0xc9dbc9, 0x3b5941),
            Source::Imported(name) if crate::mdict::is_book(name) => {
                PillStyle::new(0xebe6ef, 0xdcd4e3, 0x5c5166)
            }
            Source::Imported(name) if name.to_ascii_lowercase().ends_with(".ifo") => {
                PillStyle::new(0xf4e8dd, 0xe4d0be, 0x8a5433)
            }
            Source::Imported(_) => PillStyle::new(0xe5eef0, 0xcfdde0, 0x3b5f66),
        }
    }
}

pub fn familiarity_style(rating: u8, colorful: bool, dark: bool) -> PillStyle {
    if !colorful || rating == 0 {
        return PillStyle::mono(dark);
    }
    if dark {
        match rating {
            1 => PillStyle::new(0x38262a, 0x52383e, 0xe39aa8),
            2 => PillStyle::new(0x382b22, 0x523e30, 0xe5b088),
            3 => PillStyle::new(0x383021, 0x524630, 0xe3c386),
            4 => PillStyle::new(0x24303d, 0x354759, 0x9bc0e6),
            _ => PillStyle::new(0x233327, 0x344c3a, 0x96cca0),
        }
    } else {
        match rating {
            1 => PillStyle::new(0xf5e8ea, 0xe4cdd1, 0x8c3f4c),
            2 => PillStyle::new(0xf5e9dd, 0xe4ceb9, 0x94542e),
            3 => PillStyle::new(0xf6eedc, 0xe5d6b5, 0x856026),
            4 => PillStyle::new(0xe6ecf2, 0xcfdbe6, 0x38516b),
            _ => PillStyle::new(0xe4ede4, 0xc8dac8, 0x3b5c42),
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct EcdictSense {
    pub pos: Option<String>,
    pub domains: Vec<String>,
    pub text: String,
}

const KNOWN_POS: &[&str] = &[
    "n.", "v.", "vt.", "vi.", "a.", "adj.", "adv.", "ad.", "prep.", "conj.", "pron.", "art.",
    "int.", "interj.", "num.", "aux.", "abbr.", "pl.", "pref.", "vbl.", "na.",
];

pub fn parse_ecdict_sense(raw: &str) -> EcdictSense {
    let mut rest = raw.trim();
    let mut pos = None;
    if let Some(dot) = rest.find('.')
        && dot <= 7
    {
        let candidate = &rest[..=dot];
        let after = &rest[dot + 1..];
        let valid_boundary = after.is_empty()
            || after.starts_with(char::is_whitespace)
            || after.starts_with('[')
            || after.starts_with('(');
        if valid_boundary && KNOWN_POS.iter().any(|p| p.eq_ignore_ascii_case(candidate)) {
            pos = Some(candidate.to_ascii_lowercase());
            rest = after.trim_start();
        }
    }
    let mut domains = Vec::new();
    while let Some(after_open) = rest.strip_prefix('[') {
        let Some(close) = after_open.find(']') else {
            break;
        };
        let inner = after_open[..close].trim();
        let after = after_open[close + 1..].trim_start();
        if !inner.is_empty() && inner.chars().count() <= 4 && !after.is_empty() {
            domains.push(inner.to_owned());
            rest = after;
        } else {
            break;
        }
    }
    EcdictSense {
        pos,
        domains,
        text: rest.to_owned(),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Classifier {
    pub simplified: String,
    pub traditional: String,
    pub reading: String,
}

#[derive(Debug, PartialEq, Eq)]
pub struct CedictSense {
    pub tags: Vec<String>,
    pub body: String,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct ParsedCedict {
    pub senses: Vec<CedictSense>,
    pub classifiers: Vec<Classifier>,
}

const KNOWN_REGISTERS: &[&str] = &[
    "literary",
    "fig.",
    "idiom",
    "coll.",
    "tw",
    "hk",
    "bound form",
    "dialect",
    "slang",
    "loanword",
    "old",
    "computing",
    "math.",
    "lit.",
    "onom.",
    "medicine",
    "archaic",
    "internet slang",
    "sports",
    "physics",
    "chemistry",
    "name",
    "tcm",
    "botany",
    "anatomy",
    "military",
    "music",
    "law",
    "linguistics",
    "proverb",
    "euphem.",
    "humble",
    "honorific",
    "derog.",
    "polite",
];

fn parse_classifiers(raw: &str) -> Vec<Classifier> {
    raw.split(',')
        .filter_map(|item| {
            let item = item.trim();
            if item.is_empty() {
                return None;
            }
            let (chars, reading) = match item.split_once('[') {
                Some((c, rest)) => (c.trim(), rest.trim_end_matches(']').trim()),
                None => (item, ""),
            };
            let (traditional, simplified) = match chars.split_once('|') {
                Some((t, s)) => (t.trim(), s.trim()),
                None => (chars, chars),
            };
            if simplified.is_empty() {
                return None;
            }
            Some(Classifier {
                simplified: simplified.to_owned(),
                traditional: traditional.to_owned(),
                reading: reading.to_owned(),
            })
        })
        .collect()
}

pub fn parse_cedict_senses<'a>(raw_senses: impl Iterator<Item = &'a str>) -> ParsedCedict {
    let mut parsed = ParsedCedict::default();
    for raw in raw_senses {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(cl_body) = trimmed.strip_prefix("CL:") {
            parsed.classifiers.extend(parse_classifiers(cl_body));
            continue;
        }
        let mut rest = trimmed;
        let mut tags = Vec::new();
        while let Some(after_open) = rest.strip_prefix('(') {
            let Some(close) = after_open.find(')') else {
                break;
            };
            let inner = after_open[..close].trim();
            let after = after_open[close + 1..].trim_start();
            if !after.is_empty()
                && KNOWN_REGISTERS
                    .iter()
                    .any(|known| known.eq_ignore_ascii_case(inner))
            {
                tags.push(inner.to_owned());
                rest = after;
            } else {
                break;
            }
        }
        parsed.senses.push(CedictSense {
            tags,
            body: rest.to_owned(),
        });
    }
    parsed
}

fn is_cjk(ch: char) -> bool {
    matches!(
        ch as u32,
        0x3400..=0x4dbf | 0x4e00..=0x9fff | 0xf900..=0xfaff | 0x20000..=0x2ebe0
    )
}

#[derive(Debug, Default)]
pub struct RichGloss {
    pub text: String,
    pub runs: Vec<(Range<usize>, HighlightStyle)>,
    pub links: Vec<(Range<usize>, String)>,
}

/// Converts inline CC-CEDICT cross-references like `詞典|词典[ci2 dian3]` or `茶[cha2]`
/// into readable styled text with clickable Chinese headwords and tone-marked pinyin.
pub fn format_cedict_gloss(body: &str, colorful: bool, tone_colors: bool, dark: bool) -> RichGloss {
    let mut out = RichGloss::default();
    let mut cursor = 0usize;

    while let Some(rel_open) = body[cursor..].find('[') {
        let open = cursor + rel_open;
        let Some(rel_close) = body[open + 1..].find(']') else {
            break;
        };
        let close = open + 1 + rel_close;
        let pinyin_raw = &body[open + 1..close];

        // Scan backwards from `[` to find optional `Trad|Simp` or `CJK` token.
        let before = &body[cursor..open];
        let trimmed_end = before.trim_end_matches(' ');
        let mut han_start = trimmed_end.len();
        for (idx, ch) in trimmed_end.char_indices().rev() {
            if is_cjk(ch) || ch == '|' || ch == '·' {
                han_start = idx;
            } else {
                break;
            }
        }
        let han_slice = &trimmed_end[han_start..];
        let has_cjk = han_slice.chars().any(is_cjk);
        let looks_pinyin = !pinyin_raw.is_empty()
            && pinyin_raw.chars().all(|c| {
                c.is_ascii_alphanumeric() || matches!(c, ' ' | ':' | '\'' | ',' | '-' | 'ü' | 'Ü')
            })
            && pinyin_raw.chars().any(|c| c.is_ascii_digit());

        if has_cjk && looks_pinyin {
            out.text.push_str(&trimmed_end[..han_start]);
            let simplified = han_slice
                .split_once('|')
                .map_or(han_slice, |(_, simp)| simp);
            let link_start = out.text.len();
            out.text.push_str(simplified);
            let link_end = out.text.len();
            let link_color = match (colorful, dark) {
                (true, true) => 0x8bb4df,
                (true, false) => 0x446080,
                (false, true) => 0xd4d2c9,
                (false, false) => 0x484a46,
            };
            let underline_color = match (colorful, dark) {
                (true, true) => 0x486787,
                (true, false) => 0xa9bdd4,
                (false, true) => 0x6f6e67,
                (false, false) => 0xa8a59d,
            };
            out.runs.push((
                link_start..link_end,
                HighlightStyle {
                    color: Some(rgb(link_color).into()),
                    font_weight: Some(FontWeight::MEDIUM),
                    underline: Some(UnderlineStyle {
                        thickness: px(1.),
                        color: Some(rgb(underline_color).into()),
                        wavy: false,
                    }),
                    ..Default::default()
                },
            ));
            out.links
                .push((link_start..link_end, simplified.to_owned()));
            out.text.push(' ');
            append_pinyin(&mut out, pinyin_raw, tone_colors, dark);
            cursor = close + 1;
        } else if looks_pinyin {
            // Standalone bracketed pinyin like `(Taiwan pr. [ci2 dian3])`
            out.text.push_str(&body[cursor..open]);
            append_pinyin(&mut out, pinyin_raw, tone_colors, dark);
            cursor = close + 1;
        } else {
            out.text.push_str(&body[cursor..=close]);
            cursor = close + 1;
        }
    }
    out.text.push_str(&body[cursor..]);
    out
}

fn append_pinyin(out: &mut RichGloss, raw: &str, tone_colors: bool, dark: bool) {
    let syllables = lexicon::pinyin_syllables(raw);
    for (idx, (syllable, tone)) in syllables.into_iter().enumerate() {
        if idx > 0 {
            out.text.push(' ');
        }
        let start = out.text.len();
        out.text.push_str(&syllable);
        let end = out.text.len();
        out.runs.push((
            start..end,
            HighlightStyle {
                color: Some(rgb(tone_color(tone, tone_colors, dark)).into()),
                ..Default::default()
            },
        ));
    }
}

pub fn ordered_forms<'a>(entry: &'a Entry, reading: &'a str) -> Vec<(&'static str, &'a str)> {
    if entry.source == Source::Cedict {
        if entry.traditional.is_empty() || entry.traditional == entry.headword {
            return Vec::new();
        }
        let mut forms = vec![
            ("Simplified", entry.headword.as_str()),
            ("Traditional", entry.traditional.as_str()),
        ];
        if !reading.is_empty() {
            forms.push(("Pinyin", reading));
        }
        return forms;
    }
    const ORDER: [&str; 8] = [
        "Base form",
        "Third person",
        "Past",
        "Past participle",
        "Present participle",
        "Plural",
        "Comparative",
        "Superlative",
    ];
    let mut forms: Vec<(&'static str, &'a str)> = Vec::new();
    for pair in entry.forms() {
        if !forms.contains(&pair) {
            forms.push(pair);
        }
    }
    forms.sort_by_key(|(label, _)| {
        ORDER
            .iter()
            .position(|expected| expected == label)
            .unwrap_or(ORDER.len())
    });
    forms
}

pub fn highlight_term(
    sentence: &str,
    term: &str,
    colorful: bool,
    dark: bool,
) -> Vec<(Range<usize>, HighlightStyle)> {
    if term.is_empty() {
        return Vec::new();
    }
    let mut runs = Vec::new();
    let fg = match (colorful, dark) {
        (true, true) => 0xa7dbb0,
        (true, false) => 0x2f533a,
        (false, true) => 0xf2efe7,
        (false, false) => 0x1f2421,
    };
    let bg = if dark { 0x2c4231 } else { 0xe4efe3 };
    let highlight = HighlightStyle {
        color: Some(rgb(fg).into()),
        font_weight: Some(FontWeight::SEMIBOLD),
        background_color: colorful.then(|| rgb(bg).into()),
        ..Default::default()
    };
    if term.is_ascii() {
        let lower_s = sentence.to_ascii_lowercase();
        let lower_t = term.to_ascii_lowercase();
        let mut start = 0;
        while let Some(pos) = lower_s[start..].find(&lower_t) {
            let abs = start + pos;
            let end = abs + lower_t.len();
            let left_ok = abs == 0
                || !sentence[..abs]
                    .chars()
                    .next_back()
                    .is_some_and(char::is_alphanumeric);
            let right_ok = end == sentence.len()
                || !sentence[end..]
                    .chars()
                    .next()
                    .is_some_and(char::is_alphanumeric);
            if left_ok && right_ok {
                runs.push((abs..end, highlight));
            }
            start = end;
        }
    } else {
        let mut start = 0;
        while let Some(pos) = sentence[start..].find(term) {
            let abs = start + pos;
            let end = abs + term.len();
            runs.push((abs..end, highlight));
            start = end;
        }
    }
    runs
}

pub fn examples(entry: &Entry) -> &'static [(&'static str, &'static str)] {
    match entry.source {
        Source::Cedict => {
            let word = entry.headword.as_str();
            if word == "苹果" && entry.reading != "ping2 guo3" {
                return &[];
            }
            match word {
                "顺路" => &[
                    (
                        "我去车站，顺路送你回家。",
                        "I’m going to the station. I can drop you home on the way.",
                    ),
                    (
                        "我们顺路去看看她吧。",
                        "Let’s stop by and see her on the way.",
                    ),
                ],
                "顺带一提" => &[
                    (
                        "顺带一提，图书馆星期一不开门。",
                        "By the way, the library is closed on Mondays.",
                    ),
                    (
                        "顺带一提，我也看过那本书。",
                        "Incidentally, I’ve read that book too.",
                    ),
                ],
                "茶" => &[
                    ("这杯茶有一点儿苦。", "This cup of tea is a little bitter."),
                    ("请坐，我给你泡茶。", "Have a seat. I’ll make you some tea."),
                ],
                "学习" => &[
                    (
                        "每天学习几个新词很有帮助。",
                        "Learning a few new words every day is very helpful.",
                    ),
                    (
                        "她正在学习中文和书法。",
                        "She is studying Chinese and calligraphy.",
                    ),
                ],
                "旅行" => &[
                    (
                        "秋天很适合去山里旅行。",
                        "Autumn is a wonderful season for traveling in the mountains.",
                    ),
                    (
                        "这次旅行让我认识了很多新朋友。",
                        "This trip introduced me to many new friends.",
                    ),
                ],
                "月亮" => &[(
                    "今晚的月亮又圆又亮。",
                    "Tonight’s moon is round and bright.",
                )],
                "森林" => &[(
                    "清晨的森林里弥漫着薄雾。",
                    "A light mist lingered in the forest at dawn.",
                )],
                "朋友" => &[(
                    "周末我和几位老朋友聚了聚。",
                    "I caught up with a few old friends over the weekend.",
                )],
                "词典" => &[(
                    "我用词典查这个词。",
                    "I use a dictionary to look up this word.",
                )],
                "字典" => &[(
                    "这个字在字典的哪一页？",
                    "What page of the character dictionary is this character on?",
                )],
                "辞书" => &[(
                    "这本辞书收录了很多方言词。",
                    "This reference dictionary includes many dialect words.",
                )],
                "苹果" => &[("她把苹果切成四块。", "She cut the apple into four pieces.")],
                _ => &[],
            }
        }
        Source::Ecdict => match entry.headword.as_str() {
            "read" => &[
                (
                    "She likes to read a chapter before going to sleep.",
                    "她喜欢睡前读一章书。",
                ),
                (
                    "Can you read the small print at the bottom of the page?",
                    "你能看清页面底部的小字吗？",
                ),
            ],
            "write" => &[
                (
                    "Write down new expressions so you can review them later.",
                    "把新表达记下来，方便以后复习。",
                ),
                (
                    "He wrote a clear summary of the meeting.",
                    "他写了一份清晰的会议纪要。",
                ),
            ],
            "dictionary" => &[(
                "An offline dictionary keeps lookup fast even without a network.",
                "离线词典即使没有网络也能保持快速查词。",
            )],
            "tea" => &[("Would you care for a cup of green tea?", "想喝一杯绿茶吗？")],
            "leaf" => &[(
                "A maple leaf drifted onto the open notebook.",
                "一片枫叶飘落到翻开的笔记本上。",
            )],
            _ => &[],
        },
        Source::Imported(_) => &[],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_ecdict_pos_and_domain_tags() {
        assert_eq!(
            parse_ecdict_sense("vt. 放弃, 抛弃"),
            EcdictSense {
                pos: Some("vt.".into()),
                domains: vec![],
                text: "放弃, 抛弃".into(),
            }
        );
        assert_eq!(
            parse_ecdict_sense("[计] 读取"),
            EcdictSense {
                pos: None,
                domains: vec!["计".into()],
                text: "读取".into(),
            }
        );
        assert_eq!(
            parse_ecdict_sense("abbr.[军] Armored Artillery Howitzer"),
            EcdictSense {
                pos: Some("abbr.".into()),
                domains: vec!["军".into()],
                text: "Armored Artillery Howitzer".into(),
            }
        );
    }

    #[test]
    fn parses_cedict_classifiers_registers_and_cross_references() {
        let parsed = parse_cedict_senses(
            [
                "Chinese character dictionary (contrasted with 詞典|词典[ci2 dian3])",
                "(coll.) dictionary",
                "CL:本[ben3],部[bu4]",
            ]
            .into_iter(),
        );
        assert_eq!(parsed.senses.len(), 2);
        assert_eq!(parsed.senses[1].tags, vec!["coll."]);
        assert_eq!(parsed.senses[1].body, "dictionary");
        assert_eq!(parsed.classifiers.len(), 2);
        assert_eq!(parsed.classifiers[0].simplified, "本");
        assert_eq!(parsed.classifiers[0].reading, "ben3");

        let gloss = format_cedict_gloss(&parsed.senses[0].body, true, true, false);
        assert_eq!(
            gloss.text,
            "Chinese character dictionary (contrasted with 词典 cí diǎn)"
        );
        assert_eq!(gloss.links.len(), 1);
        assert_eq!(&gloss.text[gloss.links[0].0.clone()], "词典");
        assert_eq!(gloss.links[0].1, "词典");
        let dark_gloss = format_cedict_gloss(&parsed.senses[0].body, true, true, true);
        assert_eq!(dark_gloss.text, gloss.text);
        assert_ne!(pos_style("n.", true, false), pos_style("n.", true, true));
    }

    #[test]
    fn tone_syllables_detect_all_five_tones() {
        let syllables = lexicon::pinyin_syllables("ma1 ma2 ma3 ma4 ma5");
        assert_eq!(
            syllables,
            vec![
                ("mā".into(), 1),
                ("má".into(), 2),
                ("mǎ".into(), 3),
                ("mà".into(), 4),
                ("ma".into(), 5),
            ]
        );
    }
}
