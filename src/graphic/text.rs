//! Filling in placeholders: `{Name}` from an item's fields, `{Feed:ref}`
//! from a data feed. `{{` and `}}` write a brace.

use std::collections::BTreeMap;

/// Where `{Feed:ref}` placeholders read from.
pub trait Data {
    /// One value: a cell (`B2`, or `Title:3` for the column headed Title,
    /// row 3) or a JSON pointer (`/home/score`).
    fn value(&self, feed: &str, reference: &str) -> Option<String>;
    /// Many: a column (`A`, `Title`) or an array (`/items`, `/items/*/title`).
    fn values(&self, feed: &str, reference: &str) -> Vec<String>;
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

/// `text` with its placeholders filled. A field the item has no value for
/// is empty; a feed value that cannot be found is left as written, so the
/// mistake shows.
pub fn fill(text: &str, fields: &BTreeMap<String, String>, data: &dyn Data) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(i) = rest.find(['{', '}']) {
        out.push_str(&rest[..i]);
        let c = rest.as_bytes()[i];
        let after = &rest[i + 1..];
        if let Some(rest_after) = after.strip_prefix(c as char) {
            out.push(c as char);
            rest = rest_after;
            continue;
        }
        if c == b'}' {
            out.push('}');
            rest = after;
            continue;
        }
        let Some(end) = after.find('}') else {
            out.push_str(&rest[i..]);
            return out;
        };
        let inner = &after[..end];
        match inner.split_once(':') {
            Some((feed, reference)) => match data.value(feed.trim(), reference.trim()) {
                Some(v) => out.push_str(&v),
                None => out.push_str(&rest[i..i + end + 2]),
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
        rest = &after[end + 1..];
    }
    out.push_str(rest);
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
    fn placeholders_are_filled_from_fields_and_feeds() {
        let fields: BTreeMap<String, String> = [("Name".to_string(), "Ada Lovelace".to_string()), ("Home".to_string(), "{Scores:B2}".to_string())].into();
        assert_eq!(fill("{Name}, {Title}", &fields, &NoData), "Ada Lovelace, ");
        assert_eq!(fill("Home {Scores:B2} away {Scores:C9}", &fields, &Scores), "Home 3 away {Scores:C9}", "a missing value shows as written");
        assert_eq!(fill("{Home}", &fields, &Scores), "3", "a field's value can read a feed");
        assert_eq!(fill("{{literal}} {", &fields, &NoData), "{literal} {");
        assert_eq!(fields_in("{Name} {Scores:B2} {Title} {Name} {{x}}"), ["Name", "Title"]);
    }
}
