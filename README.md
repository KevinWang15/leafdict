# Leafdict

A native, offline Mandarin Chinese–English dictionary for Linux, macOS, and Windows. The dictionary ships inside the executable: no API key, account, or first-run download.

![Leafdict showing “write” and its word forms in the native Linux window](docs/lookup.png)

## Run

For a built release, unpack the ZIP and open **Leafdict.app** on macOS, **leafdict.exe** on Windows or **leafdict** on Linux. Unsigned builds may require OS approval. The bundled dictionaries are embedded in the executable.

Install current stable Rust and the native build tools for your system. From this directory run `cargo run --release`. Use `cargo test` for the test suite. The initial build downloads GPUI and its dependencies.

- **Linux:** X11 or Wayland, a Vulkan-capable graphics driver, a standard UI font and a CJK font. On Ubuntu install `build-essential pkg-config cmake libxkbcommon-x11-dev libwayland-dev libvulkan-dev libfontconfig-dev libfreetype-dev libxcb1-dev libx11-xcb-dev libssl-dev fonts-dejavu-core fonts-noto-cjk`.
- **macOS:** install Xcode and its Metal toolchain (`xcrun -sdk macosx metal --version` should succeed).
- **Windows:** use the MSVC Rust toolchain with Visual Studio C++ Build Tools and a Windows SDK.

## Try it

1. Search **tea**, **茶**, or **cha2**. English headwords return English-to-Chinese definitions from ECDICT; CC-CEDICT also finds Chinese entries by their English meanings. Chinese lookup accepts either script. Pinyin accepts unnumbered syllables without spaces, e.g. **lvcha**.
2. Click a result or press **Enter** to add it to History. **↑ / ↓** select adjacent results; **Ctrl+K** (**⌘K** on macOS) focuses lookup. Search returns up to 64 ranked matches.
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

To share just vocabulary, use **Word book → Copy TSV**. Paste into a UTF-8 `.tsv` file or a spreadsheet. This exports the available entries and definitions, without private notes or review history.

**Quick lookup from another app:** Copy a word and run `leafdict --clipboard`, or pass selected text directly as `leafdict --lookup "by the way"`. A second launch forwards the request to the existing native window. Bind the clipboard command (with an absolute executable path) to a desktop shortcut, or pass selection text from a macOS Quick Action. Inside Leafdict use **Ctrl+Shift+L** (**⌘⇧L** on macOS). The clipboard is read only on request; Leafdict never watches it or records clipboard history.

**Bring your own dictionary:** Open **Books**, use **Browse…** or paste a file path and press Enter. Try the included `docs/Travel.tsv`. A UTF-8 TSV has one headword, a tab, and a definition per line; repeated headwords add senses, and literal `\n` starts a new line. StarDict imports use a `.ifo` with `sametypesequence=m`, a 32-bit `.idx` (or `.idx.gz`), and `.dict` (or `.dict.dz`) beside it. Only indexed plain-text entries are imported, not synonyms or media. Each book is limited to 64 MiB of expanded data and 300,000 headwords. Reimporting the same filename updates that book without changing saved entry keys. Removing it deletes only the installed copy, not the original or your notes.

**Pronunciation:** Click **Listen** beside the reading. Leafdict synthesizes the headword locally in English or Mandarin. Install `espeak-ng` on Linux; on macOS and Windows, install a matching system voice. This is synthesized speech, not a recording.

## Research and scope

[Eudic’s lookup guide](https://docs.eudic.net/1/shi-yong-zhi-yin/dan-ci-cha-xun) and [desktop listing](https://apps.apple.com/cn/app/id402380914?mt=12) describe searchable dictionaries, vocabulary books, history, and flashcard review. Leafdict implements that lookup → save → recall workflow. It is independent of Eudic and does not include its dictionaries, cloud sync, screen OCR, or MDX import.

## Credits

- English headwords: 29,154 entries selected from [ECDICT](https://github.com/skywind3000/ECDICT/tree/39cfb9672c0906b63569e0453c2e6abfb9ab182a), under the [MIT license](data/ECDICT-LICENSE). To regenerate the subset, run `python3 tools/prepare_ecdict.py ecdict.csv > data/ecdict.tsv` using that revision.

- Toolbar and navigation glyphs: Lucide, bundled from the GPUI fork. See `assets/icons/LICENSE`. Bilingual example sentences are original to Leafdict and currently cover a small selection of entries.

- Native rendering and desktop backends: [KevinWang15/gpui](https://github.com/KevinWang15/gpui), pinned to RedSnap’s tested revision. The IME-aware search control in `src/query_field.rs` is adapted from [RedSnap](https://github.com/KevinWang15/redsnap/blob/51a7e7ffef882d9ee97540b503dc38d6a65bb00a/crates/app/src/launcher/query_field.rs), which adapts GPUI’s input example.
- Dictionary: unmodified [CC-CEDICT](https://www.mdbg.net/chinese/dictionary?page=cc-cedict), maintained by CC-CEDICT contributors and published by MDBG, licensed under [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/). Original credits, license, snapshot date, and entry count are in the header of `data/cedict.txt`. The English meanings and pinyin displayed in Leafdict come from that dataset.
