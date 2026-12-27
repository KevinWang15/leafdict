use gpui::SharedString;
use std::cell::OnceCell;
use std::collections::HashMap;

mod spelling;
pub use spelling::Corrections;
pub(crate) use spelling::prepare_english;

#[derive(Clone, PartialEq)]
pub enum Source {
    Cedict,
    Ecdict,
    Imported(SharedString),
}

impl Source {
    pub fn title(&self) -> &str {
        match self {
            Self::Cedict => "CC-CEDICT",
            Self::Ecdict => "ECDICT",
            Self::Imported(name) => name,
        }
    }
}

pub struct Entry {
    pub source: Source,
    pub traditional: SharedString,
    pub headword: SharedString,
    pub reading: SharedString,
    pub senses: SharedString,
    pub key: SharedString,
    exchange: &'static str,
    folded_word: String,
    plain_reading: String,
    english: String,
    rank: u16,
}

impl Entry {
    pub fn glossary(source: Source, word: &str, reading: &str, definition: &str) -> Self {
        let folded_word = word.to_lowercase();
        let prefix = if source == Source::Ecdict {
            "en"
        } else {
            "user"
        };
        Self {
            key: format!("{prefix}\t{}\t{word}", source.title()).into(),
            exchange: "",
            source,
            headword: word.into(),
            traditional: SharedString::default(),
            reading: reading.into(),
            senses: definition.into(),
            english: definition.to_lowercase(),
            rank: u16::MAX,
            folded_word,
            plain_reading: String::new(),
        }
    }

    pub fn definitions(&self) -> impl Iterator<Item = &str> {
        self.senses.split(if self.source == Source::Cedict {
            '/'
        } else {
            '\n'
        })
    }

    pub fn pronunciation(&self) -> String {
        if self.source == Source::Cedict {
            pronunciation(&self.reading)
        } else {
            self.reading.to_string()
        }
    }

    pub fn citation(&self) -> &str {
        if self.source == Source::Cedict {
            "CC-CEDICT (CC BY-SA 4.0)"
        } else {
            self.source.title()
        }
    }

    pub fn forms(&self) -> impl Iterator<Item = (&'static str, &'static str)> {
        self.exchange.split('/').filter_map(|part| {
            let (kind, form) = part.split_once(':')?;
            let caption = match kind {
                "p" => "Past",
                "d" => "Past participle",
                "i" => "Present participle",
                "3" => "Third person",
                "r" => "Comparative",
                "t" => "Superlative",
                "s" => "Plural",
                "0" => "Base form",
                _ => return None,
            };
            Some((caption, form))
        })
    }
}

const TONES: [&str; 6] = ["aāáǎà", "eēéěè", "iīíǐì", "oōóǒò", "uūúǔù", "üǖǘǚǜ"];

pub fn pinyin_syllables(reading: &str) -> Vec<(String, u8)> {
    reading
        .split_whitespace()
        .map(|syllable| {
            let Some(tone) = syllable
                .chars()
                .last()
                .and_then(|ch| ch.to_digit(10))
                .filter(|num| (1..=5).contains(num))
            else {
                return (syllable.to_owned(), 0);
            };
            let base = syllable[..syllable.len() - 1]
                .replace("u:", "ü")
                .replace("U:", "Ü");
            if tone == 5 {
                return (base, 5);
            }
            let lower = base.to_lowercase();
            let vowel = lower
                .find('a')
                .or_else(|| lower.find('e'))
                .or_else(|| lower.find("ou"))
                .or_else(|| lower.rfind(['i', 'o', 'u', 'ü']));
            let Some(index) = vowel else {
                return (syllable.to_owned(), 0);
            };
            let mut marked = String::new();
            for (offset, ch) in base.char_indices() {
                if offset == index
                    && let Some(accent) = TONES
                        .iter()
                        .find(|row| row.starts_with(ch.to_lowercase().next().unwrap()))
                        .and_then(|row| row.chars().nth(tone as usize))
                {
                    if ch.is_uppercase() {
                        marked.extend(accent.to_uppercase());
                    } else {
                        marked.push(accent);
                    }
                } else {
                    marked.push(ch);
                }
            }
            (marked, tone as u8)
        })
        .collect()
}

pub fn pronunciation(reading: &str) -> String {
    pinyin_syllables(reading)
        .into_iter()
        .map(|(syllable, _)| syllable)
        .collect::<Vec<_>>()
        .join(" ")
}

fn fold_reading(value: &str) -> String {
    value
        .to_lowercase()
        .replace("u:", "ü")
        .replace('v', "ü")
        .chars()
        .filter(|ch| !ch.is_ascii_digit() && !ch.is_whitespace())
        .map(|ch| {
            if ch.is_ascii() {
                ch
            } else {
                TONES
                    .iter()
                    .find(|row| row.contains(ch))
                    .and_then(|row| row.chars().next())
                    .unwrap_or(ch)
            }
        })
        .collect()
}

#[derive(Default)]
struct ExactIndex {
    headwords: HashMap<String, Vec<usize>>,
    inflections: HashMap<String, Vec<usize>>,
}

impl ExactIndex {
    fn build(entries: &[Entry]) -> Self {
        let mut headwords: HashMap<String, Vec<usize>> = HashMap::with_capacity(entries.len());
        let mut inflections: HashMap<String, Vec<usize>> = HashMap::new();
        for (id, entry) in entries.iter().enumerate() {
            headwords
                .entry(entry.folded_word.clone())
                .or_default()
                .push(id);
            if !entry.traditional.is_empty()
                && entry.traditional.as_str() != entry.headword.as_str()
            {
                headwords
                    .entry(entry.traditional.to_lowercase())
                    .or_default()
                    .push(id);
            }
            if !entry.exchange.is_empty() {
                for (label, form) in entry.forms() {
                    if label != "Base form" && !form.is_empty() {
                        let key = form.to_lowercase();
                        let list = inflections.entry(key).or_default();
                        if !list.contains(&id) {
                            list.push(id);
                        }
                    }
                }
            }
        }
        Self {
            headwords,
            inflections,
        }
    }
}

pub struct Lexicon(
    pub Vec<Entry>,
    OnceCell<spelling::Index>,
    OnceCell<ExactIndex>,
);

impl Lexicon {
    pub fn corrections(&self, query: &str) -> Corrections {
        spelling::lookup(query, &self.0, &self.1)
    }

    pub fn invalidate_spelling(&mut self) {
        self.1.take();
        self.2.take();
    }

    fn exact_index(&self) -> &ExactIndex {
        self.2.get_or_init(|| ExactIndex::build(&self.0))
    }

    pub fn exact_matches(&self, query: &str) -> Vec<usize> {
        let key = query.trim().to_lowercase();
        if key.is_empty() {
            return Vec::new();
        }
        let index = self.exact_index();
        let mut out = index.headwords.get(&key).cloned().unwrap_or_default();
        if out.is_empty()
            && let Some(inflected) = index.inflections.get(&key)
        {
            out.extend(inflected.iter().copied());
        }
        out.sort_by_key(|&id| {
            let entry = &self.0[id];
            let source_order = match entry.source {
                Source::Imported(_) => 0u8,
                Source::Ecdict => 1,
                Source::Cedict => 2,
            };
            (source_order, entry.rank, id)
        });
        out.dedup();
        out
    }
    pub fn bundled() -> Self {
        let mut lex = Self::load(include_str!("../data/cedict.txt"));
        lex.0
            .extend(
                include_str!("../data/ecdict.tsv")
                    .lines()
                    .enumerate()
                    .map(|(index, line)| {
                        let mut fields = line.splitn(4, '\t');
                        let word = fields.next().unwrap();
                        let reading = fields.next().expect("ECDICT phonetic field");
                        let exchange = fields.next().expect("ECDICT word forms");
                        let definition = fields
                            .next()
                            .expect("ECDICT translation")
                            .replace("\\n", "\n");
                        let mut entry = Entry::glossary(Source::Ecdict, word, reading, &definition);
                        entry.exchange = exchange;
                        let ranks = include_bytes!("../data/ecdict-ranks.bin");
                        entry.rank = u16::from_le_bytes([ranks[index * 2], ranks[index * 2 + 1]]);
                        entry
                    }),
            );
        lex
    }
    pub fn load(data: &'static str) -> Self {
        Self(
            data.lines()
                .filter(|line| !line.starts_with('#'))
                .filter_map(|line| {
                    let (key, senses) = line.split_once("] /")?;
                    let (words, reading) = key.split_once(" [")?;
                    let (traditional, simplified) = words.split_once(' ')?;
                    let senses = senses.trim_end_matches('/');
                    Some(Entry {
                        source: Source::Cedict,
                        traditional: SharedString::new_static(traditional),
                        headword: SharedString::new_static(simplified),
                        folded_word: simplified.to_lowercase(),
                        reading: SharedString::new_static(reading),
                        senses: SharedString::new_static(senses),
                        key: SharedString::new_static(key),
                        exchange: "",
                        plain_reading: fold_reading(reading),
                        english: senses.to_lowercase(),
                        rank: u16::MAX,
                    })
                })
                .collect(),
            OnceCell::new(),
            OnceCell::new(),
        )
    }

    pub fn search(&self, query: &str) -> Vec<usize> {
        self.ranked_search(query).0
    }

    pub fn lookup(&self, query: &str) -> (Vec<usize>, Corrections) {
        let (hits, rank) = self.ranked_search(query);
        if rank.is_some() && rank != Some(6) {
            return (hits, Corrections::default());
        }
        let mut corrections = self.corrections(query);
        corrections.preview &= hits.is_empty();
        if corrections.preview {
            (self.search(&corrections.words[0]), corrections)
        } else {
            (hits, corrections)
        }
    }

    fn ranked_search(&self, query: &str) -> (Vec<usize>, Option<u8>) {
        let query = query.trim().to_lowercase();
        if query.is_empty() {
            return (vec![], None);
        }
        let plain = fold_reading(&query);
        let mut hits = Vec::new();
        for (index, entry) in self.0.iter().enumerate() {
            let gloss_match = entry.english.contains(&query);
            let rank = if entry.folded_word == query || entry.traditional == query {
                0
            } else if (entry.source == Source::Cedict && entry.reading.eq_ignore_ascii_case(&query))
                || (!entry.exchange.is_empty()
                    && entry.forms().any(|(label, form)| {
                        label != "Base form" && form.eq_ignore_ascii_case(&query)
                    }))
            {
                1
            } else if gloss_match
                && entry
                    .english
                    .split(if entry.source == Source::Cedict {
                        '/'
                    } else {
                        '\n'
                    })
                    .any(|sense| sense == query || sense.strip_prefix("to ") == Some(&query))
            {
                2
            } else if !plain.is_empty() && entry.plain_reading == plain {
                3
            } else if entry.folded_word.starts_with(&query) || entry.traditional.starts_with(&query)
            {
                4
            } else if gloss_match
                && entry
                    .english
                    .split(|ch: char| !ch.is_alphanumeric())
                    .any(|word| word == query)
            {
                5
            } else if gloss_match {
                6
            } else if !plain.is_empty() && entry.plain_reading.starts_with(&plain) {
                7
            } else {
                continue;
            };
            hits.push((rank, entry.headword.len(), entry.senses.len(), index));
        }
        if hits.len() > 64 {
            hits.select_nth_unstable(64);
            hits.truncate(64);
        }
        hits.sort_unstable();
        let rank = hits.first().map(|hit| hit.0);
        (hits.into_iter().map(|hit| hit.3).collect(), rank)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const DATA: &str = "# metadata\n茶杯 茶杯 [cha2 bei1] /teacup/\n綠茶 绿茶 [lü4 cha2] /green tea/\n茶 茶 [cha2] /tea/";
    #[test]
    fn search_scripts_glosses_and_readings() {
        let lex = Lexicon::load(DATA);
        for (query, first) in [
            ("茶", 2),
            ("  TEA ", 2),
            ("cha2", 2),
            ("lvcha", 1),
            ("綠茶", 1),
            ("绿茶", 1),
            ("green tea", 1),
        ] {
            assert_eq!(lex.search(query)[0], first, "{query}");
        }
        assert!(lex.search("not-in-dictionary").is_empty());
        assert!(lex.search("  ").is_empty());
    }

    #[test]
    fn complete_snapshot_loads_and_common_queries_are_reachable() {
        let data = include_str!("../data/cedict.txt");
        let expected = data
            .lines()
            .find_map(|line| line.strip_prefix("#! entries="))
            .unwrap()
            .parse::<usize>()
            .unwrap();
        let lex = Lexicon::load(data);
        assert_eq!(lex.0.len(), expected);
        for query in ["dictionary", "ci2 dian3", "詞典", "词典"] {
            let hits = lex.search(query);
            assert!(
                hits.iter().any(|&index| lex.0[index].headword == "词典"),
                "{query}"
            );
            assert!(hits.len() <= 64);
        }
    }

    #[test]
    fn tone_marks_follow_vowel_priority() {
        assert_eq!(
            pronunciation("liu2 shui3 Lu:4 cha2 dou4 de5"),
            "liú shuǐ Lǜ chá dòu de"
        );
        assert_eq!(fold_reading("lǜ chá"), "lücha");
    }

    #[test]
    fn english_headword_precedes_reverse_lookup_and_keeps_stable_keys() {
        let lex = Lexicon::bundled();
        assert!(
            lex.0
                .iter()
                .filter(|entry| entry.source == Source::Ecdict)
                .count()
                > 29000
        );
        let hits = lex.search("By the way");
        assert_eq!(lex.0[hits[0]].headword, "by the way");
        assert!(
            lex.0[hits[0]]
                .definitions()
                .any(|text| text.contains("顺便"))
        );
        assert_eq!(lex.0[lex.search("茶")[0]].key, "茶 茶 [cha2");
        assert!(
            lex.search("wrote")
                .iter()
                .any(|&id| lex.0[id].headword == "write")
        );
        for typo in ["dictonary", "diictionary", "dictiomary", "dictionray"] {
            assert!(
                lex.corrections(typo)
                    .words
                    .iter()
                    .any(|word| word == "dictionary"),
                "{typo}"
            );
        }
        assert!(lex.corrections("不认识").words.is_empty());
    }
}
