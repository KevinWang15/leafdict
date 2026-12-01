use crate::{
    article,
    lexicon::{Entry, Source},
};
use mdictlib::{MddFile, MdxFile};
use rusqlite::{Connection, OpenFlags, OptionalExtension, params};
mod linked;
pub use linked::install;
#[cfg(test)]
mod tests;
use std::{
    fs, io,
    path::{Path, PathBuf},
};

const ARTICLE_MIB: usize = 16;
const ARTICLE_BYTES: usize = ARTICLE_MIB << 20;

fn article_too_large() -> io::Error {
    invalid(format!(
        "An MDX article exceeds {ARTICLE_MIB} MiB after decoding or combining definitions"
    ))
}

fn record_error(err: mdictlib::Error, kind: &str) -> io::Error {
    match err {
        mdictlib::Error::LimitExceeded {
            limit: "materialized_record_bytes",
            max,
            ..
        } => invalid(format!(
            "One {kind} needs more than {} MiB to decode",
            max >> 20
        )),
        err => invalid(err),
    }
}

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
    if html.len() > ARTICLE_BYTES {
        return Err(article_too_large());
    }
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
        if result.len() > ARTICLE_BYTES {
            return Err(article_too_large());
        }
    }
    result.push_str(remaining);
    result.push_str(close);
    if result.len() > ARTICLE_BYTES {
        return Err(article_too_large());
    }
    Ok(result.into())
}

pub fn load(path: &Path, name: &str) -> io::Result<Vec<Entry>> {
    let conn = db(path)?;
    let mut query = conn
        .prepare(if linked::is_linked(&conn)? {
            "SELECT DISTINCT word, '' FROM entries ORDER BY word"
        } else {
            "SELECT word, preview FROM entries ORDER BY word"
        })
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

pub fn read_article(path: &Path, word: &str) -> io::Result<article::Article> {
    let conn = db(path)?;
    let mut linked = linked::is_linked(&conn)?
        .then(|| linked::Reader::open(&conn))
        .transpose()?;
    let html = resolve(&conn, linked.as_ref(), word)?;
    article::parse(&html, |key, limit| match &mut linked {
        Some(reader) => reader.resource(key, limit).ok().flatten(),
        None => resource(&conn, key, limit),
    })
}

pub fn preview(path: &Path, word: &str) -> io::Result<String> {
    let conn = db(path)?;
    let linked = linked::is_linked(&conn)?
        .then(|| linked::Reader::open(&conn))
        .transpose()?;
    Ok(article::plain(&resolve(&conn, linked.as_ref(), word)?))
}

fn resolve(
    conn: &Connection,
    linked: Option<&linked::Reader<'_>>,
    word: &str,
) -> io::Result<String> {
    let mut key = word.to_string();
    let mut visited = std::collections::HashSet::new();
    for _ in 0..16 {
        if !visited.insert(key.clone()) {
            break;
        }
        let html: String = if let Some(reader) = linked {
            reader.html(&key)?
        } else {
            conn.query_row("SELECT html FROM entries WHERE word=?1", [&key], |row| {
                row.get(0)
            })
            .map_err(invalid)?
        };
        if let Some(next) = html.trim().strip_prefix("@@@LINK=") {
            key = next.trim().into();
        } else {
            return Ok(html);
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
    let conn = db(path)?;
    if linked::is_linked(&conn)? {
        linked::Reader::open(&conn)?.resource(key, 32 << 20)?
    } else {
        resource(&conn, key, 32 << 20)
    }
    .ok_or_else(|| invalid("Recording not found in this dictionary's MDD"))
}
