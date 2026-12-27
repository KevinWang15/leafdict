use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fs, io, path::Path};

#[derive(Default, Deserialize, Serialize)]
struct StudyMark {
    note: String,
    rating: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    review: Option<Review>,
}

#[derive(Deserialize, Serialize)]
struct Review {
    next: u64,
    step: usize,
}

pub const DAY: u64 = 86_400;
const INTERVALS: [u64; 7] = [1, 3, 7, 14, 30, 60, 120];

pub fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeMode {
    #[default]
    System,
    Light,
    Dark,
}

impl ThemeMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::System => "System",
            Self::Light => "Light",
            Self::Dark => "Dark",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum TextScale {
    Compact,
    #[default]
    Standard,
    Large,
}

impl TextScale {
    pub fn body_px(self) -> f32 {
        match self {
            Self::Compact => 13.0,
            Self::Standard => 14.0,
            Self::Large => 15.5,
        }
    }

    pub fn line_px(self) -> f32 {
        match self {
            Self::Compact => 20.0,
            Self::Standard => 22.0,
            Self::Large => 25.0,
        }
    }

    pub fn delta(self) -> f32 {
        self.body_px() - 14.0
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum HoverTrigger {
    #[default]
    Auto,
    Ctrl,
    Alt,
    Shift,
}

impl HoverTrigger {
    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "Auto dwell",
            Self::Ctrl => "Hold Ctrl",
            Self::Alt => {
                if cfg!(target_os = "macos") {
                    "Hold Option"
                } else {
                    "Hold Alt"
                }
            }
            Self::Shift => "Hold Shift",
        }
    }

    pub fn summary(self) -> &'static str {
        match self {
            Self::Auto => "Pause the pointer over a word for ~380 ms to preview its meaning.",
            Self::Ctrl => "Hold Ctrl while pointing at a word in another app.",
            Self::Alt => {
                if cfg!(target_os = "macos") {
                    "Hold Option (⌥) while pointing at a word in another app."
                } else {
                    "Hold Alt while pointing at a word in another app."
                }
            }
            Self::Shift => "Hold Shift while pointing at a word in another app.",
        }
    }
}

fn default_true() -> bool {
    true
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct ReadingPrefs {
    #[serde(default)]
    pub theme: ThemeMode,
    #[serde(default = "default_true")]
    pub colorful_content: bool,
    #[serde(default = "default_true")]
    pub tone_colors: bool,
    #[serde(default)]
    pub text_scale: TextScale,
    #[serde(default = "default_true")]
    pub hover_lookup: bool,
    #[serde(default)]
    pub hover_trigger: HoverTrigger,
}

impl Default for ReadingPrefs {
    fn default() -> Self {
        Self {
            theme: ThemeMode::System,
            colorful_content: true,
            tone_colors: true,
            text_scale: TextScale::Standard,
            hover_lookup: true,
            hover_trigger: HoverTrigger::Auto,
        }
    }
}

impl ReadingPrefs {
    fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

#[derive(Default, Deserialize, Serialize)]
pub struct Library {
    pub saved: Vec<String>,
    pub recent: Vec<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    marks: BTreeMap<String, StudyMark>,
    #[serde(default, skip_serializing_if = "ReadingPrefs::is_default")]
    pub prefs: ReadingPrefs,
}

impl Library {
    pub fn note(&self, key: &str) -> &str {
        self.marks.get(key).map_or("", |mark| mark.note.as_str())
    }

    pub fn rating(&self, key: &str) -> u8 {
        self.marks.get(key).map_or(0, |mark| mark.rating.min(5))
    }

    fn update_mark(&mut self, key: &str, change: impl FnOnce(&mut StudyMark)) {
        let mark = self.marks.entry(key.to_owned()).or_default();
        change(mark);
        if mark.note.is_empty() && mark.rating == 0 && mark.review.is_none() {
            self.marks.remove(key);
        }
    }

    pub fn set_note(&mut self, key: &str, note: &str) {
        self.update_mark(key, |mark| mark.note = note.trim().to_owned());
    }

    pub fn set_rating(&mut self, key: &str, rating: u8) {
        self.update_mark(key, |mark| mark.rating = rating.min(5));
    }

    pub fn review_order(&self) -> Vec<&str> {
        let mut words: Vec<_> = self.saved.iter().map(String::as_str).collect();
        words.sort_by_key(|key| self.rating(key));
        words
    }

    pub fn due(&self, key: &str) -> u64 {
        self.marks
            .get(key)
            .and_then(|mark| mark.review.as_ref())
            .map_or(0, |review| review.next)
    }

    fn review_step(&self, key: &str) -> usize {
        self.marks
            .get(key)
            .and_then(|mark| mark.review.as_ref())
            .map_or(0, |review| review.step)
            .min(INTERVALS.len() - 1)
    }

    pub fn remembered_days(&self, key: &str) -> u64 {
        INTERVALS[self.review_step(key)]
    }

    pub fn grade(&mut self, key: &str, remembered: bool, now: u64) {
        let step = self.review_step(key);
        self.update_mark(key, |mark| {
            let (delay, step) = if remembered {
                (INTERVALS[step] * DAY, (step + 1).min(INTERVALS.len() - 1))
            } else {
                (600, 0)
            };
            mark.review = Some(Review {
                next: now.saturating_add(delay),
                step,
            });
        });
    }
    pub fn load(path: &Path) -> io::Result<Self> {
        match fs::read(path) {
            Ok(bytes) => Ok(serde_json::from_slice(&bytes)?),
            Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(err) => Err(err),
        }
    }

    pub fn write(&self, path: &Path) -> io::Result<()> {
        let dir = path.parent().unwrap();
        fs::create_dir_all(dir)?;
        let mut file = tempfile::NamedTempFile::new_in(dir)?;
        serde_json::to_writer(&mut file, self)?;
        file.as_file().sync_all()?;
        file.persist(path)?;
        Ok(())
    }

    pub fn visit(&mut self, key: &str) {
        self.recent.retain(|word| word != key);
        self.recent.insert(0, key.to_owned());
        self.recent.truncate(100);
    }

    pub fn toggle(&mut self, key: &str) {
        if self.saved.iter().any(|word| word == key) {
            self.saved.retain(|word| word != key);
        } else {
            self.saved.insert(0, key.to_owned());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn due_dates_survive_restart_and_again_resets_interval() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("lib.json");
        let mut library = Library::default();
        assert_eq!(library.due("tea"), 0);
        assert_eq!(library.remembered_days("tea"), 1);
        library.grade("tea", true, 1000);
        assert_eq!(library.due("tea"), 1000 + DAY);
        library.write(&file).unwrap();
        let mut library = Library::load(&file).unwrap();
        assert_eq!(library.remembered_days("tea"), 3);
        library.grade("tea", true, 1000 + DAY);
        assert_eq!(library.due("tea"), 1000 + 4 * DAY);
        library.grade("tea", false, 5000);
        assert_eq!(library.remembered_days("tea"), 1);
        assert_eq!(library.due("tea"), 5600);
        library.grade("tea", true, 5600);
        assert_eq!(library.due("tea"), 5600 + DAY);
    }

    #[test]
    fn marks_upgrade_old_library_and_round_trip_independently() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library.json");
        fs::write(&path, r#"{"saved":["茶"],"recent":["苹果"]}"#).unwrap();
        let mut library = Library::load(&path).unwrap();
        library.set_note("茶", "  不加糖  ");
        library.set_rating("茶", 9);
        library.write(&path).unwrap();
        let mut library = Library::load(&path).unwrap();
        assert_eq!(library.note("茶"), "不加糖");
        assert_eq!(library.rating("茶"), 5);
        assert_eq!(library.saved, ["茶"]);
        assert_eq!(library.recent, ["苹果"]);
        library.set_note("茶", "");
        assert_eq!(library.rating("茶"), 5);
        library.set_rating("茶", 0);
        assert!(library.marks.is_empty());
        assert_eq!(library.prefs.theme, ThemeMode::System);
        assert!(library.prefs.colorful_content);
        assert!(library.prefs.tone_colors);
        assert_eq!(library.prefs.text_scale, TextScale::Standard);
        assert!(library.prefs.hover_lookup);
        assert_eq!(library.prefs.hover_trigger, HoverTrigger::Auto);
        library.prefs.theme = ThemeMode::Dark;
        library.prefs.colorful_content = false;
        library.prefs.text_scale = TextScale::Large;
        library.prefs.hover_lookup = false;
        library.prefs.hover_trigger = HoverTrigger::Alt;
        library.write(&path).unwrap();
        let reloaded = Library::load(&path).unwrap();
        assert_eq!(reloaded.prefs.theme, ThemeMode::Dark);
        assert!(!reloaded.prefs.colorful_content);
        assert!(reloaded.prefs.tone_colors);
        assert_eq!(reloaded.prefs.text_scale, TextScale::Large);
        assert!(!reloaded.prefs.hover_lookup);
        assert_eq!(reloaded.prefs.hover_trigger, HoverTrigger::Alt);
    }

    #[test]
    fn review_prioritizes_unrated_then_less_familiar_preserving_ties() {
        let mut library = Library::default();
        for key in ["one", "two", "three", "four"] {
            library.toggle(key);
        }
        library.set_rating("four", 2);
        library.set_rating("one", 2);
        library.set_rating("two", 5);
        assert_eq!(library.review_order(), ["three", "four", "one", "two"]);
        assert_eq!(library.saved, ["four", "three", "two", "one"]);
    }

    #[test]
    fn round_trip_and_update_library() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("profile/library.json");
        let mut library = Library::load(&path).unwrap();
        library.toggle("茶");
        for word in ["茶", "旅行", "茶"] {
            library.visit(word);
        }
        library.write(&path).unwrap();
        let mut restored = Library::load(&path).unwrap();
        assert_eq!(restored.saved, ["茶"]);
        assert_eq!(restored.recent, ["茶", "旅行"]);
        restored.toggle("茶");
        restored.write(&path).unwrap();
        assert!(Library::load(&path).unwrap().saved.is_empty());
    }
}
