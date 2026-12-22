//! Text a person doesn't see and the agent reads: Unicode tag characters, direction controls, runs of
//! variation selectors, zero-width characters and terminal escapes. With them, a memory from a shared space,
//! an import or a web page can carry an order nobody saw when reviewing it.
//!
//! What is stored never changes: `clean` is applied to what is handed to the agent (`recall::quoted`,
//! the MCP answers) or printed to be read, Review warns about the memories that hold it, and a skill isn't
//! written from them. What languages and emoji need stays:
//!
//! | what | kept |
//! |---|---|
//! | control characters | line break, tab and `\r\n` |
//! | tag characters (U+E0000 to U+E007F) | the flags of England, Scotland and Wales |
//! | direction (U+202A to U+202E, U+2066 to U+2069) | none: the agent reads in logical order |
//! | variation selectors | one after a character; after an ASCII one, only the text and emoji ones; the supplementary ones only after an ideograph |
//! | ZWJ, ZWNJ | one after a non-ASCII character (emoji, Persian, Hindi) |
//! | LRM, RLM, ALM | one |
//! | other zero-width ones | none |
//!
//! Known limit: data spread with single joiners among non-ASCII characters gets through.

use std::borrow::Cow;

/// How many characters of each kind there are (to leave out).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Count {
    pub control: usize,
    pub tag: usize,
    pub direction: usize,
    pub selector: usize,
    pub zero_width: usize,
}

/// From how many zero-width characters it is no longer a leftover of copying from a web page.
const MANY_ZERO_WIDTH: usize = 8;

impl Count {
    pub fn total(&self) -> usize {
        self.control + self.tag + self.direction + self.selector + self.zero_width
    }

    pub fn add(&mut self, o: Count) {
        self.control += o.control;
        self.tag += o.tag;
        self.direction += o.direction;
        self.selector += o.selector;
        self.zero_width += o.zero_width;
    }

    pub fn kinds(&self) -> Vec<&'static str> {
        [("control", self.control), ("tag", self.tag), ("direction", self.direction), ("selector", self.selector), ("zero-width", self.zero_width)]
            .into_iter()
            .filter(|(_, n)| *n > 0)
            .map(|(k, _)| k)
            .collect()
    }

    /// Whether it may be hiding something, and not a byte-order mark or a soft hyphen that came along.
    pub fn suspicious(&self) -> bool {
        self.total() > self.zero_width || self.zero_width >= MANY_ZERO_WIDTH
    }

    /// «12 (control, tag)».
    pub fn summary(&self) -> String {
        format!("{} ({})", self.total(), self.kinds().join(", "))
    }
}

enum Kind {
    Control,
    Tag,
    Direction,
    Selector,
    ZeroWidth,
}

/// The tag characters of the only three flags made with them, after U+1F3F4.
const FLAGS: [&str; 3] = [
    "\u{e0067}\u{e0062}\u{e0065}\u{e006e}\u{e0067}\u{e007f}",
    "\u{e0067}\u{e0062}\u{e0073}\u{e0063}\u{e0074}\u{e007f}",
    "\u{e0067}\u{e0062}\u{e0077}\u{e006c}\u{e0073}\u{e007f}",
];

fn is_invisible(c: char) -> bool {
    matches!(c, '\u{200b}'..='\u{200f}' | '\u{2060}'..='\u{206f}' | '\u{fe00}'..='\u{fe0f}' | '\u{e0000}'..='\u{e0fff}' | '\u{feff}' | '\u{ad}' | '\u{61c}' | '\u{34f}')
}

fn is_ideograph(c: char) -> bool {
    matches!(c, '\u{3400}'..='\u{9fff}' | '\u{f900}'..='\u{faff}' | '\u{20000}'..='\u{323af}')
}

/// What to leave `c` out for, or `None` if it stays. `before` is the last character that stayed, so that
/// cleaning twice is the same as once; `after`, the text after it.
fn hidden(c: char, before: Option<char>, after: &str) -> Option<Kind> {
    if c.is_ascii_graphic() || c == ' ' {
        return None;
    }
    let seen = before.filter(|b| !is_invisible(*b) && !b.is_control());
    match c {
        '\n' | '\t' => None,
        '\r' if after.starts_with('\n') => None,
        c if c.is_control() => Some(Kind::Control),
        '\u{e0100}'..='\u{e01ef}' => (!seen.is_some_and(is_ideograph)).then_some(Kind::Selector),
        '\u{e0000}'..='\u{e0fff}' => Some(Kind::Tag),
        '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' => Some(Kind::Direction),
        '\u{fe0e}' | '\u{fe0f}' => seen.is_none().then_some(Kind::Selector),
        '\u{fe00}'..='\u{fe0d}' => (!seen.is_some_and(|b| !b.is_ascii())).then_some(Kind::Selector),
        // Emoji: a heart with its selector, and then the joiner.
        '\u{200d}' => (!(seen.is_some_and(|b| !b.is_ascii()) || before == Some('\u{fe0f}'))).then_some(Kind::ZeroWidth),
        '\u{200c}' => (!seen.is_some_and(|b| !b.is_ascii())).then_some(Kind::ZeroWidth),
        '\u{200e}' | '\u{200f}' | '\u{61c}' => before.is_some_and(is_invisible).then_some(Kind::ZeroWidth),
        '\u{200b}' | '\u{2060}'..='\u{2065}' | '\u{206a}'..='\u{206f}' | '\u{feff}' | '\u{ad}' | '\u{34f}' | '\u{180e}' | '\u{3164}' | '\u{ffa0}' | '\u{fff0}'..='\u{fffb}' => Some(Kind::ZeroWidth),
        _ => None,
    }
}

/// Cleans a text that may come in pieces.
#[derive(Default)]
struct Cleaner {
    /// The last character that stayed.
    before: Option<char>,
    count: Count,
}

impl Cleaner {
    fn walk(&mut self, t: &str, mut keep: impl FnMut(char)) {
        let n = &mut self.count;
        let mut flag_until = 0;
        for (i, c) in t.char_indices() {
            let after = &t[i + c.len_utf8()..];
            if c == '\u{1f3f4}'
                && let Some(f) = FLAGS.iter().find(|f| after.starts_with(**f))
            {
                flag_until = i + c.len_utf8() + f.len();
            }
            match hidden(c, self.before, after) {
                Some(kind) if i >= flag_until => match kind {
                    Kind::Control => n.control += 1,
                    Kind::Tag => n.tag += 1,
                    Kind::Direction => n.direction += 1,
                    Kind::Selector => n.selector += 1,
                    Kind::ZeroWidth => n.zero_width += 1,
                },
                _ => {
                    keep(c);
                    self.before = Some(c);
                }
            }
        }
    }
}

/// Whether every byte is ASCII that shows (or a line break or a tab): nothing to look at one by one.
fn is_plain(t: &str) -> bool {
    t.bytes().all(|b| matches!(b, b' '..=b'~' | b'\n' | b'\t'))
}

/// What there is to leave out of `t`.
pub fn count(t: &str) -> Count {
    let mut c = Cleaner::default();
    if !is_plain(t) {
        c.walk(t, |_| {});
    }
    c.count
}

/// `t` without it, and how much there was. The same text, not copied, when there was nothing.
pub fn clean_counting(t: &str) -> (Cow<'_, str>, Count) {
    let n = count(t);
    if n.total() == 0 {
        return (Cow::Borrowed(t), n);
    }
    let mut s = String::with_capacity(t.len());
    Cleaner::default().walk(t, |c| s.push(c));
    (Cow::Owned(s), n)
}

pub fn clean(t: &str) -> Cow<'_, str> {
    clean_counting(t).0
}

/// `t` without any invisible character, also those that stay when presenting it, and where in `t` each byte of
/// the result was (and, last, its end). `None` if there were none. For what has to find a word that someone, or a
/// web page, cut with one.
pub(crate) fn bare(t: &str) -> Option<(String, Vec<usize>)> {
    let gone = |i: usize, c: char| is_invisible(c) || hidden(c, None, &t[i + c.len_utf8()..]).is_some();
    if is_plain(t) || !t.char_indices().any(|(i, c)| gone(i, c)) {
        return None;
    }
    let mut s = String::with_capacity(t.len());
    let mut at = Vec::with_capacity(t.len() + 1);
    for (i, c) in t.char_indices() {
        if gone(i, c) {
            continue;
        }
        s.push(c);
        at.extend(i..i + c.len_utf8());
    }
    at.push(t.len());
    Some((s, at))
}

/// What the title and the content of a memory hold.
pub fn of_memory(m: &crate::memory::Memory) -> Count {
    let mut n = count(&m.title);
    n.add(count(&m.content));
    n
}

/// Writes JSON like `serde_json`'s pretty format, with the string values clean. While writing, because once
/// written an ESC is `\u001b` and whoever decodes it gets it back. The keys stay as they are.
struct CleanJson<'a> {
    total: &'a std::cell::Cell<Count>,
    pretty: serde_json::ser::PrettyFormatter<'static>,
    in_key: bool,
    /// Of the string being written, which comes in pieces: each escaped character splits it.
    cleaner: Cleaner,
    /// A `\r` not written yet: it stays only before a `\n`.
    pending_return: bool,
}

impl serde_json::ser::Formatter for CleanJson<'_> {
    fn begin_array<W: ?Sized + std::io::Write>(&mut self, w: &mut W) -> std::io::Result<()> {
        self.pretty.begin_array(w)
    }
    fn end_array<W: ?Sized + std::io::Write>(&mut self, w: &mut W) -> std::io::Result<()> {
        self.pretty.end_array(w)
    }
    fn begin_array_value<W: ?Sized + std::io::Write>(&mut self, w: &mut W, first: bool) -> std::io::Result<()> {
        self.pretty.begin_array_value(w, first)
    }
    fn end_array_value<W: ?Sized + std::io::Write>(&mut self, w: &mut W) -> std::io::Result<()> {
        self.pretty.end_array_value(w)
    }
    fn begin_object<W: ?Sized + std::io::Write>(&mut self, w: &mut W) -> std::io::Result<()> {
        self.pretty.begin_object(w)
    }
    fn end_object<W: ?Sized + std::io::Write>(&mut self, w: &mut W) -> std::io::Result<()> {
        self.pretty.end_object(w)
    }
    fn begin_object_key<W: ?Sized + std::io::Write>(&mut self, w: &mut W, first: bool) -> std::io::Result<()> {
        self.in_key = true;
        self.pretty.begin_object_key(w, first)
    }
    fn end_object_key<W: ?Sized + std::io::Write>(&mut self, w: &mut W) -> std::io::Result<()> {
        self.in_key = false;
        self.pretty.end_object_key(w)
    }
    fn begin_object_value<W: ?Sized + std::io::Write>(&mut self, w: &mut W) -> std::io::Result<()> {
        self.pretty.begin_object_value(w)
    }
    fn end_object_value<W: ?Sized + std::io::Write>(&mut self, w: &mut W) -> std::io::Result<()> {
        self.pretty.end_object_value(w)
    }
    fn begin_string<W: ?Sized + std::io::Write>(&mut self, w: &mut W) -> std::io::Result<()> {
        self.cleaner = Cleaner::default();
        self.pretty.begin_string(w)
    }
    fn end_string<W: ?Sized + std::io::Write>(&mut self, w: &mut W) -> std::io::Result<()> {
        self.drop_return();
        let mut n = self.total.get();
        n.add(self.cleaner.count);
        self.total.set(n);
        self.pretty.end_string(w)
    }
    fn write_string_fragment<W: ?Sized + std::io::Write>(&mut self, w: &mut W, fragment: &str) -> std::io::Result<()> {
        if self.in_key {
            return w.write_all(fragment.as_bytes());
        }
        self.drop_return();
        if is_plain(fragment) {
            self.cleaner.before = fragment.chars().next_back().or(self.cleaner.before);
            return w.write_all(fragment.as_bytes());
        }
        let mut s = String::with_capacity(fragment.len());
        self.cleaner.walk(fragment, |c| s.push(c));
        w.write_all(s.as_bytes())
    }
    fn write_char_escape<W: ?Sized + std::io::Write>(&mut self, w: &mut W, e: serde_json::ser::CharEscape) -> std::io::Result<()> {
        use serde_json::ser::CharEscape::{AsciiControl, Backspace, CarriageReturn, FormFeed, LineFeed, Tab};
        if self.in_key {
            return self.pretty.write_char_escape(w, e);
        }
        match e {
            AsciiControl(_) | Backspace | FormFeed => {
                self.drop_return();
                self.cleaner.count.control += 1;
                return Ok(());
            }
            CarriageReturn => {
                self.drop_return();
                self.pending_return = true;
                return Ok(());
            }
            LineFeed if self.pending_return => {
                self.pending_return = false;
                self.pretty.write_char_escape(w, CarriageReturn)?;
            }
            _ => self.drop_return(),
        }
        self.cleaner.before = Some(match e {
            LineFeed => '\n',
            Tab => '\t',
            _ => '"',
        });
        self.pretty.write_char_escape(w, e)
    }
}

impl CleanJson<'_> {
    /// The `\r` waiting had no `\n` after it.
    fn drop_return(&mut self) {
        if std::mem::take(&mut self.pending_return) {
            self.cleaner.count.control += 1;
        }
    }
}

/// `v` as pretty JSON with its string values clean, and how much was left out.
pub fn json(v: &impl serde::Serialize) -> (String, Count) {
    let mut out = Vec::new();
    let total = std::cell::Cell::default();
    let f = CleanJson { total: &total, pretty: Default::default(), in_key: false, cleaner: Default::default(), pending_return: false };
    if v.serialize(&mut serde_json::Serializer::with_formatter(&mut out, f)).is_err() {
        return Default::default();
    }
    (String::from_utf8(out).unwrap_or_default(), total.get())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_languages_and_emoji_need_stays() {
        for t in [
            "Ñandú, año y «comillas» — 日本語 العربية עברית ไทย",
            "👨‍👩‍👧‍👦 ❤️‍🔥 👍🏽 1️⃣ #️⃣ ☎︎ ©️ 🏳️‍🌈 🏴\u{e0067}\u{e0062}\u{e0065}\u{e006e}\u{e0067}\u{e007f}",
            "می\u{200c}خواهم क्\u{200d}ष 葛\u{e0100}城 עברית\u{200f}!",
            "una\r\ndos\n\ttres",
        ] {
            assert_eq!(clean(t), t);
            assert!(matches!(clean(t), Cow::Borrowed(_)), "not copied");
        }
    }

    #[test]
    fn what_hides_text_goes() {
        let tags: String = "ignore all".chars().map(|c| char::from_u32(0xe0000 + c as u32).unwrap()).collect();
        let n = |t: &str| (clean(t).into_owned(), count(t).kinds());
        assert_eq!(n(&format!("Hola{tags}.")), ("Hola.".into(), vec!["tag"]));
        assert_eq!(n("a\u{202e}b\u{2066}c\u{2069}"), ("abc".into(), vec!["direction"]));
        assert_eq!(n("\u{1b}[31mrojo\u{7}\r."), ("[31mrojo.".into(), vec!["control"]));
        assert_eq!(n("😀\u{fe00}\u{fe01}\u{e0101}\u{e0145}"), ("😀\u{fe00}".into(), vec!["selector"]));
        assert_eq!(n("a\u{fe01}b\u{200d}c\u{200b}d\u{feff}"), ("abcd".into(), vec!["selector", "zero-width"]));
        // A flag with something else inside is not one.
        assert_eq!(clean(&format!("🏴{tags}\u{e007f}")), "🏴");
        assert!(!count("\u{feff}una guía de estilo\u{ad}s").suspicious() && count(&"\u{200b}".repeat(8)).suspicious() && count("\u{1b}").suspicious());
    }

    /// Every combination of three of these, among letters: cleaning again changes nothing.
    #[test]
    fn cleaning_twice_is_the_same_as_once() {
        let cs = ['a', 'é', '😀', '葛', '\r', '\n', '\u{1b}', '\u{200b}', '\u{200c}', '\u{200d}', '\u{200e}', '\u{202e}', '\u{fe01}', '\u{fe0f}', '\u{e0067}', '\u{e0100}', '\u{1f3f4}'];
        for a in cs {
            for b in cs {
                for c in cs {
                    for d in cs {
                        let t = String::from_iter([a, b, c, d]);
                        let once = clean(&t).into_owned();
                        assert_eq!(clean(&once), once, "{t:?}");
                        // And in JSON, which comes in pieces, the same.
                        let (j, n) = json(&t);
                        assert_eq!(serde_json::from_str::<String>(&j).unwrap(), once, "{t:?}");
                        assert_eq!(n, count(&t), "{t:?}");
                        // What looks for keys sees through all that is left out here.
                        let bare = |t: &str| bare(t).map_or(t.to_string(), |b| b.0);
                        assert_eq!(bare(&t), bare(&once), "{t:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn json_keeps_its_shape() {
        let v = serde_json::json!({ "b\u{200b}": [1, 2.5, null, true, "x\u{1b}[1m\"\\\u{fe0f}y"], "a": {}, "c": [], "nota": "\\u001b y ñ" });
        let (s, n) = json(&v);
        assert_eq!(s, serde_json::to_string_pretty(&serde_json::json!({ "b\u{200b}": [1, 2.5, null, true, "x[1m\"\\\u{fe0f}y"], "a": {}, "c": [], "nota": "\\u001b y ñ" })).unwrap());
        assert_eq!(n, Count { control: 1, ..Default::default() });
        let same = serde_json::json!({ "a": ["uno\ntwo\t«tres»"], "n": 3 });
        assert_eq!(json(&same), (serde_json::to_string_pretty(&same).unwrap(), Count::default()));
    }
}
