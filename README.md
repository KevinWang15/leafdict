# Leafdict

A native, offline Mandarin Chinese–English dictionary for Linux, macOS, and Windows. The dictionary ships inside the executable: no API key, account, or first-run download.

![Leafdict on Wayland: a translucent title bar and sidebar beside the opaque dictionary entry for “read”](docs/window.png)

## Run

For a built release, unpack the ZIP and open **Leafdict.app** on macOS, **leafdict.exe** on Windows or **leafdict** on Linux. Unsigned builds may require OS approval. The bundled dictionaries are embedded in the executable.

Search lives in the window title bar. Drag the Leafdict name or the empty space beside the search box to move the window.

The silver title bar and graphite sidebar have no color tint of their own. They use GPUI’s native blurred backdrop (an AppKit visual-effect view on macOS and a Windows compositor backdrop on Windows), with translucent fills even when the window loses focus. On a supported desktop, a window behind Leafdict should show through these two regions as soft shapes, not legible text. The article and search field stay opaque; imported dictionaries keep their original colors. System transparency settings and compositor support affect the result. Wayland without blur still shows translucency; [X11 uses a solid matte finish](docs/lookup.png). Set `LEAFDICT_OPAQUE=1` before launch to force solid surfaces.

To check the effect on macOS or Windows, open the [backdrop test card](docs/backdrop-check.svg) in a browser at 100% zoom behind Leafdict. Move the sidebar from the dark half to the light half: its brightness should change, but the fine stripes should blend together. If the stripes remain sharp, transparency is working without blur. The article should not change at all. Repeat with the browser focused to check the inactive window.

For Linux desktop-menu integration, place `leafdict` on your desktop session’s `PATH` and copy the contents of the package’s `share/` directory into `~/.local/share/`. The launcher and scalable icon use the same application ID as the native window.

GitHub Actions builds on native macOS, Windows and Linux runners on each push or pull request. Open **Actions → Native builds**, select the run for your commit, and download **Leafdict-macOS** or **Leafdict-Windows** under **Artifacts** after the corresponding job succeeds. Unpack the artifact and then its platform ZIP. Use **Run workflow** on the default branch to build again without a new commit.

Install Rust 1.97 or newer, CMake, and the native C/C++ build tools for your system. From this directory run `cargo run --release --locked`. Use `cargo test --locked` for the test suite. The initial build downloads GPUI and its dependencies.

- **Linux:** X11 or Wayland, a Vulkan-capable graphics driver, a standard UI font and a CJK font. On Ubuntu install `build-essential pkg-config cmake libxkbcommon-x11-dev libwayland-dev libvulkan-dev libfontconfig-dev libfreetype-dev libxcb1-dev libx11-xcb-dev libssl-dev fonts-dejavu-core fonts-noto-cjk`.
- **macOS:** install Xcode and its Metal toolchain (`xcrun -sdk macosx metal --version` should succeed).
- **Windows:** use the MSVC Rust toolchain with Visual Studio C++ Build Tools and a Windows SDK.

## Try it

1. Search **tea**, **茶**, or **cha2**. English headwords return English-to-Chinese definitions from ECDICT; CC-CEDICT also finds Chinese entries by their English meanings. Chinese lookup accepts either script. Pinyin accepts unnumbered syllables without spaces, e.g. **lvcha**.
2. Click a result or press **Enter** to add it to History. **↑ / ↓** select adjacent results; **Ctrl+K** (**⌘K** on macOS) selects the current query so you can type a replacement. **×** clears it. Search returns up to 64 ranked matches. Drag the sidebar divider to resize the index, or double-click to reset it. **Ctrl+1–5** (**⌘1–5** on macOS) switches between the five sidebar views.
   English lookup recognizes common inflections (for example **wrote** → **write**) and shows clickable spelling suggestions for near misses with no matches.
3. Use the indented links in the word index to jump to definitions, word forms, or bilingual examples where available. Click a section heading to collapse it.
4. Choose **Save word**, then **Flashcards**. Recall the meaning, reveal it, and advance through the saved words. Remove a word with **Saved · remove**.
5. Click a **Familiarity** star to rate the entry from New to Mastered. Click the same star again to clear it. New flashcard sessions start with unrated words, then the least familiar; changing a rating during review won’t shuffle the current session.
6. Use **Add note** for a personal reminder. **Enter** saves; **Esc** cancels. Leaving the entry or closing the window saves the edit. Save a blank note to remove it. Notes and stars are local to the dictionary entry, independent of whether you bookmark it, and stay hidden until you reveal a flashcard.

[See an entry with a personal note and familiarity rating](docs/study-notes.png).

History (last 100 distinct lookups), the word book, notes, and familiarity ratings are saved locally in `Leafdict/library.json` under the platform’s local data directory. Existing libraries load without conversion. If that file cannot be read, the app leaves it untouched and shows a session-only notice.

[See a revealed flashcard](docs/review.png). **Flashcards** opens the due queue. Enter reveals an answer. Choose **Again** to revisit it in ten minutes, or **Remembered** for intervals of 1, 3, 7, 14, 30, 60 and 120 days. **Practice all** includes every saved word and does not change due dates. In free practice, Enter reveals and advances.

## Import, export, and shortcuts

**Backups:** Close Leafdict before copying its local `Leafdict` data folder. Restore the whole folder to migrate both your study records and installed books. On Linux it is normally `~/.local/share/Leafdict`; on macOS `~/Library/Application Support/Leafdict`; on Windows `%LOCALAPPDATA%\Leafdict`. No cloud account is involved.

To share just vocabulary, choose **Word book → Copy word book as TSV**. Paste into a UTF-8 `.tsv` file or a spreadsheet. This exports the available entries and definitions, without private notes or review history.

**Quick lookup from another app:** Copy a word and run `leafdict --clipboard`, or pass selected text directly as `leafdict --lookup "by the way"`. A second launch forwards the request to the existing native window. Bind the clipboard command (with an absolute executable path) to a desktop shortcut, or pass selection text from a macOS Quick Action. Inside Leafdict use **Ctrl+Shift+L** (**⌘⇧L** on macOS). The clipboard is read only on request; Leafdict never watches it or records clipboard history.

**Bring your own dictionary:** Open **Dictionaries**, use **Browse…** or paste a file path and press Enter. Reimporting the same filename replaces the installed copy without changing saved entry keys. Removing a book deletes neither the source files nor your notes.

- **MDict:** Select the `.mdx`, with its matching `.mdd` and numbered companions (e.g. `.1.mdd`) beside it. They are imported together and the originals are no longer needed. To try it, import `docs/Field Guide.mdx` and search **optical prism**. [View the resulting native article](docs/mdict.png).
- **TSV:** Try `docs/Travel.tsv`. Each UTF-8 line is a headword, a tab, and a definition. Repeated headwords add senses; literal `\n` starts a new line.
- **StarDict:** Select the `.ifo` with `sametypesequence=m`, a 32-bit `.idx` (or `.idx.gz`), and `.dict` (or `.dict.dz`) beside it. Only indexed plain text is imported. TSV and StarDict books are limited to 64 MiB of expanded data and 300,000 headwords.

**Pronunciation:** **Play recording** uses the first linked dictionary recording; individual sound links select other clips. **Listen** uses local English or Mandarin synthesis when no recording is referenced. Install `espeak-ng` on Linux for synthesis, or a matching system voice on macOS/Windows. Recorded audio needs neither a synthesizer nor an external player.

## MDict compatibility

Leafdict uses [mdictlib](https://github.com/lonelam/mdictlib) for MDict v1/v2 files with uncompressed, zlib or LZO blocks as supported by that reader. A temporary SQLite database is swapped in only after import succeeds. Passcode-protected dictionaries and MDict v3 are not supported.

The article is a native GPUI layout, not a browser. It supports paragraphs, line breaks, bold and italic runs, foreground/background colors, legacy font colors, numbered MDict styles and headword redirects. Rules can come from inline styles, style tags, or a linked CSS file inside the MDD (a same-stem sibling CSS file can also be imported). PNG, JPEG, WebP, GIF and BMP images display in place as stills. Sound links and HTML audio sources play WAV, MP3, Ogg Vorbis and FLAC recordings through [SoLoud](https://github.com/MoAlyousef/soloud-rs).

JavaScript, remote URLs, arbitrary filesystem resources, embedded fonts, full CSS page layout, and video are not supported. Missing images show alternative text; missing recordings report an error rather than silently switching to synthesis. Import limits: 300,000 MDX rows, 1 MiB per article, 1 GiB total article text, 96 MiB of search previews, 32 MiB per MDD resource and 4 GiB total media. Reverse search and TSV export use a short plain-text preview; the article view reads the full entry.

## Research and scope

[Eudic’s lookup guide](https://docs.eudic.net/1/shi-yong-zhi-yin/dan-ci-cha-xun) and [desktop listing](https://apps.apple.com/cn/app/id402380914?mt=12) describe searchable dictionaries, vocabulary books, history, and flashcard review. Leafdict implements that lookup → save → recall workflow. It is independent of Eudic and does not include its dictionaries, cloud sync, or screen OCR.

## Credits

- Field Guide sample: original text and prism diagram, released under CC0. The unmodified US pronunciation is [Dvortygirl’s public-domain recording of “prism”](https://commons.wikimedia.org/wiki/File:En-us-prism.ogg), recorded August 21, 2005. Both sample files may be redistributed together.

- English headwords: 29,154 entries selected from [ECDICT](https://github.com/skywind3000/ECDICT/tree/39cfb9672c0906b63569e0453c2e6abfb9ab182a), under the [MIT license](data/ECDICT-LICENSE). To regenerate the subset, run `python3 tools/prepare_ecdict.py ecdict.csv > data/ecdict.tsv` using that revision.

- Toolbar and navigation glyphs: Lucide, bundled from the GPUI fork. See `assets/icons/LICENSE`. Bilingual example sentences are original to Leafdict and currently cover a small selection of entries.

- Native rendering and desktop backends: [KevinWang15/gpui](https://github.com/KevinWang15/gpui), pinned to RedSnap’s tested revision. The IME-aware search control in `src/query_field.rs` is adapted from [RedSnap](https://github.com/KevinWang15/redsnap/blob/51a7e7ffef882d9ee97540b503dc38d6a65bb00a/crates/app/src/launcher/query_field.rs), which adapts GPUI’s input example.
- Dictionary: unmodified [CC-CEDICT](https://www.mdbg.net/chinese/dictionary?page=cc-cedict), maintained by CC-CEDICT contributors and published by MDBG, licensed under [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/). Original credits, license, snapshot date, and entry count are in the header of `data/cedict.txt`. The English meanings and pinyin displayed in Leafdict come from that dataset.
