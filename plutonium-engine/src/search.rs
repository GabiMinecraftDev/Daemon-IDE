//! Find / replace helpers (plain text and regular expressions) and
//! "select next occurrence" utilities. All positions are char indices.

use std::ops::Range;

use regex::{Regex, RegexBuilder};

/// Upper bound of matches collected for highlighting and navigation.
pub const MAX_MATCHES: usize = 10_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct SearchOptions {
    pub case_sensitive: bool,
    pub whole_word: bool,
    pub use_regex: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchError(pub String);

impl std::fmt::Display for SearchError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for SearchError {}

pub fn build_regex(query: &str, options: SearchOptions) -> Result<Regex, SearchError> {
    let mut pattern = if options.use_regex {
        query.to_owned()
    } else {
        regex::escape(query)
    };
    if options.whole_word {
        pattern = format!(r"\b(?:{pattern})\b");
    }
    RegexBuilder::new(&pattern)
        .case_insensitive(!options.case_sensitive)
        .multi_line(true)
        .size_limit(10 * 1024 * 1024)
        .build()
        .map_err(|error| {
            // Keep only the first line: regex errors are multi-line diagrams.
            let message = error.to_string();
            let summary = message
                .lines()
                .rev()
                .find(|line| line.trim_start().starts_with("error:"))
                .or_else(|| message.lines().next())
                .unwrap_or("invalid pattern");
            SearchError(summary.trim().trim_start_matches("error:").trim().to_owned())
        })
}

/// Converts ascending byte offsets into char indices without rescanning the text.
struct ByteToChar<'a> {
    text: &'a str,
    byte: usize,
    chars: usize,
}

impl<'a> ByteToChar<'a> {
    fn new(text: &'a str) -> Self {
        Self {
            text,
            byte: 0,
            chars: 0,
        }
    }

    fn convert(&mut self, byte: usize) -> usize {
        if byte < self.byte {
            self.byte = 0;
            self.chars = 0;
        }
        self.chars += self.text[self.byte..byte].chars().count();
        self.byte = byte;
        self.chars
    }
}

/// All non-empty matches, as char ranges (at most [`MAX_MATCHES`]).
pub fn find_all(
    text: &str,
    query: &str,
    options: SearchOptions,
) -> Result<Vec<Range<usize>>, SearchError> {
    if query.is_empty() {
        return Ok(Vec::new());
    }
    let regex = build_regex(query, options)?;
    let mut converter = ByteToChar::new(text);
    let mut matches = Vec::new();
    for found in regex.find_iter(text) {
        if found.is_empty() {
            continue;
        }
        let start = converter.convert(found.start());
        let end = converter.convert(found.end());
        matches.push(start..end);
        if matches.len() >= MAX_MATCHES {
            break;
        }
    }
    Ok(matches)
}

fn char_to_byte(text: &str, char_index: usize) -> usize {
    text.char_indices()
        .nth(char_index)
        .map_or(text.len(), |(byte, _)| byte)
}

/// The replacement text for the match located at `range`, with `$1`/`${name}`
/// capture groups expanded in regex mode.
pub fn replacement_for(
    text: &str,
    range: Range<usize>,
    query: &str,
    replacement: &str,
    options: SearchOptions,
) -> Result<String, SearchError> {
    if !options.use_regex {
        return Ok(replacement.to_owned());
    }
    let regex = build_regex(query, options)?;
    let start = char_to_byte(text, range.start);
    let mut expanded = String::new();
    match regex.captures_at(text, start) {
        Some(captures) if captures.get(0).is_some_and(|whole| whole.start() == start) => {
            captures.expand(replacement, &mut expanded);
            Ok(expanded)
        }
        _ => Ok(replacement.to_owned()),
    }
}

/// Replaces every match; returns the new text and the number of replacements.
pub fn replace_all(
    text: &str,
    query: &str,
    replacement: &str,
    options: SearchOptions,
) -> Result<(String, usize), SearchError> {
    if query.is_empty() {
        return Ok((text.to_owned(), 0));
    }
    let regex = build_regex(query, options)?;
    let count = regex.find_iter(text).count();
    if count == 0 {
        return Ok((text.to_owned(), 0));
    }
    let replaced = if options.use_regex {
        regex.replace_all(text, replacement).into_owned()
    } else {
        regex
            .replace_all(text, regex::NoExpand(replacement))
            .into_owned()
    };
    Ok((replaced, count))
}

fn is_word_char(character: char) -> bool {
    character.is_alphanumeric() || character == '_'
}

/// The identifier around `index` (or touching it), if any.
pub fn word_range_at(text: &str, index: usize) -> Option<Range<usize>> {
    let chars: Vec<char> = text.chars().collect();
    let index = index.min(chars.len());
    let mut start = index;
    while start > 0 && is_word_char(chars[start - 1]) {
        start -= 1;
    }
    let mut end = index;
    while end < chars.len() && is_word_char(chars[end]) {
        end += 1;
    }
    (start < end).then_some(start..end)
}

/// Next literal occurrence of `needle` starting at `from` and wrapping around,
/// skipping the ranges listed in `taken`.
pub fn next_occurrence(
    text: &str,
    needle: &str,
    from: usize,
    taken: &[Range<usize>],
) -> Option<Range<usize>> {
    if needle.is_empty() {
        return None;
    }
    let needle_len = needle.chars().count();
    let from_byte = char_to_byte(text, from);
    let mut converter = ByteToChar::new(text);

    let overlaps = |start: usize| {
        taken
            .iter()
            .any(|range| start < range.end && range.start < start + needle_len)
    };

    let tail = text[from_byte..].match_indices(needle).map(|(byte, _)| byte + from_byte);
    let head = text[..from_byte].match_indices(needle).map(|(byte, _)| byte);
    tail.chain(head).find_map(|byte| {
        let start = converter.convert(byte);
        (!overlaps(start)).then_some(start..start + needle_len)
    })
}

/// Every literal occurrence of `needle` (at most [`MAX_MATCHES`]).
pub fn all_occurrences(text: &str, needle: &str) -> Vec<Range<usize>> {
    if needle.is_empty() {
        return Vec::new();
    }
    let needle_len = needle.chars().count();
    let mut converter = ByteToChar::new(text);
    text.match_indices(needle)
        .take(MAX_MATCHES)
        .map(|(byte, _)| {
            let start = converter.convert(byte);
            start..start + needle_len
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLAIN: SearchOptions = SearchOptions {
        case_sensitive: true,
        whole_word: false,
        use_regex: false,
    };

    #[test]
    fn finds_matches_with_char_indices_on_unicode_text() {
        let text = "café foo\nFOO é foo";
        let insensitive = SearchOptions {
            case_sensitive: false,
            ..PLAIN
        };
        assert_eq!(find_all(text, "foo", insensitive).unwrap(), vec![5..8, 9..12, 15..18]);
        assert_eq!(find_all(text, "foo", PLAIN).unwrap(), vec![5..8, 15..18]);
        assert!(find_all(text, "", PLAIN).unwrap().is_empty());
    }

    #[test]
    fn whole_word_and_plain_text_are_escaped() {
        let whole = SearchOptions {
            whole_word: true,
            ..PLAIN
        };
        assert_eq!(find_all("a.b ab a.b", "a.b", whole).unwrap(), vec![0..3, 7..10]);
        assert_eq!(find_all("foobar foo", "foo", whole).unwrap(), vec![7..10]);
    }

    #[test]
    fn regex_mode_supports_groups_and_reports_errors() {
        let regex = SearchOptions {
            use_regex: true,
            ..PLAIN
        };
        let (replaced, count) =
            replace_all("let a = 1;\nlet bb = 2;", r"let (\w+) = (\d)", "$2 => $1", regex).unwrap();
        assert_eq!(replaced, "1 => a;\n2 => bb;");
        assert_eq!(count, 2);

        let error = find_all("x", "(", regex).unwrap_err();
        assert!(!error.0.is_empty());
        assert!(!error.0.contains('\n'));
    }

    #[test]
    fn plain_replacement_keeps_dollar_signs_literal() {
        let (replaced, count) = replace_all("a a", "a", "$1", PLAIN).unwrap();
        assert_eq!(replaced, "$1 $1");
        assert_eq!(count, 2);
    }

    #[test]
    fn multi_line_anchors_match_each_line() {
        let regex = SearchOptions {
            use_regex: true,
            ..PLAIN
        };
        let (replaced, count) = replace_all("a\nb", "^", "// ", regex).unwrap();
        assert_eq!(replaced, "// a\n// b");
        assert_eq!(count, 2);
    }

    #[test]
    fn single_replacement_expands_captures_at_the_match() {
        let regex = SearchOptions {
            use_regex: true,
            ..PLAIN
        };
        let text = "x=1 y=2";
        let range = find_all(text, r"(\w)=(\d)", regex).unwrap()[1].clone();
        assert_eq!(
            replacement_for(text, range, r"(\w)=(\d)", "$2:$1", regex).unwrap(),
            "2:y"
        );
    }

    #[test]
    fn word_and_occurrence_helpers() {
        let text = "foo bar foo_baz foo";
        assert_eq!(word_range_at(text, 1), Some(0..3));
        assert_eq!(word_range_at(text, 3), Some(0..3));
        assert_eq!(word_range_at(text, 7), Some(4..7));
        assert_eq!(word_range_at("  ", 1), None);

        assert_eq!(next_occurrence(text, "foo", 3, &[0..3]), Some(8..11));
        // wraps around, skipping taken ranges
        assert_eq!(
            next_occurrence(text, "foo", 17, &[0..3, 8..11, 16..19]),
            None
        );
        assert_eq!(next_occurrence(text, "foo", 17, &[16..19]), Some(0..3));
        assert_eq!(all_occurrences(text, "foo"), vec![0..3, 8..11, 16..19]);
    }
}
