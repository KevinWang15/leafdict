use super::*;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, PartialEq, Debug)]
pub enum Request {
    Show,
    Background,
    Clipboard,
    Lookup(String),
}

pub const USAGE: &str = "leafdict [--clipboard | --lookup WORD OR PHRASE | --background]";

fn term(text: &str) -> Result<String, &'static str> {
    if text.len() > 4096 {
        return Err("Select a word or short phrase, not a whole document");
    }
    let query = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if query.is_empty() {
        return Err("No word to look up");
    }
    if query.chars().count() > 200 {
        return Err("Lookup is limited to 200 characters");
    }
    Ok(query)
}

impl Request {
    pub fn parse(args: &[String]) -> Result<Self, &'static str> {
        match args {
            [] => Ok(Self::Show),
            [flag] if flag == "--background" => Ok(Self::Background),
            [flag] if flag == "--clipboard" => Ok(Self::Clipboard),
            [flag, words @ ..] if flag == "--lookup" => Ok(Self::Lookup(term(&words.join(" "))?)),
            _ => Err(USAGE),
        }
    }
}

fn copied_term(text: Option<String>) -> Result<String, &'static str> {
    let text = text
        .as_deref()
        .filter(|text| !text.trim().is_empty())
        .ok_or("The clipboard has no text. Type a word in the search field instead.")?;
    term(text)
        .map_err(|_| "That text is too long. Copy a word or phrase of 200 characters or fewer.")
}

impl Desk {
    pub fn open_request(&mut self, request: Request, window: &mut Window, cx: &mut Context<Self>) {
        cx.activate(true);
        window.activate_window();
        let query = match request {
            Request::Show | Request::Background => return,
            Request::Lookup(text) => term(&text),
            Request::Clipboard => {
                copied_term(cx.read_from_clipboard().and_then(|item| item.text()))
            }
        };
        match query {
            Ok(query) => {
                self.field
                    .update(cx, |field, cx| field.set_value(query, cx));
                self.navigate(Page::Search, cx);
                self.select(0, cx);
                window.focus(&self.field.read(cx).focus_handle(cx), cx);
            }
            Err(message) => {
                self.search_problem = Some(message);
                cx.notify();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Request, copied_term, term};
    #[test]
    fn paste_search_handles_empty_oversized_and_multilingual_text() {
        assert_eq!(copied_term(None), copied_term(Some(" \n ".into())));
        assert!(copied_term(None).is_err());
        assert!(copied_term(Some("茶".repeat(201))).is_err());
        assert_eq!(
            copied_term(Some("  绿茶\n green tea  ".into())).as_deref(),
            Ok("绿茶 green tea")
        );
    }
    #[test]
    fn lookup_requests_preserve_unicode_and_limit_input() {
        assert_eq!(
            Request::parse(&["--background".into()]),
            Ok(Request::Background)
        );
        assert!(Request::parse(&["--background".into(), "--lookup".into()]).is_err());
        assert_eq!(
            Request::parse(&["--lookup".into(), " 绿茶\n tea ".into()]),
            Ok(Request::Lookup("绿茶 tea".into()))
        );
        assert!(term(&"词".repeat(201)).is_err());
        assert!(Request::parse(&["--lookup".into()]).is_err());
        assert!(Request::parse(&["--clipboard".into(), "unexpected".into()]).is_err());
    }
}
