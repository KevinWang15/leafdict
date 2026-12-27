use crate::lexicon::Lexicon;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextSample {
    pub text: String,
    /// Character offset (Unicode scalar index) directly beneath the pointer,
    /// or `None` when the backend only returned a short whole-element label.
    pub char_offset: Option<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PointerState {
    /// Physical pixels on Windows / X11, or logical desktop points on macOS.
    pub x: i32,
    pub y: i32,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub button_down: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProbeOutcome {
    OwnWindow,
    Text(TextSample),
    Empty,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlatformStatus {
    pub supported: bool,
    pub ready: bool,
    pub needs_permission: bool,
    pub summary: String,
}

pub fn is_cjk(ch: char) -> bool {
    matches!(
        ch as u32,
        0x3400..=0x4dbf | 0x4e00..=0x9fff | 0xf900..=0xfaff | 0x20000..=0x2ebe0
    )
}

fn is_word_joiner(ch: char) -> bool {
    matches!(ch, '-' | '\'' | '\u{2019}')
}

fn is_latin_token_char(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || is_word_joiner(ch) || ch == '_'
}

fn trim_outer_punct(s: &str) -> &str {
    s.trim_matches(|ch: char| {
        ch.is_whitespace()
            || matches!(
                ch,
                '.' | ','
                    | ':'
                    | ';'
                    | '!'
                    | '?'
                    | '('
                    | ')'
                    | '['
                    | ']'
                    | '{'
                    | '}'
                    | '<'
                    | '>'
                    | '"'
                    | '\''
                    | '\u{2018}'
                    | '\u{2019}'
                    | '\u{201c}'
                    | '\u{201d}'
                    | '`'
                    | '~'
                    | '/'
                    | '\\'
                    | '|'
                    | '-'
                    | '_'
                    | '·'
                    | '—'
                    | '–'
                    | '。'
                    | '，'
                    | '、'
                    | '；'
                    | '：'
                    | '！'
                    | '？'
                    | '（'
                    | '）'
                    | '【'
                    | '】'
                    | '《'
                    | '》'
                    | '「'
                    | '」'
            )
    })
}

fn extract_cjk_lookup(
    chars: &[char],
    offset: usize,
    lex: &Lexicon,
) -> Option<(String, Vec<usize>)> {
    let mut run_start = offset;
    while run_start > 0 && is_cjk(chars[run_start - 1]) && offset - run_start < 16 {
        run_start -= 1;
    }
    let mut run_end = offset + 1;
    while run_end < chars.len() && is_cjk(chars[run_end]) && run_end - offset <= 16 {
        run_end += 1;
    }
    let run = &chars[run_start..run_end];
    let cursor = offset - run_start;

    // Forward Maximum Matching (FMM) across the local CJK run respects true word boundaries
    // (e.g. "學習字典" segments as "學習" + "字典", not overlapping "習字").
    let mut pos = 0usize;
    while pos < run.len() {
        let max_len = (run.len() - pos).min(8);
        let mut matched: Option<(usize, String, Vec<usize>)> = None;
        for len in (1..=max_len).rev() {
            let candidate: String = run[pos..pos + len].iter().collect();
            let hits = lex.exact_matches(&candidate);
            if !hits.is_empty() {
                matched = Some((len, candidate, hits));
                break;
            }
        }
        if let Some((len, candidate, hits)) = matched {
            if cursor >= pos && cursor < pos + len {
                if len > 1 {
                    return Some((candidate, hits));
                }
                for span_len in (2..=run.len().min(8)).rev() {
                    let min_s = cursor.saturating_sub(span_len - 1);
                    let max_s = cursor.min(run.len() - span_len);
                    for start in min_s..=max_s {
                        let span: String = run[start..start + span_len].iter().collect();
                        let span_hits = lex.exact_matches(&span);
                        if !span_hits.is_empty() {
                            return Some((span, span_hits));
                        }
                    }
                }
                return Some((candidate, hits));
            }
            pos += len;
        } else {
            pos += 1;
        }
    }
    None
}

fn split_camel_at(token: &[char], rel: usize) -> Option<String> {
    if rel >= token.len() || !token[rel].is_ascii_alphabetic() {
        return None;
    }
    let mut start = rel;
    while start > 0 && token[start - 1].is_ascii_alphabetic() {
        let prev = token[start - 1];
        let curr = token[start];
        // Split at lowercase -> Uppercase boundary (e.g. hover|Lookup)
        if prev.is_ascii_lowercase() && curr.is_ascii_uppercase() {
            break;
        }
        // Split at acronym -> Word boundary (e.g. HTTP|Server -> Server)
        if start + 1 < token.len()
            && prev.is_ascii_uppercase()
            && curr.is_ascii_uppercase()
            && token[start + 1].is_ascii_lowercase()
        {
            break;
        }
        start -= 1;
    }
    let mut end = rel + 1;
    while end < token.len() && token[end].is_ascii_alphabetic() {
        let prev = token[end - 1];
        let curr = token[end];
        if prev.is_ascii_lowercase() && curr.is_ascii_uppercase() {
            break;
        }
        if end + 1 < token.len()
            && prev.is_ascii_uppercase()
            && curr.is_ascii_uppercase()
            && token[end + 1].is_ascii_lowercase()
        {
            break;
        }
        end += 1;
    }
    if end > start {
        Some(token[start..end].iter().collect())
    } else {
        None
    }
}

fn extract_latin_lookup(
    chars: &[char],
    offset: usize,
    lex: &Lexicon,
) -> Option<(String, Vec<usize>)> {
    let mut start = offset;
    while start > 0 && is_latin_token_char(chars[start - 1]) && offset - start < 48 {
        start -= 1;
    }
    let mut end = offset + 1;
    while end < chars.len() && is_latin_token_char(chars[end]) && end - offset < 48 {
        end += 1;
    }
    while start < end && (is_word_joiner(chars[start]) || chars[start] == '_') {
        start += 1;
    }
    while end > start && (is_word_joiner(chars[end - 1]) || chars[end - 1] == '_') {
        end -= 1;
    }
    if start >= end {
        return None;
    }

    let token = &chars[start..end];
    let rel = offset.clamp(start, end - 1) - start;
    let raw: String = token.iter().collect();

    let mut candidates: Vec<String> = Vec::with_capacity(6);
    let mut push = |cand: String| {
        let trimmed = trim_outer_punct(&cand);
        if trimmed.len() >= 2
            && trimmed.chars().any(|c| c.is_ascii_alphabetic())
            && !candidates.iter().any(|c| c.eq_ignore_ascii_case(trimmed))
        {
            candidates.push(trimmed.to_owned());
        }
    };

    // 1. Full hyphenated/apostrophe token (if it has no underscores, e.g. "well-known")
    if !raw.contains('_') {
        push(raw.clone());
    }

    // 2. Strip possessive 's / ’s (e.g. "spectrum's" -> "spectrum")
    if let Some(stem) = raw
        .strip_suffix("'s")
        .or_else(|| raw.strip_suffix("'S"))
        .or_else(|| raw.strip_suffix("\u{2019}s"))
        .or_else(|| raw.strip_suffix("\u{2019}S"))
    {
        push(stem.to_owned());
    }

    // 3. Sub-segment delimited by `_` or `-` containing the cursor
    if raw.contains('_') || raw.contains('-') {
        let mut seg_start = rel;
        while seg_start > 0 && token[seg_start - 1] != '_' && token[seg_start - 1] != '-' {
            seg_start -= 1;
        }
        let mut seg_end = rel + 1;
        while seg_end < token.len() && token[seg_end] != '_' && token[seg_end] != '-' {
            seg_end += 1;
        }
        let seg = &token[seg_start..seg_end];
        let seg_str: String = seg.iter().collect();
        push(seg_str);
        if let Some(camel) = split_camel_at(seg, rel.saturating_sub(seg_start)) {
            push(camel);
        }
    } else if let Some(camel) = split_camel_at(token, rel) {
        // 4. CamelCase word segment (e.g. "hoverLookup" -> "Lookup")
        push(camel);
    }

    // 5. Contraction stem before apostrophe (e.g. "don't" -> "don", "it's" -> "it")
    if let Some((before, _)) = raw.split_once(['\'', '\u{2019}']) {
        push(before.to_owned());
    }

    for candidate in candidates {
        let hits = lex.exact_matches(&candidate);
        if !hits.is_empty() {
            return Some((candidate, hits));
        }
    }
    None
}

/// Extract the best dictionary headword + matching entry indices from an OS hover sample.
pub fn extract_lookup(sample: &TextSample, lex: &Lexicon) -> Option<(String, Vec<usize>)> {
    let text = sample.text.trim_matches('\0');
    if text.trim().is_empty() {
        return None;
    }

    if let Some(raw_offset) = sample.char_offset {
        let chars: Vec<char> = text.chars().collect();
        if chars.is_empty() {
            return None;
        }
        // If pointer landed right after the last character of a short line/word, step back one.
        let mut offset = if raw_offset < chars.len() {
            raw_offset
        } else if raw_offset == chars.len() {
            chars.len() - 1
        } else {
            return None;
        };

        let ch = chars[offset];
        if is_cjk(ch) {
            return extract_cjk_lookup(&chars, offset, lex);
        }
        if ch.is_ascii_alphabetic() {
            return extract_latin_lookup(&chars, offset, lex);
        }
        if is_word_joiner(ch) {
            if offset + 1 < chars.len() && chars[offset + 1].is_ascii_alphabetic() {
                offset += 1;
                return extract_latin_lookup(&chars, offset, lex);
            }
            if offset > 0 && chars[offset - 1].is_ascii_alphabetic() {
                offset -= 1;
                return extract_latin_lookup(&chars, offset, lex);
            }
        }
        return None;
    }

    // Whole-element fallback (for short buttons, tabs, labels without per-char offset).
    if text.contains('\n') || text.contains('\r') {
        return None;
    }
    let cleaned = trim_outer_punct(text);
    let char_count = cleaned.chars().count();
    if cleaned.is_empty() || char_count > 36 || cleaned.split_whitespace().count() > 3 {
        return None;
    }
    let hits = lex.exact_matches(cleaned);
    if !hits.is_empty() {
        return Some((cleaned.to_owned(), hits));
    }
    let chars: Vec<char> = cleaned.chars().collect();
    if chars.first().copied().is_some_and(is_cjk) {
        return extract_cjk_lookup(&chars, 0, lex);
    }
    None
}

/// Compute popup top-left origin `(x, y)` in display-local logical pixels so it sits neatly
/// beside the cursor and never clips off any edge of `work_area = (left, top, width, height)`.
pub fn compute_popup_origin(
    cursor: (f32, f32),
    popup_size: (f32, f32),
    work_area: (f32, f32, f32, f32),
) -> (f32, f32) {
    let (cx, cy) = cursor;
    let (pw, ph) = popup_size;
    let (wl, wt, ww, wh) = work_area;
    let margin = 10.0;
    let max_x = (wl + ww - pw - margin).max(wl + margin);
    let max_y = (wt + wh - ph - margin).max(wt + margin);

    let mut x = cx + 14.0;
    if x + pw + margin > wl + ww {
        x = (cx - pw - 14.0).clamp(wl + margin, max_x);
    } else {
        x = x.clamp(wl + margin, max_x);
    }

    let mut y = cy + 20.0;
    if y + ph + margin > wt + wh {
        let above = cy - ph - 14.0;
        if above >= wt + margin {
            y = above;
        } else {
            y = y.clamp(wt + margin, max_y);
        }
    } else {
        y = y.clamp(wt + margin, max_y);
    }
    (x, y)
}

/// Keep the floating card alive while the pointer stays near the hovered word, moves inside
/// the popup itself, or travels along the short bridge corridor between them.
pub fn is_point_in_grace_zone(
    pt: (f32, f32),
    anchor: (f32, f32),
    popup: (f32, f32, f32, f32),
) -> bool {
    let (px, py) = pt;
    let (ax, ay) = anchor;
    let (left, top, width, height) = popup;
    let right = left + width;
    let bottom = top + height;

    // 1. Still resting near the hovered word itself.
    let dx = px - ax;
    let dy = py - ay;
    if dx * dx + dy * dy <= 28.0 * 28.0 {
        return true;
    }

    // 2. Inside the popup card (with gentle 12px outer cushion).
    let pad = 12.0;
    if px >= left - pad && px <= right + pad && py >= top - pad && py <= bottom + pad {
        return true;
    }

    // 3. Inside the tight axis-aligned corridor bridging the anchor word to the popup card.
    let bridge_left = ax.min(left) - 10.0;
    let bridge_right = ax.max(right) + 10.0;
    let bridge_top = ay.min(top) - 10.0;
    let bridge_bottom = ay.max(bottom) + 10.0;
    let near_y_band = if top >= ay {
        py >= ay - 10.0 && py <= top + 16.0
    } else {
        py >= bottom - 16.0 && py <= ay + 10.0
    };
    px >= bridge_left
        && px <= bridge_right
        && py >= bridge_top
        && py <= bridge_bottom
        && near_y_band
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_english_inflections_possessives_and_identifiers() {
        let lex = Lexicon::bundled();

        // Standard English word in sentence
        let sample = TextSample {
            text: "White light splits into a visible spectrum.".into(),
            char_offset: Some(36), // 'e' in spectrum
        };
        let (word, hits) = extract_lookup(&sample, &lex).expect("spectrum match");
        assert_eq!(word, "spectrum");
        assert!(hits.iter().any(|&id| lex.0[id].headword == "spectrum"));

        // English inflection ("wrote" -> "write")
        let sample = TextSample {
            text: "She wrote a clear note.".into(),
            char_offset: Some(6), // 'o' in wrote
        };
        let (word, hits) = extract_lookup(&sample, &lex).expect("wrote match");
        assert_eq!(word, "wrote");
        assert!(hits.iter().any(|&id| lex.0[id].headword == "write"));

        // Possessive stripping ("dictionary's" -> "dictionary")
        let sample = TextSample {
            text: "The dictionary's cover".into(),
            char_offset: Some(8),
        };
        let (word, hits) = extract_lookup(&sample, &lex).expect("possessive match");
        assert_eq!(word, "dictionary");
        assert!(hits.iter().any(|&id| lex.0[id].headword == "dictionary"));

        // CamelCase and snake_case code identifiers
        let camel = TextSample {
            text: "hoverDictionaryEnabled".into(),
            char_offset: Some(8), // 't' in Dictionary
        };
        let (word, _) = extract_lookup(&camel, &lex).expect("camelCase match");
        assert_eq!(word, "Dictionary");

        let snake = TextSample {
            text: "word_book_count".into(),
            char_offset: Some(6), // 'o' in book
        };
        let (word, _) = extract_lookup(&snake, &lex).expect("snake_case match");
        assert_eq!(word, "book");

        // Hovering whitespace returns None
        let space = TextSample {
            text: "tea cup".into(),
            char_offset: Some(3),
        };
        assert!(extract_lookup(&space, &lex).is_none());
    }

    #[test]
    fn extracts_longest_matching_cjk_word_covering_cursor() {
        let lex = Lexicon::bundled();

        // Cursor on second char '典' of "词典" inside continuous Chinese text
        let text = "离线词典非常方便";
        let offset = text.chars().position(|c| c == '典').unwrap();
        let (word, hits) = extract_lookup(
            &TextSample {
                text: text.into(),
                char_offset: Some(offset),
            },
            &lex,
        )
        .expect("词典 match");
        assert_eq!(word, "词典");
        assert!(hits.iter().any(|&id| lex.0[id].headword == "词典"));

        // Cursor on first char '绿' of "绿茶"
        let text2 = "我喜欢喝绿茶。";
        let offset2 = text2.chars().position(|c| c == '绿').unwrap();
        let (word2, hits2) = extract_lookup(
            &TextSample {
                text: text2.into(),
                char_offset: Some(offset2),
            },
            &lex,
        )
        .expect("绿茶 match");
        assert_eq!(word2, "绿茶");
        assert!(hits2.iter().any(|&id| lex.0[id].headword == "绿茶"));

        // Traditional Chinese supported too
        let trad = "學習字典";
        let (word3, hits3) = extract_lookup(
            &TextSample {
                text: trad.into(),
                char_offset: Some(1), // '習'
            },
            &lex,
        )
        .expect("學習 match");
        assert_eq!(word3, "學習");
        assert!(hits3.iter().any(|&id| lex.0[id].traditional == "學習"));
    }

    #[test]
    fn fallback_label_rejects_long_or_multiline_text() {
        let lex = Lexicon::bundled();
        let short = TextSample {
            text: "  spectrum. ".into(),
            char_offset: None,
        };
        assert_eq!(extract_lookup(&short, &lex).unwrap().0, "spectrum");

        let long = TextSample {
            text: "This is a much longer paragraph that should not trigger fallback".into(),
            char_offset: None,
        };
        assert!(extract_lookup(&long, &lex).is_none());
    }

    #[test]
    fn popup_clamps_and_flips_near_screen_edges() {
        // Normal middle-of-screen placement: below-right of cursor
        let (x, y) =
            compute_popup_origin((400.0, 300.0), (356.0, 220.0), (0.0, 0.0, 1280.0, 900.0));
        assert_eq!((x, y), (414.0, 320.0));

        // Near bottom-right corner: flips left and above cursor
        let (x, y) =
            compute_popup_origin((1200.0, 820.0), (356.0, 220.0), (0.0, 0.0, 1280.0, 900.0));
        assert!(x + 356.0 <= 1270.0 && x >= 10.0);
        assert!(y + 220.0 <= 820.0 && y >= 10.0);
    }

    #[test]
    fn grace_zone_keeps_popup_open_on_path_from_word_to_card() {
        let anchor = (400.0, 300.0);
        let popup = (414.0, 320.0, 356.0, 220.0);
        assert!(is_point_in_grace_zone((402.0, 302.0), anchor, popup));
        assert!(is_point_in_grace_zone((410.0, 312.0), anchor, popup));
        assert!(is_point_in_grace_zone((500.0, 400.0), anchor, popup));
        assert!(!is_point_in_grace_zone((150.0, 150.0), anchor, popup));
    }
}
