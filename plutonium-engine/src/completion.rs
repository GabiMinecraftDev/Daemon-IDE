use std::collections::BTreeSet;
use std::ops::Range;

pub fn completion_candidates(
    text: &str,
    cursor: usize,
    extension: Option<&str>,
) -> (Range<usize>, Vec<String>) {
    let chars: Vec<char> = text.chars().collect();
    let cursor = cursor.min(chars.len());
    let start = chars[..cursor]
        .iter()
        .rposition(|character| !character.is_alphanumeric() && *character != '_')
        .map_or(0, |index| index + 1);
    let end = cursor
        + chars[cursor..]
            .iter()
            .position(|character| !character.is_alphanumeric() && *character != '_')
            .unwrap_or(chars.len() - cursor);
    let prefix: String = chars[start..cursor].iter().collect();
    let range = start..end;
    if prefix.chars().count() < 2 {
        return (range, Vec::new());
    }

    let mut words = BTreeSet::new();
    words.extend(
        text.split(|character: char| !character.is_alphanumeric() && character != '_')
            .filter(|word| word.starts_with(&prefix) && *word != prefix),
    );

    let keywords: &[&str] = match extension.unwrap_or_default() {
        "rs" => &[
            "async", "const", "enum", "fn", "for", "impl", "let", "match", "mut", "pub", "struct",
            "trait", "use",
        ],
        "py" => &[
            "class", "def", "elif", "else", "for", "from", "if", "import", "in", "lambda",
            "return", "self", "while", "with",
        ],
        "js" | "jsx" | "ts" | "tsx" => &[
            "async",
            "class",
            "const",
            "export",
            "function",
            "import",
            "interface",
            "let",
            "return",
            "type",
            "var",
        ],
        _ => &[],
    };
    words.extend(
        keywords
            .iter()
            .copied()
            .filter(|word| word.starts_with(&prefix) && *word != prefix),
    );

    let suggestions = words.into_iter().take(6).map(str::to_owned).collect();
    (range, suggestions)
}
