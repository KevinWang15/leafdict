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
    assert!(entries.iter().any(|e|e.senses.contains("transparent optical element") && !e.senses.contains("<img")));
    fs::remove_file(path.with_extension("mdd")).unwrap();
    fs::remove_file(path).unwrap();
    let (entries, errors) = crate::import::load(&shelf);
    assert!(errors.is_empty());
    assert_eq!(entries.len(), 2);
    let path = shelf.join(format!("{name}.sqlite"));
    let article = read_article(&path, "optical prism").unwrap();
    let heading = article
        .0
        .iter()
        .find_map(|block| match block {
            Block::Text(text, runs) if text.contains("FIELD GUIDE") => Some(runs),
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
    assert!(matches!(&article.0[0],Block::Text(text,_) if text=="[missing]"));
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
        matches!(&article.0[0],Block::Text(text,style) if text=="A & B" && style[0].1.color==Some(gpui::rgb(0x00ff00).into()))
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
        matches!(&article.0[0],Block::Text(_,runs) if runs[0].1.color==Some(gpui::rgb(0x123456).into()))
    );
    assert!(matches!(&article.0[1],Block::Text(text,_) if text=="[diagram unavailable]"));
    assert!(read_article(&installed, "loop").is_err());
    assert!(recording(&installed, "absent.mp3").is_err());
}
