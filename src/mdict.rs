use crate::{
    article,
    lexicon::{Entry, Source},
};
use mdictlib::{Limits, MddFile, MdxFile, OpenOptions};
use rusqlite::{Connection, OpenFlags, OptionalExtension, params};
#[cfg(test)]
mod tests;
use std::{
    fs, io,
    path::{Path, PathBuf},
};

fn invalid(err: impl std::fmt::Display) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, err.to_string())
}

pub fn is_book(name: &str) -> bool {
    name.to_ascii_lowercase().ends_with(".mdx")
}

pub fn resource_key(raw: &str) -> Option<String> {
    let raw = percent_encoding::percent_decode_str(raw.trim())
        .decode_utf8()
        .ok()?;
    let raw = raw.replace('\\', "/");
    if raw.starts_with("//")
        || raw.contains([':', '?', '#'])
        || raw.chars().any(char::is_control)
        || raw.len() > 2048
    {
        return None;
    }
    let mut parts = Vec::new();
    for part in raw.split('/') {
        match part {
            "" | "." => (),
            ".." => return None,
            _ => parts.push(part),
        }
    }
    (!parts.is_empty()).then(|| parts.join("/").to_lowercase())
}

fn companions(path: &Path) -> io::Result<Vec<PathBuf>> {
    let stem = path
        .file_stem()
        .and_then(|name| name.to_str())
        .unwrap_or_default()
        .to_lowercase();
    let parent = path
        .parent()
        .filter(|dir| !dir.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut found = Vec::new();
    for item in fs::read_dir(parent)? {
        let item = item?;
        let name = item.file_name().to_string_lossy().to_lowercase();
        let Some(tail) = name.strip_prefix(&stem) else {
            continue;
        };
        let volume = if tail == ".mdd" {
            Some(0)
        } else {
            tail.strip_prefix('.')
                .and_then(|s| s.strip_suffix(".mdd"))
                .filter(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
                .and_then(|s| s.parse::<u32>().ok())
        };
        if let Some(volume) = volume
            && item.file_type()?.is_file()
        {
            found.push((volume, item.path()));
        }
    }
    found.sort();
    Ok(found.into_iter().map(|(_, path)| path).collect())
}

fn db(path: &Path) -> io::Result<Connection> {
    Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY).map_err(invalid)
}

type Markers<'a> = std::collections::HashMap<&'a str, (&'a str, &'a str)>;

fn marker_styles(header: &str) -> Markers<'_> {
    let mut styles = Markers::new();
    let mut lines = header.trim_start_matches(['\n', '\r']).lines();
    while let (Some(id), Some(open), Some(close)) = (lines.next(), lines.next(), lines.next()) {
        if !id.is_empty() && id.bytes().all(|byte| byte.is_ascii_digit()) {
            styles.insert(id, (open, close));
        }
    }
    styles
}

fn expand_markers<'a>(
    html: &'a str,
    styles: &Markers<'_>,
) -> io::Result<std::borrow::Cow<'a, str>> {
    if styles.is_empty() || !html.contains('\x60') {
        return Ok(html.into());
    }
    let mut result = String::new();
    let mut remaining = html;
    let mut close = "";
    while let Some((before, tail)) = remaining.split_once('\x60') {
        result.push_str(before);
        let digits = tail.bytes().take(9).take_while(u8::is_ascii_digit).count();
        if digits > 0
            && tail.as_bytes().get(digits) == Some(&0x60)
            && let Some((start, end)) = styles.get(&tail[..digits])
        {
            result.push_str(close);
            result.push_str(start);
            close = end;
            remaining = &tail[digits + 1..];
        } else {
            result.push('\x60');
            remaining = tail;
        }
        if result.len() > 1 << 20 {
            return Err(invalid("Expanded MDX entry exceeds 1 MiB"));
        }
    }
    result.push_str(remaining);
    result.push_str(close);
    if result.len() > 1 << 20 {
        return Err(invalid("Expanded MDX entry exceeds 1 MiB"));
    }
    Ok(result.into())
}

pub fn load(path: &Path, name: &str) -> io::Result<Vec<Entry>> {
    let conn = db(path)?;
    let mut query = conn
        .prepare("SELECT word, preview FROM entries ORDER BY word")
        .map_err(invalid)?;
    let source = Source::Imported(name.into());
    let rows = query
        .query_map([], |row| {
            let word: String = row.get(0)?;
            let preview: String = row.get(1)?;
            Ok(Entry::glossary(source.clone(), &word, "", &preview))
        })
        .map_err(invalid)?;
    rows.collect::<Result<_, _>>().map_err(invalid)
}

pub fn install(path: &Path, dir: &Path, name: &str) -> io::Result<(String, Vec<Entry>)> {
    let opts =
        OpenOptions::new().with_limits(Limits::new().with_materialized_record_bytes(1 << 20));
    let book = MdxFile::open_with_options(path, &opts).map_err(invalid)?;
    let styles = marker_styles(book.header().attribute("StyleSheet").unwrap_or(""));
    if book.is_empty() || book.len() > 300_000 {
        return Err(invalid("Expected 1–300,000 MDX entries"));
    }
    fs::create_dir_all(dir)?;
    let temp = tempfile::NamedTempFile::new_in(dir)?;
    let mut conn = Connection::open(temp.path()).map_err(invalid)?;
    conn.execute_batch(
        "CREATE TABLE entries(word TEXT PRIMARY KEY, html TEXT NOT NULL, preview TEXT NOT NULL);
        CREATE TABLE media(key TEXT PRIMARY KEY, data BLOB NOT NULL);",
    )
    .map_err(invalid)?;
    let tx = conn.transaction().map_err(invalid)?;
    let mut total = 0usize;
    let mut previews = 0usize;
    {
        let mut add = tx.prepare("INSERT INTO entries VALUES (?1,?2,?3) ON CONFLICT(word) DO UPDATE SET html=html||'<br>'||excluded.html, preview=preview||char(10)||excluded.preview WHERE length(CAST(html AS BLOB))+length(CAST(excluded.html AS BLOB))+4 <= 1048576").map_err(invalid)?;
        for item in book.entries() {
            let item = item.map_err(invalid)?;
            let word = item.key().trim();
            let html = item.text().trim_end_matches('\0');
            if word.is_empty() || word.len() > 1024 || word.chars().any(char::is_control) {
                continue;
            }
            let html = expand_markers(html, &styles)?;
            total += html.len();
            let preview = if let Some(target) = html.trim().strip_prefix("@@@LINK=") {
                format!("See {}", target.trim())
            } else {
                article::plain(&html)
            };
            previews += word.len() + preview.len();
            if total > 1024 << 20 || previews > 96 << 20 {
                return Err(invalid("MDX text exceeds import limit"));
            }
            if add.execute(params![word, html, preview]).map_err(invalid)? == 0 {
                return Err(invalid("Combined entry exceeds 1 MiB"));
            }
        }
    }
    let opts =
        OpenOptions::new().with_limits(Limits::new().with_materialized_record_bytes(32 << 20));
    let mut media_bytes = 0u64;
    let mut media_count = 0u64;
    for path in companions(path)? {
        let media = MddFile::open_with_options(path, &opts).map_err(invalid)?;
        media_count += media.len();
        if media_count > 500_000 {
            return Err(invalid("Too many MDD resources"));
        }
        let mut add = tx
            .prepare("INSERT OR IGNORE INTO media VALUES (?1,?2)")
            .map_err(invalid)?;
        for resource in media.resources() {
            let resource = resource.map_err(invalid)?;
            media_bytes += resource.bytes().len() as u64;
            if media_bytes > 4 << 30 {
                return Err(invalid("MDD resources exceed 4 GiB"));
            }
            if let Some(key) = resource_key(resource.key()) {
                add.execute(params![key, resource.bytes()])
                    .map_err(invalid)?;
            }
        }
    }
    let css = path.with_extension("css");
    if fs::symlink_metadata(&css).is_ok_and(|meta| meta.is_file() && meta.len() <= 128 << 10)
        && let Some(key) = css
            .file_name()
            .and_then(|n| n.to_str())
            .and_then(resource_key)
    {
        use std::io::Read;
        let mut bytes = Vec::new();
        fs::File::open(&css)?
            .take((128 << 10) + 1)
            .read_to_end(&mut bytes)?;
        if bytes.len() <= 128 << 10 {
            tx.execute(
                "INSERT OR IGNORE INTO media VALUES (?1,?2)",
                params![key, bytes],
            )
            .map_err(invalid)?;
        }
    }
    tx.commit().map_err(invalid)?;
    drop(conn);
    let entries = load(temp.path(), name)?;
    if entries.is_empty() {
        return Err(invalid("No usable headwords"));
    }
    temp.persist(dir.join(format!("{name}.sqlite")))?;
    Ok((name.into(), entries))
}

pub fn read_article(path: &Path, word: &str) -> io::Result<article::Article> {
    let conn = db(path)?;
    let mut key = word.to_string();
    let mut visited = std::collections::HashSet::new();
    for _ in 0..16 {
        if !visited.insert(key.clone()) {
            break;
        }
        let html: String = conn
            .query_row("SELECT html FROM entries WHERE word=?1", [&key], |row| {
                row.get(0)
            })
            .map_err(invalid)?;
        if let Some(next) = html.trim().strip_prefix("@@@LINK=") {
            key = next.trim().into();
        } else {
            return article::parse(&html, |key, limit| resource(&conn, key, limit));
        }
    }
    Err(invalid("Circular or overly deep MDX redirect"))
}

fn resource(conn: &Connection, key: &str, limit: usize) -> Option<Vec<u8>> {
    conn.query_row(
        "SELECT data FROM media WHERE key=?1 AND length(data)<=?2",
        params![key, limit],
        |row| row.get(0),
    )
    .optional()
    .ok()
    .flatten()
}

pub fn recording(path: &Path, key: &str) -> io::Result<Vec<u8>> {
    resource(&db(path)?, key, 32 << 20)
        .ok_or_else(|| invalid("Recording not found in this dictionary's MDD"))
}
