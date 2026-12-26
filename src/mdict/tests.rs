use super::*;
use crate::article::Block;

fn sample(root: &Path) -> PathBuf {
    let path = root.join("Field Guide.mdx");
    fs::write(&path, include_bytes!("../../docs/Field Guide.mdx")).unwrap();
    fs::write(
        path.with_extension("mdd"),
        include_bytes!("../../docs/Field Guide.mdd"),
    )
    .unwrap();
    path
}

#[test]
fn import_reload_redirect_render_and_decode_recording() {
    use soloud::{AudioExt, LoadExt, audio::WavStream};
    let temp = tempfile::tempdir().unwrap();
    let path = sample(temp.path());
    let shelf = temp.path().join("shelf");
    let (name, entries) = crate::import::install(&path, &shelf).unwrap();
    assert_eq!(entries.len(), 2);
    assert!(entries.iter().all(|entry| entry.senses.is_empty()));
    let (entries, errors) = crate::import::load(&shelf);
    assert!(errors.is_empty());
    assert_eq!(entries.len(), 2);
    let path = shelf.join(format!("{name}.sqlite"));
    let article = read_article(&path, "optical prism").unwrap();
    assert!(article.plain_text().contains("transparent optical element"));
    assert!(!article.plain_text().contains("@@@LINK"));
    let heading = article
        .0
        .iter()
        .find_map(|block| match block {
            Block::Text(text, runs, _) if text.contains("FIELD GUIDE") => Some(runs),
            _ => None,
        })
        .unwrap();
    assert_eq!(heading[0].1.color, Some(gpui::rgb(0x23726b).into()));
    assert_eq!(heading[0].1.font_weight, Some(gpui::FontWeight::BOLD));
    assert!(article.0.iter().any(|block| matches!(block,Block::Picture(image,width,_) if *width==440. && image.size(0).width.0==880)));
    let bytes = recording(&path, article.first_sound().unwrap()).unwrap();
    assert!(bytes.starts_with(b"OggS"));
    let mut clip = WavStream::default();
    clip.load_mem(&bytes).unwrap();
    assert!((0.8..1.2).contains(&clip.length()));
}

#[test]
fn multi_megabyte_record_survives_import_merge_and_lookup() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("Long entries.mdx");
    let shelf = temp.path().join("shelf");
    let mut book = mdictlib::MdxBuilder::new();
    let mut html = "<p>First sense</p><!--".to_owned();
    let tail = "--><p>End of long record</p>";
    html.push_str(&"x".repeat(2_631_812 - html.len() - tail.len()));
    html.push_str(tail);
    book.add_entry("example", &html).unwrap();
    book.add_entry("example", "<p>Second sense</p>").unwrap();
    book.finish(fs::File::create(&path).unwrap()).unwrap();
    let (name, entries) = crate::import::install(&path, &shelf).unwrap();
    assert_eq!(entries.len(), 1);
    let installed = shelf.join(format!("{name}.sqlite"));
    assert!(fs::metadata(&installed).unwrap().len() < 64 << 10);
    assert!(
        preview(&installed, "example")
            .unwrap()
            .contains("First sense")
    );
    let visible = read_article(&installed, "example").unwrap().plain_text();
    for expected in ["First sense", "End of long record", "Second sense"] {
        assert!(visible.contains(expected));
    }
}

#[test]
fn oversized_unopened_entry_does_not_block_other_headwords() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("Big.mdx");
    let shelf = temp.path().join("shelf");
    let mut book = mdictlib::MdxBuilder::new();
    book.add_entry("huge", &"x".repeat(ARTICLE_BYTES + 1))
        .unwrap();
    book.add_entry("small", "Still readable").unwrap();
    book.finish(fs::File::create(&path).unwrap()).unwrap();
    crate::import::install(&path, &shelf).unwrap();
    let index = shelf.join("Big.mdx.sqlite");
    assert_eq!(preview(&index, "small").unwrap(), "Still readable");
    assert!(read_article(&index, "huge").is_err());
    fs::remove_file(path).unwrap();
    assert!(
        preview(&index, "small")
            .unwrap_err()
            .to_string()
            .contains("Browse")
    );
}

#[test]
fn pre_linked_sqlite_copies_still_work_without_an_original() {
    let temp = tempfile::tempdir().unwrap();
    let index = temp.path().join("Previous.mdx.sqlite");
    db_fixture(&index);
    assert_eq!(
        load(&index, "Previous.mdx").unwrap()[0].senses.as_str(),
        "old preview"
    );
    assert_eq!(
        read_article(&index, "test").unwrap().plain_text(),
        "old article"
    );
    assert_eq!(recording(&index, "clip").unwrap(), b"abc");
}

fn db_fixture(index: &Path) {
    let conn = Connection::open(index).unwrap();
    conn.execute_batch(
        "CREATE TABLE entries(word TEXT, html TEXT, preview TEXT);
        INSERT INTO entries VALUES ('test','<p>old article</p>','old preview');
        CREATE TABLE media(key TEXT, data BLOB);
        INSERT INTO media VALUES ('clip',X'616263');",
    )
    .unwrap();
}

#[test]
fn bad_companion_cannot_replace_working_install() {
    let temp = tempfile::tempdir().unwrap();
    let path = sample(temp.path());
    let shelf = temp.path().join("shelf");
    crate::import::install(&path, &shelf).unwrap();
    fs::write(path.with_extension("1.mdd"), b"not an archive").unwrap();
    assert!(crate::import::install(&path, &shelf).is_err());
    assert_eq!(
        read_article(&shelf.join("Field Guide.mdx.sqlite"), "prism")
            .unwrap()
            .first_sound(),
        Some("audio/prism.ogg")
    );
}

#[test]
fn large_styled_entries_remain_bounded() {
    let styles = marker_styles("1\n<b>\n</b>");
    let record = format!("\x601\x60{}", "a".repeat(2 << 20));
    let expanded = expand_markers(&record, &styles).unwrap();
    assert!(expanded.starts_with("<b>") && expanded.ends_with("</b>"));
    let near_limit = format!("\x601\x60{}", "a".repeat(ARTICLE_BYTES - 3));
    assert!(expand_markers(&near_limit, &styles).is_err());
    assert!(expand_markers(&"a".repeat(ARTICLE_BYTES + 1), &Markers::new()).is_err());
}

#[test]
fn resource_references_stay_inside_the_book() {
    for key in [
        "../secret",
        "%2E%2E/secret",
        "https://example.org/a",
        "file:///x",
        r"\\share\x",
        "C:/a",
        "data:audio/wav,a",
    ] {
        assert!(resource_key(key).is_none(), "{key}");
    }
    assert_eq!(
        resource_key(r"\Audio\Word%20One.ogg").as_deref(),
        Some("audio/word one.ogg")
    );
    let article = article::parse(r#"<script>hidden()</script><img src="../x" alt="missing"><audio src="sample.mp3"></audio>"#, |_,_|panic!("unexpected resource access")).unwrap();
    assert_eq!(article.first_sound(), Some("sample.mp3"));
    assert!(matches!(&article.0[0], Block::Text(text, _, _) if text == "[missing]"));
}

#[test]
fn styled_dictionary_roles_keep_their_layout_and_text_ranges() {
    let html = concat!(
        r#"<link rel="stylesheet" href="flow.css">"#,
        r#"<span class="duplicate" style="display:inline">parity</span><b>parity</b>"#,
        r#"<span class="field">noun</span><span class="field">[uncountable]</span>"#,
        r#"<span class="row"><b class="badge">WORD ORIGIN</b><b>parity</b></span>"#,
        r#"<span class="row">See <b>equal rights</b>.</span>"#,
        r#"<span class="row">The rights are equal.</span><span class="row"><b>equal opportunities</b>: a chance for everyone.</span>"#,
    );
    let css = ".duplicate{display:none!important}.field{margin:0 .3em}.row{display:block}.badge{background-color:#555;color:white}";
    let article = article::parse(html, |key, _| {
        (key == "flow.css").then(|| css.as_bytes().to_vec())
    })
    .unwrap();
    assert_eq!(
        article.plain_text(),
        "parity noun [uncountable]\nWORD ORIGIN parity\nSee equal rights.\nThe rights are equal.\nequal opportunities: a chance for everyone."
    );
    let Block::Text(line, runs, _) = &article.0[1] else {
        panic!("expected text");
    };
    assert_eq!(&line[runs[0].0.clone()], "WORD ORIGIN");
    assert_eq!(&line[runs[1].0.clone()], "parity");
    assert!(runs[0].1.background_color.is_some() && runs[1].1.background_color.is_none());
}

#[test]
fn spacing_does_not_split_styled_words_or_chinese_and_respects_boundaries() {
    let html = concat!(
        "<p>un<b>equal</b>, 水<i>平</i>。 <span hidden>skip</span>O<i>’</i>Brien</p>",
        "<p><span class=HWD>parity</span><span class=POS>noun</span>, <span class=GRAM>formal</span>.</p>",
        "<p><b style='padding-right:4px'>one</b>  two<span style='margin-left:0'>fold</span></p>",
        "<table><tr><td>平等</td><td>equality</td></tr></table>"
    );
    let article = article::parse(html, |_, _| None).unwrap();
    assert_eq!(
        article.plain_text(),
        "unequal, 水平。 O’Brien\nparity noun, formal.\none twofold\n平等 equality"
    );
}

#[test]
fn local_style_markers_and_inline_precedence() {
    let styles = marker_styles("1\n<font color='red'>\n</font>\n2\n<b>\n</b>");
    let html = expand_markers("\x601\x60one\x602\x60two", &styles).unwrap();
    assert_eq!(html, "<font color='red'>one</font><b>two</b>");
    let article = article::parse(
        "<style>.v{color:blue}</style><span class='v' style='color: #00ff00'>A &amp; B</span>",
        |_, _| None,
    )
    .unwrap();
    assert!(
        matches!(&article.0[0], Block::Text(text, style, _) if text == "A & B" && style[0].1.color == Some(gpui::rgb(0x00ff00).into()))
    );
}

#[test]
fn standalone_mdx_can_use_a_sibling_stylesheet_without_an_mdd() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("Plain.mdx");
    let mut builder = mdictlib::MdxBuilder::new();
    builder.add_entry("a","<link rel='stylesheet' href='Plain.css'><p class='word'>alpha</p><img src='absent.png' alt='diagram unavailable'>").unwrap();
    builder.add_entry("loop", "@@@LINK=loop").unwrap();
    builder.finish(fs::File::create(&path).unwrap()).unwrap();
    fs::write(path.with_extension("css"), ".word{color:#123456}").unwrap();
    let shelf = temp.path().join("shelf");
    crate::import::install(&path, &shelf).unwrap();
    let installed = shelf.join("Plain.mdx.sqlite");
    let article = read_article(&installed, "a").unwrap();
    assert!(
        matches!(&article.0[0], Block::Text(_, runs, _) if runs[0].1.color == Some(gpui::rgb(0x123456).into()))
    );
    assert!(matches!(&article.0[1], Block::Text(text, _, _) if text == "[diagram unavailable]"));
    assert!(read_article(&installed, "loop").is_err());
    assert!(recording(&installed, "absent.mp3").is_err());
}

#[test]
fn colorful_css_cascade_variables_blocks_and_entry_links() {
    let html = concat!(
        r#"<style>"#,
        r#":root { --accent: #c2410c; --panel: #eff6ff; }"#,
        r#".pos { color: var(--accent); font-weight: bold; }"#,
        r#"span { color: #111111; }"#,
        r#".banner { background: linear-gradient(90deg, #dbeafe, #ede9fe); border-left: 3px solid #2563eb; border-radius: 6px; }"#,
        r#"</style>"#,
        r#"<h2>Overview</h2>"#,
        r#"<p><span class="pos">verb</span> <mark>bright</mark> <u style="text-decoration-color:#e11d48">note</u> See <a href="entry://optical%20prism">optical prism</a>.</p>"#,
        r#"<div class="banner"><p>Example callout</p><p>Second line</p></div>"#,
        r#"<hr>"#,
        r#"<ol><li>First item</li><li>Second item</li></ol>"#,
    );
    let article = article::parse(html, |_, _| None).unwrap();
    assert!(
        matches!(&article.0[0], Block::Text(t, _, b) if t == "Overview" && b.font_size == Some(17.5))
    );
    let Block::Text(line, runs, block) = &article.0[1] else {
        panic!("expected rich inline paragraph");
    };
    assert_eq!(line, "verb bright note See optical prism.");
    // `.pos` has higher specificity than later `span` rule and resolves CSS var(--accent)
    assert_eq!(runs[0].1.color, Some(gpui::rgb(0xc2410c).into()));
    // `<mark>` adds warm highlight background
    assert!(
        runs.iter()
            .any(|(r, s)| &line[r.clone()] == "bright" && s.background_color.is_some())
    );
    // `entry://` creates an inline clickable cross-reference
    assert_eq!(block.links.len(), 1);
    assert_eq!(&line[block.links[0].0.clone()], "optical prism");
    assert_eq!(block.links[0].1, "optical prism");
    // Multi-paragraph block container picks up gradient primary color, left border, and shared box_group
    let Block::Text(t1, _, b1) = &article.0[2] else {
        panic!("expected callout line 1");
    };
    let Block::Text(t2, _, b2) = &article.0[3] else {
        panic!("expected callout line 2");
    };
    assert_eq!(t1, "Example callout");
    assert_eq!(t2, "Second line");
    assert_eq!(b1.background, Some(gpui::rgb(0xdbeafe).into()));
    assert_eq!(b1.border_left, Some((3.0, gpui::rgb(0x2563eb).into())));
    assert_eq!(b1.border_radius, 6.0);
    assert!(b1.box_group.is_some() && b1.box_group == b2.box_group);
    assert!(matches!(&article.0[4], Block::Divider(_)));
    assert!(matches!(
        &article.0[5],
        Block::Text(t, _, b) if t == "First item" && b.list_marker.as_deref() == Some("1.")
    ));
    assert!(matches!(
        &article.0[6],
        Block::Text(t, _, b) if t == "Second item" && b.list_marker.as_deref() == Some("2.")
    ));
}
