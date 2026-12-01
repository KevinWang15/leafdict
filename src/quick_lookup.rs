use super::*;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, PartialEq, Debug)]
pub enum Request {
    Show,
    Clipboard,
    Lookup(String),
}

pub const USAGE: &str = "leafdict [--clipboard | --lookup WORD OR PHRASE]";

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
            [flag] if flag == "--clipboard" => Ok(Self::Clipboard),
            [flag, words @ ..] if flag == "--lookup" => Ok(Self::Lookup(term(&words.join(" "))?)),
            _ => Err(USAGE),
        }
    }
}

impl Desk {
    pub fn open_request(&mut self, request: Request, window: &mut Window, cx: &mut Context<Self>) {
        cx.activate(true);
        window.activate_window();
        let query = match request {
            Request::Show => return,
            Request::Lookup(text) => term(&text),
            Request::Clipboard => cx
                .read_from_clipboard()
                .and_then(|item| item.text())
                .ok_or("Clipboard contains no text")
                .and_then(|text| term(&text)),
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
                self.notice = Some(message.into());
                cx.notify();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Request, term};
    #[test]
    fn lookup_requests_preserve_unicode_and_limit_input() {
        assert_eq!(
            Request::parse(&["--lookup".into(), " 绿茶\n tea ".into()]),
            Ok(Request::Lookup("绿茶 tea".into()))
        );
        assert!(term(&"词".repeat(201)).is_err());
        assert!(Request::parse(&["--lookup".into()]).is_err());
        assert!(Request::parse(&["--clipboard".into(), "unexpected".into()]).is_err());
    }
}
