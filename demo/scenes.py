"""Leafdict's README demo scenes. Each one launches the real app with its own
data folder and records one GIF; a few also refresh a README screenshot.

Coordinates are window-relative and match the default 960×670 window.
"""

import time


# Window-relative points on the default layout.
SEARCH = (495, 22)
BACK = (253, 22)
FORWARD = (281, 22)
NAV = {
    "Dictionary": (70, 69),
    "Word book": (76, 103),
    "Flashcards": (76, 137),
    "History": (65, 171),
    "Dictionaries": (80, 205),
}


def ecdict(word):
    return f"en\tECDICT\t{word}"


def wait_for_window(session, name, timeout=15):
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        found = session.windows(f"^{name}$")
        if found:
            return found[0]
        time.sleep(0.1)
    raise TimeoutError(f"No window named {name}")


def center_over(session, window, app, width, height):
    """Size a dialog to fit inside the recorded window and center it there."""
    x, y = app.origin
    session.xdo("windowsize", window, width, height)
    session.xdo("windowmove", window, x + (960 - width) // 2, y + (670 - height) // 2 + 12)
    session.xdo("windowactivate", "--sync", window)


def lookup(session, App, Recorder, root):
    """Search every dictionary as you type: English, pinyin, or characters."""
    app = App(session, "lookup")
    app.launch()
    try:
        r = Recorder(app, "lookup")
        r.caption("Search every dictionary as you type")
        r.pause(900)
        r.click(SEARCH, move_ms=420, after_ms=200)
        r.type_text("read", per_char_ms=110)
        r.wait(0.3)
        r.pause(1300)
        r.still(root / "docs" / "window.png")

        r.caption("Step through ranked matches with ↑ / ↓")
        r.hide_cursor()
        r.key("Down", after_ms=700)
        r.key("Down", after_ms=900)

        r.caption("Pinyin works without tones or spaces")
        r.key("ctrl+k", after_ms=200)
        r.type_text("lvxing", per_char_ms=110)
        r.wait(0.3)
        r.pause(1400)

        r.caption("Paste characters, simplified or traditional")
        r.key("ctrl+k", after_ms=200)
        r.paste("詞典", after_ms=200)
        r.wait(0.3)
        r.pause(1600)
        r.save()
    finally:
        app.close()


def own_dictionaries(session, App, Recorder, root):
    """Link an MDict book through the native file picker, then read it."""
    app = App(session, "own-dictionaries")
    app.launch()
    try:
        r = Recorder(app, "own-dictionaries")
        r.caption("Open your own MDict, StarDict or TSV dictionaries")
        r.click(NAV["Dictionaries"], move_ms=480, after_ms=500)
        r.pause(600)
        r.click((316, 407), move_ms=420, after_ms=120)
        picker = wait_for_window(session, "Open File")
        center_over(session, picker, app, 760, 480)
        r.wait(0.8)
        r.pause(500)
        r.hide_cursor()
        r.caption("Pick the .mdx; its .mdd images and recordings stay linked in place")
        r.type_text("~/Dictionaries/Field Guide.mdx", per_char_ms=45)
        r.pause(500)
        r.key("Return", after_ms=200)
        r.wait(1.5)
        r.pause(1300)

        r.caption("Its articles render natively, with pictures and sound")
        session.xdo("windowactivate", "--sync", app.window)
        r.key("ctrl+k", after_ms=200)
        r.type_text("optical prism", per_char_ms=70)
        r.wait(0.6)
        r.pause(1800)
        app.capture().save(root / "docs" / "mdict.png")
        r.save()
    finally:
        app.close()


def spelling(session, App, Recorder, root):
    """Offline spelling help for English misses."""
    app = App(session, "spelling")
    app.launch()
    try:
        r = Recorder(app, "spelling")
        r.caption("A likely typo previews the word you meant")
        r.click(SEARCH, move_ms=420, after_ms=200)
        r.type_text("dictionray")
        r.wait(0.3)
        r.pause(1400)
        r.caption("Search as typed keeps your spelling")
        r.click((520, 67), move_ms=460, after_ms=600)
        r.pause(900)
        r.caption("Other misses offer spellings to pick from")
        r.key("ctrl+k", after_ms=200)
        r.type_text("acomodation")
        r.wait(0.3)
        r.pause(1100)
        r.click((417, 67), move_ms=520, after_ms=700)
        r.pause(1100)
        r.save()
    finally:
        app.close()


def word_book_flashcards(session, App, Recorder, root):
    """Save words, then review them as spaced flashcards."""
    library = {"saved": [ecdict("harbor"), ecdict("journey"), "學習 学习 [xue2 xi2"], "recent": []}
    app = App(session, "word-book-flashcards", library)
    app.launch("--lookup", "leaf")
    try:
        r = Recorder(app, "word-book-flashcards")
        r.caption("Save a word to your word book")
        r.pause(800)
        r.click((747, 135), move_ms=520, after_ms=500)
        r.pause(500)
        r.click(NAV["Word book"], move_ms=520, after_ms=600)
        r.pause(1000)
        r.caption("Flashcards: recall the meaning, then reveal it")
        r.click(NAV["Flashcards"], move_ms=360, after_ms=700)
        r.pause(900)
        r.hide_cursor()
        r.key("Return", after_ms=700)
        r.caption("Grade it: Again in ten minutes, or Remembered for a day")
        r.pause(1000)
        r.key("2", after_ms=900)
        r.key("Return", after_ms=1200)
        r.key("1", after_ms=1200)
        r.save()
    finally:
        app.close()


def notes_familiarity(session, App, Recorder, root):
    """Rate familiarity and keep a private note on any entry."""
    app = App(session, "notes-familiarity", {"saved": [], "recent": []})
    app.launch("--lookup", "write")
    try:
        r = Recorder(app, "notes-familiarity")
        r.caption("Rate how well you know each word")
        r.pause(800)
        r.click((488, 135), move_ms=560, after_ms=700)
        r.pause(500)
        r.caption("Keep a private note; Enter saves it")
        r.click((642, 135), move_ms=480, after_ms=400)
        r.hide_cursor()
        r.type_text("wrote, written: irregular", per_char_ms=60)
        r.pause(500)
        r.key("Return", after_ms=1500)
        r.save()
    finally:
        app.close()


def navigation(session, App, Recorder, root):
    """Follow classifiers, step back and forward, and look up from other apps."""
    app = App(session, "navigation", {"saved": [], "recent": []})
    app.launch("--lookup", "茶")
    try:
        r = Recorder(app, "navigation")
        r.caption("Follow cross-references and classifiers")
        r.pause(800)
        r.click((420, 301), move_ms=560, after_ms=900)
        r.pause(600)
        r.caption("Step back and forward through looked-up words")
        r.click(BACK, move_ms=560, after_ms=800)
        r.click(FORWARD, move_ms=300, after_ms=800)
        r.goto((700, 560), ms=420)  # away from the button, so its tooltip closes
        r.caption("leafdict --lookup from any app shows the word here")
        r.hide_cursor()
        app.forward("--lookup", "by the way")
        r.wait(0.5)
        r.pause(1500)
        r.caption("History keeps your last 100 lookups")
        r.click(NAV["History"], move_ms=520, after_ms=900)
        r.pause(1200)
        r.save()
    finally:
        app.close()


ALL = {
    "lookup": lookup,
    "own-dictionaries": own_dictionaries,
    "spelling": spelling,
    "word-book-flashcards": word_book_flashcards,
    "notes-familiarity": notes_familiarity,
    "navigation": navigation,
}
