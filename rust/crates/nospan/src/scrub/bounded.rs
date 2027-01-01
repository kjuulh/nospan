//! Whole-occurrence replacement of a literal, shared by the echoed-argument
//! and home-directory rules.

/// Replaces every occurrence of `needle` in `text` with `with`, except where
/// the byte just before or after it satisfies `joins` (it's part of a longer
/// word). Scans left to right; replacements don't overlap.
pub(super) fn replace_bounded(
    text: &str,
    needle: &str,
    with: &str,
    joins: fn(u8) -> bool,
) -> String {
    if needle.is_empty() {
        return text.to_owned();
    }
    let bytes = text.as_bytes();
    let (mut out, mut kept, mut from) = (String::with_capacity(text.len()), 0, 0);
    while let Some(found) = text[from..].find(needle) {
        let (start, end) = (from + found, from + found + needle.len());
        let before = start > 0 && joins(bytes[start - 1]);
        let after = bytes.get(end).is_some_and(|b| joins(*b));
        if before || after {
            from = start + text[start..].chars().next().map_or(1, char::len_utf8);
            continue;
        }
        out.push_str(&text[kept..start]);
        out.push_str(with);
        (kept, from) = (end, end);
    }
    out.push_str(&text[kept..]);
    out
}
