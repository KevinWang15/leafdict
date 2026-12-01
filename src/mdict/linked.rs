use super::*;
use std::{collections::HashMap, io::Read, time::UNIX_EPOCH};

pub(super) fn is_linked(conn: &Connection) -> io::Result<bool> {
    match conn
        .query_row("PRAGMA user_version", [], |row| row.get::<_, u32>(0))
        .map_err(invalid)?
    {
        0 => Ok(false),
        1 => Ok(true),
        _ => Err(invalid(
            "Unsupported dictionary index. Choose the MDX again in Dictionaries.",
        )),
    }
}

fn stamp(path: &Path) -> io::Result<(u64, String)> {
    let meta = fs::metadata(path)?;
    Ok((
        meta.len(),
        meta.modified()?
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
            .to_string(),
    ))
}

fn remember(conn: &Connection, id: usize, path: &Path) -> io::Result<()> {
    let (len, modified) = stamp(path)?;
    let path = path
        .to_str()
        .ok_or_else(|| invalid("Dictionary location is not valid Unicode"))?;
    conn.execute(
        "INSERT INTO files VALUES (?1,?2,?3,?4)",
        params![id, path, len, modified],
    )
    .map_err(invalid)?;
    Ok(())
}

fn source(conn: &Connection, id: usize) -> io::Result<PathBuf> {
    let (path, len, modified): (String, u64, String) = conn
        .query_row(
            "SELECT path, bytes, modified FROM files WHERE id=?1",
            [id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .map_err(invalid)?;
    let path = PathBuf::from(path);
    if stamp(&path).ok() != Some((len, modified)) {
        return Err(invalid(format!(
            "{} moved, changed, or is unavailable. Choose the MDX again in Dictionaries → Browse…",
            path.display()
        )));
    }
    Ok(path)
}

pub fn install(path: &Path, dir: &Path, name: &str) -> io::Result<(String, Vec<Entry>)> {
    let path = path.canonicalize()?;
    let book = MdxFile::open(&path).map_err(invalid)?;
    if book.len() > 1_000_000 {
        return Err(invalid("More than one million headwords in this MDX"));
    }
    fs::create_dir_all(dir)?;
    let temp = tempfile::NamedTempFile::new_in(dir)?;
    let mut conn = Connection::open(temp.path()).map_err(invalid)?;
    let tx = conn.transaction().map_err(invalid)?;
    tx.execute_batch("PRAGMA user_version=1;
        CREATE TABLE files(id INTEGER PRIMARY KEY, path TEXT NOT NULL, bytes INTEGER NOT NULL, modified TEXT NOT NULL);
        CREATE TABLE entries(word TEXT NOT NULL, ordinal INTEGER NOT NULL, PRIMARY KEY(word,ordinal)) WITHOUT ROWID;
        CREATE TABLE resources(key TEXT PRIMARY KEY, volume INTEGER NOT NULL, ordinal INTEGER NOT NULL) WITHOUT ROWID;").map_err(invalid)?;
    remember(&tx, 0, &path)?;
    {
        let mut add = tx
            .prepare("INSERT INTO entries VALUES (?1,?2)")
            .map_err(invalid)?;
        for key in book.keys() {
            let key = key.map_err(invalid)?;
            let word = key.key().trim();
            if !word.is_empty() && word.len() <= 1024 && !word.chars().any(char::is_control) {
                add.execute(params![word, key.ordinal().get()])
                    .map_err(invalid)?;
            }
        }
    }
    for (index, file) in companions(&path)?.into_iter().enumerate() {
        let volume = index + 1;
        remember(&tx, volume, &file)?;
        let media = MddFile::open(file).map_err(invalid)?;
        let mut add = tx
            .prepare("INSERT OR IGNORE INTO resources VALUES (?1,?2,?3)")
            .map_err(invalid)?;
        for key in media.keys() {
            let key = key.map_err(invalid)?;
            if let Some(normal) = resource_key(key.key()) {
                add.execute(params![normal, volume, key.ordinal().get()])
                    .map_err(invalid)?;
            }
        }
    }
    tx.commit().map_err(invalid)?;
    drop(conn);
    let entries = load(temp.path(), name)?;
    if entries.is_empty() {
        return Err(invalid("No usable headwords"));
    }
    temp.persist(dir.join(format!("{name}.sqlite")))?;
    Ok((name.to_owned(), entries))
}

pub(super) struct Reader<'a> {
    conn: &'a Connection,
    path: PathBuf,
    book: MdxFile,
    volumes: HashMap<usize, MddFile>,
}

impl<'a> Reader<'a> {
    pub(super) fn open(conn: &'a Connection) -> io::Result<Self> {
        let path = source(conn, 0)?;
        let book = MdxFile::open(&path).map_err(invalid)?;
        Ok(Self {
            conn,
            path,
            book,
            volumes: HashMap::new(),
        })
    }

    pub(super) fn html(&self, word: &str) -> io::Result<String> {
        let styles = marker_styles(self.book.header().attribute("StyleSheet").unwrap_or(""));
        let mut statement = self
            .conn
            .prepare("SELECT ordinal FROM entries WHERE word=?1 ORDER BY ordinal")
            .map_err(invalid)?;
        let ordinals = statement
            .query_map([word], |row| row.get::<_, u64>(0))
            .map_err(invalid)?;
        let mut html = String::new();
        let mut found = false;
        for ordinal in ordinals {
            let record = self
                .book
                .entry_at(ordinal.map_err(invalid)?.into())
                .map_err(|err| record_error(err, "MDX record"))?
                .filter(|entry| entry.key().trim() == word)
                .ok_or_else(|| {
                    invalid("Dictionary index is stale. Choose the MDX again in Dictionaries.")
                })?;
            let body = expand_markers(record.text().trim_end_matches('\0'), &styles)?;
            let separator = if found { "<br>" } else { "" };
            if html.len() + separator.len() + body.len() > ARTICLE_BYTES {
                return Err(article_too_large());
            }
            html.push_str(separator);
            html.push_str(&body);
            found = true;
        }
        if !found {
            return Err(invalid(format!("Headword not found: {word}")));
        }
        Ok(html)
    }

    pub(super) fn resource(&mut self, key: &str, limit: usize) -> io::Result<Option<Vec<u8>>> {
        let hit: Option<(usize, u64)> = self
            .conn
            .query_row(
                "SELECT volume,ordinal FROM resources WHERE key=?1",
                [key],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()
            .map_err(invalid)?;
        if let Some((id, ordinal)) = hit {
            let media = match self.volumes.entry(id) {
                std::collections::hash_map::Entry::Vacant(slot) => {
                    slot.insert(MddFile::open(source(self.conn, id)?).map_err(invalid)?)
                }
                std::collections::hash_map::Entry::Occupied(slot) => slot.into_mut(),
            };
            let Some(span) = media.span_at(ordinal.into()).map_err(invalid)? else {
                return Ok(None);
            };
            if span.len() > limit as u64 || resource_key(span.key()).as_deref() != Some(key) {
                return Ok(None);
            }
            return Ok(Some(span.read().map_err(invalid)?.into_parts().1));
        }
        let css = self.path.with_extension("css");
        if css
            .file_name()
            .and_then(|s| s.to_str())
            .and_then(resource_key)
            .as_deref()
            == Some(key)
            && fs::symlink_metadata(&css)
                .is_ok_and(|m| m.is_file() && m.len() <= limit.min(128 << 10) as u64)
        {
            let cap = limit.min(128 << 10);
            let mut bytes = Vec::new();
            fs::File::open(css)?
                .take(cap as u64 + 1)
                .read_to_end(&mut bytes)?;
            return Ok((bytes.len() <= cap).then_some(bytes));
        }
        Ok(None)
    }
}
