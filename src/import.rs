use crate::lexicon::{Entry, Source};
use flate2::read::MultiGzDecoder;
use std::{
    collections::BTreeMap,
    fs,
    io::{self, Read},
    path::Path,
};

const MAX_BYTES: usize = 64 << 20;
const MAX_WORDS: usize = 300_000;
type Words = BTreeMap<String, String>;

fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}

fn read(path: &Path, compressed: bool) -> io::Result<Vec<u8>> {
    let file = fs::File::open(path)
        .map_err(|err| io::Error::new(err.kind(), format!("{}: {err}", path.display())))?;
    let reader: Box<dyn Read> = if compressed {
        Box::new(MultiGzDecoder::new(file))
    } else {
        Box::new(file)
    };
    let mut bytes = Vec::new();
    reader.take(MAX_BYTES as u64 + 1).read_to_end(&mut bytes)?;
    if bytes.len() > MAX_BYTES {
        return Err(invalid("Dictionary file exceeds 64 MiB"));
    }
    Ok(bytes)
}

fn utf8(bytes: &[u8]) -> io::Result<&str> {
    std::str::from_utf8(bytes).map_err(|_| invalid("Dictionary text must be UTF-8"))
}

fn insert(words: &mut Words, word: &str, definition: &str, total: &mut usize) -> io::Result<()> {
    let word = word.trim();
    let definition = definition.trim();
    if word.is_empty()
        || word.len() > 1024
        || word.chars().any(char::is_control)
        || definition.is_empty()
        || definition.contains('\0')
    {
        return Err(invalid("Invalid headword or empty/non-text definition"));
    }
    *total += word.len() + definition.len() + 1;
    if *total > MAX_BYTES || words.len() >= MAX_WORDS {
        return Err(invalid("Dictionary too large"));
    }
    let value = words.entry(word.into()).or_default();
    if !value.is_empty() {
        value.push('\n');
    }
    value.push_str(definition);
    Ok(())
}

fn tsv(data: &str) -> io::Result<Words> {
    let mut words = Words::new();
    let mut total = 0;
    for (line, text) in data.trim_start_matches('\u{feff}').lines().enumerate() {
        if text.trim().is_empty() || (text.starts_with('#') && !text.contains('\t')) {
            continue;
        }
        let (word, definition) = text.split_once('\t').ok_or_else(|| {
            invalid(format!(
                "Line {}: expected headword<TAB>definition",
                line + 1
            ))
        })?;
        insert(
            &mut words,
            word,
            &definition.replace("\\n", "\n"),
            &mut total,
        )
        .map_err(|err| invalid(format!("Line {}: {err}", line + 1)))?;
    }
    Ok(words)
}

pub struct ExportRow {
    source: Source,
    word: gpui::SharedString,
    definition: String,
}

impl From<&Entry> for ExportRow {
    fn from(entry: &Entry) -> Self {
        Self {
            source: entry.source.clone(),
            word: entry.headword.clone(),
            definition: entry.definitions().collect::<Vec<_>>().join("\n"),
        }
    }
}

pub fn export(entries: &[ExportRow], directory: Option<&Path>) -> io::Result<String> {
    let mut text = String::from("# Leafdict word book\n");
    let mut source = None;
    for entry in entries {
        if source != Some(&entry.source) {
            source = Some(&entry.source);
            let credit = match source {
                Some(Source::Cedict) => {
                    "CC-CEDICT, MDBG and contributors · https://www.mdbg.net/chinese/dictionary?page=cc-cedict · https://creativecommons.org/licenses/by-sa/4.0/"
                }
                Some(Source::Ecdict) => "ECDICT · https://github.com/skywind3000/ECDICT · MIT",
                _ => entry.source.title(),
            };
            text.push_str("# ");
            text.push_str(credit);
            text.push('\n');
        }
        text.push_str(&entry.word);
        text.push('\t');
        let name = entry.source.title();
        let definition = if entry.definition.is_empty() && crate::mdict::is_book(name) {
            let index = directory
                .ok_or_else(|| invalid("Dictionary index unavailable"))?
                .join(format!("{name}.sqlite"));
            crate::mdict::preview(&index, &entry.word)?
        } else {
            entry.definition.clone()
        };
        text.push_str(&definition.replace('\n', "\\n").replace(['\t', '\r'], " "));
        text.push('\n');
    }
    Ok(text)
}

fn companion(path: &Path, extension: &str, compressed: &str) -> io::Result<Vec<u8>> {
    let plain = path.with_extension(extension);
    if plain.is_file() {
        read(&plain, false)
    } else {
        read(&path.with_extension(compressed), true)
    }
}

fn stardict(path: &Path) -> io::Result<Words> {
    let header = read(path, false)?;
    let mut lines = utf8(&header)?.lines();
    if lines.next() != Some("StarDict's dict ifo file") {
        return Err(invalid("Not a StarDict dictionary"));
    }
    let fields: BTreeMap<_, _> = lines.filter_map(|line| line.split_once('=')).collect();
    if fields.get("sametypesequence") != Some(&"m")
        || fields
            .get("idxoffsetbits")
            .is_some_and(|bits| *bits != "32")
    {
        return Err(invalid(
            "Only plain-text StarDict books (m, 32-bit index) are supported",
        ));
    }
    let index = companion(path, "idx", "idx.gz")?;
    if fields
        .get("idxfilesize")
        .and_then(|field| field.parse().ok())
        != Some(index.len())
    {
        return Err(invalid("Index size does not match .ifo"));
    }
    let data = companion(path, "dict", "dict.dz")?;
    let mut input = index.as_slice();
    let mut words = Words::new();
    let mut total = 0;
    let mut count = 0usize;
    while !input.is_empty() {
        let end = input
            .iter()
            .position(|byte| *byte == 0)
            .ok_or_else(|| invalid("Truncated index headword"))?;
        let word = utf8(&input[..end])?;
        let numbers = input
            .get(end + 1..end + 9)
            .ok_or_else(|| invalid("Truncated index offsets"))?;
        let offset = u32::from_be_bytes(numbers[..4].try_into().unwrap()) as usize;
        let len = u32::from_be_bytes(numbers[4..].try_into().unwrap()) as usize;
        let bytes = data
            .get(offset..)
            .and_then(|tail| tail.get(..len))
            .ok_or_else(|| invalid("Index references missing definition"))?;
        insert(&mut words, word, utf8(bytes)?, &mut total)?;
        input = &input[end + 9..];
        count += 1;
    }
    if fields.get("wordcount").and_then(|field| field.parse().ok()) != Some(count) {
        return Err(invalid("Entry count does not match .ifo"));
    }
    Ok(words)
}

fn entries(name: &str, words: Words) -> Vec<Entry> {
    let source = Source::Imported(name.into());
    words
        .into_iter()
        .map(|(word, definition)| Entry::glossary(source.clone(), &word, "", &definition))
        .collect()
}

pub fn install(path: &Path, directory: &Path) -> io::Result<(String, Vec<Entry>)> {
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .filter(|name| !name.chars().any(char::is_control))
        .ok_or_else(|| invalid("Invalid filename"))?;
    if crate::mdict::is_book(name) {
        return crate::mdict::install(path, directory, name);
    }
    let words = match path
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "tsv" => tsv(utf8(&read(path, false)?)?)?,
        "ifo" => stardict(path)?,
        _ => return Err(invalid("Choose a .mdx, .tsv or .ifo dictionary")),
    };
    if words.is_empty() {
        return Err(invalid("No entries found"));
    }
    fs::create_dir_all(directory)?;
    let mut temp = tempfile::NamedTempFile::new_in(directory)?;
    serde_json::to_writer(&mut temp, &words)?;
    temp.as_file().sync_all()?;
    temp.persist(directory.join(format!("{name}.json")))?;
    Ok((name.to_owned(), entries(name, words)))
}

pub fn load(directory: &Path) -> (Vec<Entry>, Vec<String>) {
    let mut all = Vec::new();
    let mut errors = Vec::new();
    let paths = match fs::read_dir(directory) {
        Ok(paths) => paths,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return (all, errors),
        Err(err) => return (all, vec![err.to_string()]),
    };
    for path in paths {
        let result = (|| -> io::Result<()> {
            let path = path?.path();
            let extension = path.extension().and_then(|ext| ext.to_str());
            if !matches!(extension, Some("json" | "sqlite")) {
                return Ok(());
            }
            let name = path
                .file_stem()
                .and_then(|name| name.to_str())
                .ok_or_else(|| invalid("Invalid stored filename"))?;
            if extension == Some("sqlite") {
                all.extend(crate::mdict::load(&path, name)?);
                return Ok(());
            }
            let words = serde_json::from_reader(fs::File::open(&path)?)
                .map_err(|err| invalid(format!("{name}: {err}")))?;
            all.extend(entries(name, words));
            Ok(())
        })();
        if let Err(err) = result {
            errors.push(err.to_string());
        }
    }
    (all, errors)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn word_book_export_can_be_imported_without_personal_marks() {
        let entry = Entry::glossary(
            Source::Imported("Travel".into()),
            "#platform",
            "",
            "first sense\nsecond / sense",
        );
        let text = export(&[ExportRow::from(&entry)], None).unwrap();
        let words = tsv(&text).unwrap();
        assert_eq!(words.len(), 1);
        assert_eq!(words["#platform"], entry.senses.as_str());
    }
    #[test]
    fn failed_replace_preserves_book_and_reimport_updates_it() {
        let temp = tempfile::tempdir().unwrap();
        let source = temp.path().join("Travel.tsv");
        let dir = temp.path().join("books");
        fs::write(
            &source,
            "\u{feff}train pass\t火车票\r\ntrain pass\tpass for rail travel",
        )
        .unwrap();
        let (_, first) = install(&source, &dir).unwrap();
        fs::write(&source, "no tab").unwrap();
        assert!(install(&source, &dir).is_err());
        let (stored, errors) = load(&dir);
        assert!(errors.is_empty());
        assert_eq!(stored[0].definitions().count(), 2);
        fs::write(&source, "train pass\tUpdated / meaning").unwrap();
        let (_, updated) = install(&source, &dir).unwrap();
        assert_eq!(first[0].key, updated[0].key);
        assert_eq!(
            updated[0].definitions().collect::<Vec<_>>(),
            ["Updated / meaning"]
        );
    }

    #[test]
    fn reads_compressed_stardict_and_rejects_bad_offset() {
        use std::io::Write;
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("demo.ifo");
        fs::write(&path,"StarDict's dict ifo file\nversion=2.4.2\nbookname=Demo\nwordcount=1\nidxfilesize=12\nsametypesequence=m").unwrap();
        let mut idx = b"cat\0".to_vec();
        idx.extend(0u32.to_be_bytes());
        idx.extend(3u32.to_be_bytes());
        fs::write(path.with_extension("idx"), &idx).unwrap();
        let mut gz = flate2::write::GzEncoder::new(
            fs::File::create(path.with_extension("dict.dz")).unwrap(),
            flate2::Compression::default(),
        );
        gz.write_all("猫".as_bytes()).unwrap();
        gz.finish().unwrap();
        assert_eq!(stardict(&path).unwrap()["cat"], "猫");
        idx[7] = 250;
        fs::write(path.with_extension("idx"), idx).unwrap();
        assert!(stardict(&path).is_err());
    }
}
