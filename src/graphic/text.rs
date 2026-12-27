//! Filling in placeholders: `{Name}` from an item's fields, `{Feed:ref}`
//! from a data feed. `{{` and `}}` write a brace.

use std::collections::BTreeMap;
use std::ops::Range;

/// Where `{Feed:ref}` placeholders read from.
pub trait Data {
    /// One value: a cell (`B2`, or `Title:3` for the column headed Title,
    /// row 3) or a JSON pointer (`/home/score`).
    fn value(&self, feed: &str, reference: &str) -> Option<String>;
    /// Many: a column (`A`, `Title`) or an array (`/items`, `/items/*/title`).
    fn values(&self, feed: &str, reference: &str) -> Vec<String>;
    /// The folder of the project file, which pictures' relative paths are
    /// from; none when the project has no file yet.
    fn folder(&self) -> Option<std::path::PathBuf> {
        None
    }
}

/// No data feeds.
pub struct NoData;

impl Data for NoData {
    fn value(&self, _: &str, _: &str) -> Option<String> {
        None
    }
    fn values(&self, _: &str, _: &str) -> Vec<String> {
        Vec::new()
    }
}

/// A stretch of filled-in text that came from a placeholder: where it is
/// in the filled text, where the placeholder is in the text as written,
/// and what it reads (a field's name, or `Feed:ref`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Span {
    pub out: Range<usize>,
    pub src: Range<usize>,
    pub name: String,
}

/// `text` with its placeholders filled. A field the item has no value for
/// is empty; a feed value that cannot be found is left as written, so the
/// mistake shows.
pub fn fill(text: &str, fields: &BTreeMap<String, String>, data: &dyn Data) -> String {
    fill_spans(text, fields, data).0
}

/// `text` filled, and where each placeholder's value went.
pub fn fill_spans(text: &str, fields: &BTreeMap<String, String>, data: &dyn Data) -> (String, Vec<Span>) {
    let mut out = String::with_capacity(text.len());
    let mut spans = Vec::new();
    let mut at = 0;
    while let Some(i) = text[at..].find(['{', '}']).map(|i| at + i) {
        out.push_str(&text[at..i]);
        let c = text.as_bytes()[i] as char;
        if text[i + 1..].starts_with(c) {
            out.push(c);
            at = i + 2;
            continue;
        }
        if c == '}' {
            out.push('}');
            at = i + 1;
            continue;
        }
        let Some(end) = text[i + 1..].find('}').map(|e| i + 1 + e) else {
            out.push_str(&text[i..]);
            return (out, spans);
        };
        let inner = &text[i + 1..end];
        let from = out.len();
        match inner.split_once(':') {
            Some((feed, reference)) => match data.value(feed.trim(), reference.trim()) {
                Some(v) => out.push_str(&v),
                None => out.push_str(&text[i..=end]),
            },
            // A field's value can itself read a feed.
            None => {
                let v = fields.get(inner.trim()).map(String::as_str).unwrap_or_default();
                if v.contains('{') && !v.contains(&format!("{{{inner}}}")) {
                    out.push_str(&fill(v, &BTreeMap::new(), data));
                } else {
                    out.push_str(v);
                }
            }
        }
        spans.push(Span { out: from..out.len(), src: i..end + 1, name: inner.trim().to_string() });
        at = end + 1;
    }
    out.push_str(&text[at..]);
    (out, spans)
}

/// `text` written so that filling it gives it back as it is: braces
/// doubled.
pub fn escape(text: &str) -> String {
    text.replace('{', "{{").replace('}', "}}")
}

/// Where each placeholder is written in `text`, braces included.
pub fn placeholders(text: &str) -> Vec<Range<usize>> {
    let mut out = Vec::new();
    let mut at = 0;
    while let Some(i) = text[at..].find('{').map(|i| at + i) {
        if text[i + 1..].starts_with('{') {
            at = i + 2;
            continue;
        }
        let Some(end) = text[i + 1..].find(['}', '{', '\n']).map(|e| i + 1 + e) else { break };
        if text.as_bytes()[end] == b'}' && end > i + 1 {
            out.push(i..end + 1);
            at = end + 1;
        } else {
            at = end;
        }
    }
    out
}

/// The fields `text` uses, in order, once each.
pub fn fields_in(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut rest = text;
    while let Some(i) = rest.find('{') {
        let after = &rest[i + 1..];
        if let Some(rest_after) = after.strip_prefix('{') {
            rest = rest_after;
            continue;
        }
        let Some(end) = after.find('}') else { break };
        let inner = after[..end].trim();
        if !inner.is_empty() && !inner.contains(':') && !out.iter().any(|f| f == inner) {
            out.push(inner.to_string());
        }
        rest = &after[end + 1..];
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Scores;

    impl Data for Scores {
        fn value(&self, feed: &str, reference: &str) -> Option<String> {
            (feed == "Scores" && reference == "B2").then(|| "3".into())
        }
        fn values(&self, _: &str, _: &str) -> Vec<String> {
            Vec::new()
        }
    }

    #[test]
    fn spans_say_where_each_value_went() {
        let fields: BTreeMap<String, String> = [("Name".to_string(), "Ada".to_string()), ("Empty".to_string(), String::new())].into();
        let (out, spans) = fill_spans("Hi {Name}, {{x}} {Scores:B2}{Empty}!", &fields, &Scores);
        assert_eq!(out, "Hi Ada, {x} 3!");
        assert_eq!(spans.iter().map(|s| (&out[s.out.clone()], s.src.clone(), s.name.as_str())).collect::<Vec<_>>(), [("Ada", 3..9, "Name"), ("3", 17..28, "Scores:B2"), ("", 28..35, "Empty")]);
    }

    #[test]
    fn escaped_text_fills_back_to_itself() {
        for t in ["{Name} and {{braces}}", "a } b { c", "plain"] {
            assert_eq!(fill(&escape(t), &BTreeMap::new(), &NoData), t);
        }
    }

    #[test]
    fn placeholders_are_found_as_written() {
        let t = "{A} {{not}} {B:C2} {open\n{} x}";
        assert_eq!(placeholders(t).iter().map(|r| &t[r.clone()]).collect::<Vec<_>>(), ["{A}", "{B:C2}"]);
    }

    #[test]
    fn placeholders_are_filled_from_fields_and_feeds() {
        let fields: BTreeMap<String, String> = [("Name".to_string(), "Ada Lovelace".to_string()), ("Home".to_string(), "{Scores:B2}".to_string())].into();
        assert_eq!(fill("{Name}, {Title}", &fields, &NoData), "Ada Lovelace, ");
        assert_eq!(fill("Home {Scores:B2} away {Scores:C9}", &fields, &Scores), "Home 3 away {Scores:C9}", "a missing value shows as written");
        assert_eq!(fill("{Home}", &fields, &Scores), "3", "a field's value can read a feed");
        assert_eq!(fill("{{literal}} {", &fields, &NoData), "{literal} {");
        assert_eq!(fields_in("{Name} {Scores:B2} {Title} {Name} {{x}}"), ["Name", "Title"]);
    }
}
