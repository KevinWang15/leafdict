# Leafdict

A native, offline desktop dictionary for Linux, macOS, and Windows. It opens MDict, StarDict, and TSV dictionaries in any language, and keeps a word book with flashcard review and personal notes. Two dictionaries ship inside the executable, so it works with no API key, account, or first-run download: ECDICT (English headwords with Chinese definitions) and CC-CEDICT (Chinese headwords with English meanings).

![Leafdict: top matches in the sidebar beside the dictionary entry for “read”, with its definitions, word forms and example sentences](docs/window.png)

| | |
|---|---|
| **Search as you type**: English, pinyin without tones, or pasted characters in either script<br>![Search as you type](docs/demo/lookup.gif) | **Your own dictionaries**: link an MDict, StarDict or TSV book in any language; MDict articles keep their pictures and sound<br>![Opening an MDict dictionary](docs/demo/own-dictionaries.gif) |
| **Offline spelling help**: a likely typo previews the word you meant; other misses offer spellings to pick from<br>![Spelling suggestions](docs/demo/spelling.gif) | **Word book and flashcards**: save words, reveal them, and grade them Again (ten minutes) or Remembered (a day)<br>![Word book and flashcards](docs/demo/word-book-flashcards.gif) |
| **Familiarity and notes**: rate each entry from New to Mastered and keep a private note on it<br>![Familiarity stars and notes](docs/demo/notes-familiarity.gif) | **Navigation and quick lookup**: follow classifiers, step back and forward, and send words from other apps with `leafdict --lookup`<br>![Navigation and quick lookup](docs/demo/navigation.gif) |

These are recorded from the real app by `demo/record.sh` (see [Demo recordings](#demo-recordings)).

## Run

Download a build from [GitHub Releases](https://github.com/KevinWang15/leafdict/releases). On macOS open the DMG and drag **Leafdict.app** to **Applications**; it is a universal app (Apple Silicon and Intel), signed with a Developer ID and notarized by Apple. On Windows or Linux unpack the ZIP and run **leafdict.exe** or **leafdict**. The Windows and Linux builds are unsigned and may require OS approval. The bundled dictionaries are embedded in the executable.

Search lives in the window title bar. Drag the Leafdict name or the empty space beside the search box to move the window.

**Launch at login** is off by default. Enable it in **Settings** (⌘, on macOS; Ctrl+, elsewhere) or in the Leafdict tray menu. It starts Leafdict for your account when you sign in, not before login. Leafdict uses a LaunchAgent on macOS, a per-user Run entry on Windows, or XDG desktop autostart on Linux. Install the app in its permanent location before enabling it; if you move it, turn the setting off and back on.

With a system tray (menu bar on macOS), login starts quietly: choose **Open Leafdict** to look up a word. Closing the window keeps the tray icon; **Quit Leafdict** exits completely. On Linux desktops without a StatusNotifier host, login opens the window and closing it exits. Launching Leafdict normally always opens the dictionary, even when it is already running in the tray.

Leafdict uses crisp solid surfaces on all platforms — warm parchment and ivory paper in **Light** mode, and **Night Botanical** obsidian charcoal in **Dark** mode — so dark windows or wallpapers behind the app never bleed through. By default it follows your OS appearance (**System**); switch between **System**, **Light**, and **Dark** anytime in **Settings**.

For Linux desktop-menu integration, place `leafdict` on your desktop session’s `PATH` and copy the contents of the package’s `share/` directory into `~/.local/share/`. The launcher and scalable icon use the same application ID as the native window.

GitHub Actions builds on native macOS, Windows and Linux runners on each push or pull request. Open **Actions → Native builds**, select the run for your commit, and download **Leafdict-macOS** or **Leafdict-Windows** under **Artifacts** after the corresponding job succeeds. Unpack the artifact and then its platform ZIP. Use **Run workflow** on the default branch to build again without a new commit; tick **notarize_macos** to also sign and notarize the Mac app, or **publish_release** to publish a GitHub Release for the version in `Cargo.toml`.

Pushing a `v*` tag that matches the version in `Cargo.toml` (for example `v0.3.16`) builds all three platforms, signs and notarizes the macOS app and DMG, and publishes the GitHub Release. Signing uses the `macos-signing` environment's secrets, which only `main` and `v*` tags can use.

Install Rust 1.97 or newer, CMake, and the native C/C++ build tools for your system. From this directory run `cargo run --release --locked`. Use `cargo test --locked` for the test suite. The initial build downloads GPUI and its dependencies.

- **Linux:** X11 or Wayland, a Vulkan-capable graphics driver, a standard UI font and a CJK font. On Ubuntu install `build-essential pkg-config cmake libxkbcommon-x11-dev libwayland-dev libvulkan-dev libfontconfig-dev libfreetype-dev libxcb1-dev libx11-xcb-dev libssl-dev fonts-dejavu-core fonts-noto-cjk`.
- **macOS:** install Xcode and its Metal toolchain (`xcrun -sdk macosx metal --version` should succeed).
- **Windows:** use the MSVC Rust toolchain with Visual Studio C++ Build Tools and a Windows SDK.

### Demo recordings

`./demo/record.sh [scene ...]` builds the release binary and re-records the GIFs in `docs/demo/` (all six scenes by default, about a minute), along with `docs/window.png` and `docs/mdict.png`. It runs the real app on a private `Xvfb` display with its own D-Bus session, `xfwm4` window manager and GTK file-chooser portal. Each scene starts from a fresh data folder under `demo/out/`, so recording never touches your dictionaries, settings or files. It needs Linux with `Xvfb`, `xfwm4`, `xdotool`, `xclip`, `xprop`, `xsetroot`, `dbus-daemon`, `xdg-desktop-portal-gtk`, `ffmpeg`, a CJK font, and Python 3 with Pillow.

## Try it

1. Search **tea**, **茶**, or **cha2**. English headwords return English-to-Chinese definitions from ECDICT; CC-CEDICT also finds Chinese entries by their English meanings. Chinese lookup accepts either script. Pinyin accepts unnumbered syllables without spaces, e.g. **lvcha**.
2. Click a result or press **Enter** to add it to History. **↑ / ↓** select adjacent results; **Ctrl+K** (**⌘K** on macOS) selects the current query so you can type a replacement. **×** clears it. Use the title-bar **← / →** buttons (**Ctrl+[ / ]** or **⌘[ / ]**) to step backward and forward through looked-up words. Search returns up to 64 ranked matches. Drag the sidebar divider to resize the index, or double-click to reset it. **Ctrl+1–5** (**⌘1–5** on macOS) switches between the five sidebar views.
   When several entries match, each result shows a short definition. Switching to Word book or History and back keeps the selected dictionary result. English lookup recognizes common inflections (for example **wrote** → **write**). Built-in entries color-code parts of speech, domain tags, register labels, tone-marked pinyin, and clickable cross-references and classifiers; toggle **Colorful dictionary content**, **Tone-colored pinyin**, or **Article text size** in **Settings**.
   Try **dictionray**: if there's no literal result and Spellbook and the installed-word ranker agree on a strong candidate, Leafdict previews it without changing what you typed. **Search as typed** restores the original lookup. Other misses, such as **acomodation**, offer clickable spellings rather than a redirect. Correction works offline for single words in the English alphabet; it doesn't rewrite pinyin, phrases, or valid headwords.
3. Read a single-section entry directly, with its source credited at the end. Entries with separate word forms or example sentences also have sidebar shortcuts and collapsible section headings.
4. Choose **Save word**, then **Flashcards**. Recall the meaning, reveal it, and advance through the saved words. **Unsave word** removes it from the word book and flashcards.
5. Click a **Familiarity** star to rate the entry from New to Mastered. Click the same star again to clear it. New flashcard sessions start with unrated words, then the least familiar; changing a rating during review won’t shuffle the current session.
6. Use **Add note** for a personal reminder. **Enter** saves; **Esc** cancels. Leaving the entry or closing the window saves the edit. Save a blank note to remove it. Notes and stars are local to the dictionary entry, independent of whether you bookmark it, and stay hidden until you reveal a flashcard.

[See an entry with a personal note and familiarity rating](docs/study-notes.png).

History (last 100 distinct lookups), the word book, notes, and familiarity ratings are saved locally in `Leafdict/library.json` under the platform’s local data directory. Existing libraries load without conversion. If that file cannot be read, the app leaves it untouched and shows a session-only notice.

[See a revealed flashcard](docs/review.png). **Flashcards** opens the due queue. **Enter** reveals an answer; **1** chooses **Again** (ten minutes) and **2** chooses **Remembered**. The grading buttons stay below the article and show the next interval before you choose. Leave the review open and the next due card appears automatically. **Practice all** includes every saved word without changing due dates; **Enter** reveals and advances.

## Import, export, and shortcuts

**Backups:** Quit Leafdict and back up its local `Leafdict` data folder plus the original files of any linked MDX books. On Linux the data folder is normally `~/.local/share/Leafdict`; on macOS `~/Library/Application Support/Leafdict`; on Windows `%LOCALAPPDATA%\Leafdict`. If the original files have moved after a restore, choose the MDX again. No cloud account is involved.

To share just vocabulary, choose **Word book → Copy word book as TSV**. Paste into a UTF-8 `.tsv` file or a spreadsheet. This exports the available entries and definitions, without private notes or review history.

**Hover-to-lookup (mouse-over dictionary):** Point at an English or Chinese word in another app to open a floating, non-activating definition card with pronunciation, one-click Word book saving, multi-dictionary switching, and **Open in Leafdict**. Configure it in **Settings** (`Auto dwell`, `Hold Ctrl`, `Hold Alt` / `Option`, or `Hold Shift`), toggle it from the system tray / menu bar, or press **Ctrl+Shift+H** (**⌘⇧H** on macOS). Works even when the main window is closed in the tray.
- **macOS:** uses the Accessibility API (`AXUIElement`, `AXRangeForPosition`, and `AXTextMarkerForPosition` for browsers/Electron); grant Accessibility permission from **Settings → Grant access…**.
- **Windows:** uses Microsoft UI Automation (`IUIAutomation::ElementFromPoint` and `TextPattern::RangeFromPoint`).
- **Linux:** uses X11 + AT-SPI2 (`org.a11y.Bus` `Text::GetOffsetAtPoint` / `GetText`) on X11 sessions. Wayland isolates global pointer inspection for security; use `leafdict --clipboard` or a desktop shortcut there.

**Quick lookup from another app:** Copy a word and run `leafdict --clipboard`, or pass selected text directly as `leafdict --lookup "by the way"`. A second launch forwards the request to the existing native window. Bind the clipboard command (with an absolute executable path) to a desktop shortcut, or pass selection text from a macOS Quick Action. Inside Leafdict use **Ctrl+Shift+L** (**⌘⇧L** on macOS). The clipboard is read only on request; Leafdict never watches it or records clipboard history.

Type or paste into the search field; results update immediately. **Copy entry**, beside the headword, copies its text for use in another app. The up/down buttons next to the results count step through that list, not your lookup history.

**Bring your own dictionary:** Open **Dictionaries → Browse…** and choose the dictionary file. Selecting the same filename updates its location and index without changing saved entry keys. Removing a book deletes neither the source files nor your notes.

- **MDict:** Select the `.mdx` with its matching `.mdd` and numbered companions (e.g. `.1.mdd`) beside it. Leafdict remembers their locations and indexes names once; articles, pictures and recordings stay in the original files. Keep those files available. Choose the MDX again if you move or update them. To try it, open `docs/Field Guide.mdx` and search **optical prism**. [View the resulting native article](docs/mdict.png).
- **TSV:** Try `docs/Travel.tsv`. Each UTF-8 line is a headword, a tab, and a definition. Repeated headwords add senses; literal `\n` starts a new line.
- **StarDict:** Select the `.ifo` with `sametypesequence=m`, a 32-bit `.idx` (or `.idx.gz`), and `.dict` (or `.dict.dz`) beside it. Only indexed plain text is imported. TSV and StarDict books are limited to 64 MiB of expanded data and 300,000 headwords.

**Pronunciation:** **Play recording** uses the first linked dictionary recording; individual sound links select other clips. Playback starts as soon as the device opens. It stays open for eight seconds after playback for quick replays. Local English or Mandarin synthesis is used when no recording is referenced. Install `espeak-ng` on Linux for synthesis, or a matching system voice on macOS/Windows. Recorded audio needs neither a synthesizer nor an external player.

## MDict compatibility

Leafdict uses [mdictlib](https://github.com/lonelam/mdictlib) for MDict v1/v2 files with uncompressed, zlib or LZO blocks as supported by that reader. A small SQLite index maps headwords and resource names to record numbers; it replaces the old index only after successful creation. Self-contained copies made by earlier releases still work without their originals. Passcode-protected dictionaries and MDict v3 are not supported.

The article is a native GPUI layout, not a browser. It supports paragraphs, headings, lists, horizontal dividers, line breaks, bold, italic, underline, strikethrough, `<mark>` highlights, foreground/background colors (including `background` shorthands, CSS custom properties, and specificity/`!important` cascade), colored callout boxes and left accent borders, legacy font/`bgcolor` attributes, numbered MDict styles, clickable `entry://` cross-references, and headword redirects. Rules can come from inline styles, style tags, or a linked CSS file inside the MDD (a same-stem sibling CSS file can also be imported). PNG, JPEG, WebP, GIF and BMP images display in place as stills. Sound links and HTML audio sources play WAV, MP3, Ogg Vorbis and FLAC recordings through [SoLoud](https://github.com/MoAlyousef/soloud-rs).

The native reader puts block elements on separate lines, skips HTML-hidden and CSS `display: none` content, and approximates horizontal margins and padding with a word space. It keeps ordinary inline emphasis inside words. Flex and grid containers are treated as blocks rather than browser layouts.

JavaScript, remote URLs, arbitrary filesystem resources, embedded fonts, full CSS page layout, and video are not supported. Missing images show alternative text; missing recordings report an error. Newly linked MDX dictionaries are searched by headword, not by full definition. Word-book TSV export resolves their definition previews on demand. Linking supports up to one million MDX key rows, without the previous whole-book text, preview, or media-byte limits. Individual lookups remain bounded (16 MiB of decoded article markup; up to 32 MiB per recording). An oversized article does not prevent other headwords from opening.

## Research and scope

[Eudic’s lookup guide](https://docs.eudic.net/1/shi-yong-zhi-yin/dan-ci-cha-xun) and [desktop listing](https://apps.apple.com/cn/app/id402380914?mt=12) describe searchable dictionaries, vocabulary books, history, and flashcard review. Leafdict implements that lookup → save → recall workflow. It is independent of Eudic and does not include its dictionaries, cloud sync, or screen OCR.

## Credits

- Field Guide sample: original text and prism diagram, released under CC0. The unmodified US pronunciation is [Dvortygirl’s public-domain recording of “prism”](https://commons.wikimedia.org/wiki/File:En-us-prism.ogg), recorded August 21, 2005. Both sample files may be redistributed together.

- English headwords: 29,154 entries selected from [ECDICT](https://github.com/skywind3000/ECDICT/tree/39cfb9672c0906b63569e0453c2e6abfb9ab182a), under the [MIT license](data/ECDICT-LICENSE). To regenerate the subset, run `python3 tools/prepare_ecdict.py ecdict.csv > data/ecdict.tsv` using that revision.
- Spelling: regenerate the matching frequency table with `python3 tools/prepare_ecdict.py ecdict.csv --ranks > data/ecdict-ranks.bin` from the same revision. It stores one little-endian 16-bit rank per row (contemporary frequency, then BNC, then unknown). A prefix-pruned search of installed headwords counts inserts, deletes, substitutions and adjacent swaps. Equal edit distances are ranked by frequency. Imported words with unknown frequency can be suggested but do not trigger automatic previews. No model download or inference service is required.
- [Spellbook 0.4.2 source](https://crates.io/crates/spellbook/0.4.2) is used unmodified under the [MPL-2.0 license](data/spelling/SPELLBOOK-LICENSE). The US English affix rules and word list are embedded unchanged from Ubuntu's `hunspell-en-us` package (`1:2020.12.07-4build1`); [word-list notices](data/spelling/SCOWL-NOTICES) accompany the app. No system Hunspell installation is needed. See the [spelling comparison](docs/spelling.md).

- Toolbar and navigation glyphs: Lucide, bundled from the GPUI fork. See `assets/icons/LICENSE`. Bilingual example sentences are original to Leafdict and currently cover a small selection of entries.

- Native rendering and desktop backends: [KevinWang15/gpui](https://github.com/KevinWang15/gpui), pinned to RedSnap’s tested revision. The IME-aware search control in `src/query_field.rs` is adapted from [RedSnap](https://github.com/KevinWang15/redsnap/blob/51a7e7ffef882d9ee97540b503dc38d6a65bb00a/crates/app/src/launcher/query_field.rs), which adapts GPUI’s input example.
- Dictionary: unmodified [CC-CEDICT](https://www.mdbg.net/chinese/dictionary?page=cc-cedict), maintained by CC-CEDICT contributors and published by MDBG, licensed under [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/). Original credits, license, snapshot date, and entry count are in the header of `data/cedict.txt`. The English meanings and pinyin displayed in Leafdict come from that dataset.
