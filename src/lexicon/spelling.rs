use super::{Entry, OnceCell, SharedString, Source};
use std::sync::LazyLock;

static ENGLISH: LazyLock<spellbook::Dictionary> = LazyLock::new(|| {
    spellbook::Dictionary::new(
        include_str!("../../data/spelling/en_US.aff"),
        include_str!("../../data/spelling/en_US.dic"),
    )
    .expect("bundled English spelling dictionary")
});

pub(crate) fn prepare_english() {
    LazyLock::force(&ENGLISH);
}

const MAX: usize = 48;
type Row = [u8; MAX + 1];

#[derive(Default)]
pub struct Corrections {
    pub words: Vec<SharedString>,
    pub preview: bool,
}

pub(super) struct Index(Vec<usize>);

impl Index {
    fn build(entries: &[Entry]) -> Self {
        let mut ids: Vec<_> = entries
            .iter()
            .enumerate()
            .filter(|(_, entry)| {
                entry.source != Source::Cedict
                    && (2..=MAX).contains(&entry.folded_word.len())
                    && entry
                        .folded_word
                        .bytes()
                        .all(|byte| byte.is_ascii_alphabetic())
            })
            .map(|(id, _)| id)
            .collect();
        ids.sort_unstable_by_key(|&id| (&entries[id].folded_word, entries[id].rank, id));
        ids.dedup_by_key(|id| entries[*id].folded_word.as_str());
        Self(ids)
    }
}

struct Search<'a> {
    query: &'a [u8],
    limit: u8,
    entries: &'a [Entry],
    best: Vec<(u8, u16, &'a str, usize)>,
}

impl Search<'_> {
    fn visit(
        &mut self,
        mut ids: &[usize],
        depth: usize,
        previous: u8,
        parent: &Row,
        grandparent: &Row,
    ) {
        if let Some(&id) = ids.first()
            && self.entries[id].folded_word.len() == depth
        {
            let distance = parent[self.query.len()];
            if distance <= self.limit {
                let entry = &self.entries[id];
                let candidate = (distance, entry.rank, entry.folded_word.as_str(), id);
                let at = self.best.partition_point(|other| *other < candidate);
                if at < 5 {
                    self.best.insert(at, candidate);
                    self.best.truncate(5);
                }
            }
            ids = &ids[1..];
        }
        if depth >= self.query.len() + usize::from(self.limit) {
            return;
        }
        while let Some(&first) = ids.first() {
            let letter = self.entries[first].folded_word.as_bytes()[depth];
            let end =
                ids.partition_point(|&id| self.entries[id].folded_word.as_bytes()[depth] == letter);
            let mut row = [self.limit + 1; MAX + 1];
            row[0] = (depth + 1) as u8;
            let mut minimum = row[0];
            let radius = usize::from(self.limit);
            for col in (depth + 1).saturating_sub(radius).max(1)
                ..=(depth + 1 + radius).min(self.query.len())
            {
                row[col] = (parent[col] + 1)
                    .min(row[col - 1] + 1)
                    .min(parent[col - 1] + u8::from(letter != self.query[col - 1]));
                if col >= 2 && previous == self.query[col - 1] && letter == self.query[col - 2] {
                    row[col] = row[col].min(grandparent[col - 2] + 1);
                }
                minimum = minimum.min(row[col]);
            }
            if minimum <= self.limit {
                self.visit(&ids[..end], depth + 1, letter, &row, parent);
            }
            ids = &ids[end..];
        }
    }
}

pub(super) fn lookup(query: &str, entries: &[Entry], cache: &OnceCell<Index>) -> Corrections {
    let query = query.trim();
    if !(3..=MAX).contains(&query.len()) || !query.bytes().all(|byte| byte.is_ascii_alphabetic()) {
        return Corrections::default();
    }
    let query = query.to_ascii_lowercase();
    let index = cache.get_or_init(|| Index::build(entries));
    if index.find(&query, entries).is_some() {
        return Corrections::default();
    }
    let lexical = nearby(&query, entries, index);
    if ENGLISH.check(&query) {
        return Corrections {
            preview: false,
            ..lexical
        };
    }
    let mut suggested = Vec::new();
    ENGLISH
        .suggester()
        .with_ngram_suggestions(false)
        .suggest(&query, &mut suggested);
    let mut english = suggested.iter().filter_map(|word| {
        index
            .find(&word.to_ascii_lowercase(), entries)
            .map(|id| entries[id].headword.clone())
    });
    let mut words = Vec::with_capacity(5);
    let first = english.next();
    let preview = lexical.preview && first.as_ref() == lexical.words.first();
    words.extend(first);
    let mut local = lexical.words.into_iter();
    while words.len() < 5 {
        let pair = [local.next(), english.next()];
        if pair.iter().all(Option::is_none) {
            break;
        }
        for word in pair.into_iter().flatten() {
            if words.len() < 5 && !words.contains(&word) {
                words.push(word);
            }
        }
    }
    Corrections { words, preview }
}

impl Index {
    fn find(&self, word: &str, entries: &[Entry]) -> Option<usize> {
        self.0
            .binary_search_by(|id| entries[*id].folded_word.as_str().cmp(word))
            .ok()
            .map(|at| self.0[at])
    }
}

fn nearby(query: &str, entries: &[Entry], index: &Index) -> Corrections {
    let mut search = Search {
        query: query.as_bytes(),
        entries,
        limit: if query.len() >= 6 { 2 } else { 1 },
        best: Vec::new(),
    };
    let origin = std::array::from_fn(|col| col as u8);
    search.visit(&index.0, 0, 0, &origin, &origin);
    let Some(&(distance, rank, _, _)) = search.best.first() else {
        return Corrections::default();
    };
    if distance == 0 {
        return Corrections::default();
    }
    let preview = query.len() >= 6
        && (distance == 1 || query.len() >= 8)
        && rank <= 30_000
        && search
            .best
            .get(1)
            .is_none_or(|&(next_distance, next_rank, _, _)| {
                if distance < next_distance {
                    rank <= next_rank.saturating_mul(4)
                } else {
                    u32::from(rank) * 12 < u32::from(next_rank)
                }
            });
    Corrections {
        words: search
            .best
            .into_iter()
            .map(|(_, _, _, id)| entries[id].headword.clone())
            .collect(),
        preview,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexicon::Lexicon;

    #[test]
    fn bundled_lookups_preview_typos_without_overriding_literal_results() {
        let lex = Lexicon::bundled();
        let (hits, corrections) = lex.lookup("DICTIONRAY");
        assert!(corrections.preview);
        assert_eq!(lex.0[hits[0]].headword, "dictionary");
        let (hits, corrections) = lex.lookup("acomodation");
        assert!(!corrections.preview && hits.is_empty());
        assert_eq!(corrections.words[0], "accommodation");
        for query in [
            "dictionary",
            "wrote",
            "cha2",
            "lvcha",
            "茶",
            "by the way",
            "dictio",
        ] {
            let (hits, corrections) = lex.lookup(query);
            assert!(!hits.is_empty() && corrections.words.is_empty(), "{query}");
        }
        for query in ["", "ab", "茶茶", "abc123", "two words", &"x".repeat(1000)] {
            assert!(lex.corrections(query).words.is_empty(), "{query}");
        }
        assert_eq!(
            include_bytes!("../../data/ecdict-ranks.bin").len(),
            2 * include_str!("../../data/ecdict.tsv").lines().count()
        );
    }

    #[test]
    fn ambiguous_and_unranked_words_are_choices_and_index_can_change() {
        let mut lex = Lexicon::load("");
        for (word, rank) in [("crane", 200), ("crate", 100), ("CRATE", 500)] {
            let mut entry = Entry::glossary(Source::Imported("Glossary".into()), word, "", "item");
            entry.rank = rank;
            lex.0.push(entry);
        }
        let choices = lex.corrections("crade");
        assert_eq!(choices.words.len(), 2);
        assert!(
            ["crate", "crane"]
                .iter()
                .all(|word| choices.words.iter().any(|candidate| candidate == *word))
        );
        assert!(!choices.preview);
        lex.0.clear();
        lex.0.push(Entry::glossary(
            Source::Imported("Local".into()),
            "froxglove",
            "",
            "item",
        ));
        lex.invalidate_spelling();
        assert!(lex.corrections("crade").words.is_empty());
        let choices = lex.corrections("froxlgove");
        assert_eq!(choices.words, ["froxglove"]);
        assert!(!choices.preview);
    }

    #[test]
    fn phonetic_suggestions_must_open_an_installed_headword() {
        let mut lex = Lexicon::load("");
        lex.0.push(Entry::glossary(
            Source::Imported("Local".into()),
            "Phone",
            "",
            "a telephone",
        ));
        let options = lex.corrections("fone");
        assert_eq!(options.words, ["Phone"]);
        assert!(!options.preview);
        lex.0.clear();
        lex.invalidate_spelling();
        assert!(lex.corrections("fone").words.is_empty());
    }

    #[test]
    #[ignore = "set LEAFDICT_SPELL_TESTSET to a local Norvig-format evaluation file"]
    fn evaluate_lookup_policy() {
        let lex = Lexicon::bundled();
        let cases =
            std::fs::read_to_string(std::env::var_os("LEAFDICT_SPELL_TESTSET").unwrap()).unwrap();
        let (mut total, mut offered, mut previews, mut correct) = (0, 0, 0, 0);
        let mut latencies = Vec::new();
        prepare_english();
        for line in cases.lines() {
            let (expected, typos) = line.split_once(':').unwrap();
            for typo in typos.split_whitespace() {
                let start = std::time::Instant::now();
                let (_, choices) = lex.lookup(typo);
                latencies.push(start.elapsed());
                total += 1;
                let shown = if choices.preview {
                    &choices.words[..1]
                } else {
                    &choices.words
                };
                offered +=
                    usize::from(shown.iter().any(|word| word.eq_ignore_ascii_case(expected)));
                if choices.preview {
                    previews += 1;
                    correct += usize::from(choices.words[0].eq_ignore_ascii_case(expected));
                }
            }
        }
        println!(
            "Expected spelling offered: {offered}/{total}; correct automatic previews: {correct}/{previews}"
        );
        latencies.sort_unstable();
        println!(
            "End-to-end lookup p95: {:?}",
            latencies[latencies.len() * 95 / 100]
        );
    }
}
