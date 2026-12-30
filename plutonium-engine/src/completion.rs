use std::collections::BTreeSet;
use std::ops::Range;

pub fn completion_candidates(
    text: &str,
    cursor: usize,
    extension: Option<&str>,
) -> (Range<usize>, Vec<String>) {
    // This runs on every frame while the editor has focus: work on slices of
    // `text` instead of copying the whole document into a `Vec<char>`.
    let (cursor, cursor_byte) = match text.char_indices().nth(cursor) {
        Some((byte, _)) => (cursor, byte),
        None => (text.chars().count(), text.len()),
    };
    let is_word = |character: &char| character.is_alphanumeric() || *character == '_';
    let (head, tail) = text.split_at(cursor_byte);
    let prefix_byte = head
        .char_indices()
        .rev()
        .take_while(|(_, character)| is_word(character))
        .last()
        .map_or(cursor_byte, |(byte, _)| byte);
    let prefix = &head[prefix_byte..];
    let prefix_len = prefix.chars().count();
    let range = cursor - prefix_len..cursor + tail.chars().take_while(is_word).count();
    if prefix_len < 2 {
        return (range, Vec::new());
    }

    let mut words = BTreeSet::new();
    words.extend(
        text.split(|character: char| !character.is_alphanumeric() && character != '_')
            .filter(|word| word.starts_with(prefix) && *word != prefix),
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
            .filter(|word| word.starts_with(prefix) && *word != prefix),
    );

    let suggestions = words.into_iter().take(6).map(str::to_owned).collect();
    (range, suggestions)
}
