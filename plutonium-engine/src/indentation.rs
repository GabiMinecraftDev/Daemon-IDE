use std::ops::Range;

/// Récupère l'indentation de la ligne située au curseur.
/// cursor utilise un index en caractères Unicode.
pub fn indentation_for_newline(text: &str, cursor: usize) -> String {
    let chars: Vec<char> = text.chars().collect();
    let cursor = cursor.min(chars.len());

    let line_start = chars[..cursor]
        .iter()
        .rposition(|c| *c == '\n')
        .map_or(0, |i| i + 1);

    chars[line_start..cursor]
        .iter()
        .take_while(|c| **c == ' ' || **c == '\t')
        .collect()
}

/// Réindentation simple basée sur les accolades, crochets et parenthèses.
/// Ce n'est pas un formateur syntaxique complet.
pub fn reindent_range(
    text: &str,
    range: Range<usize>,
    tab_size: usize,
    insert_spaces: bool,
) -> String {
    let tab_size = tab_size.max(1);

    let unit = if insert_spaces {
        " ".repeat(tab_size)
    } else {
        "\t".to_string()
    };

    let mut output = String::new();
    let mut depth: usize = 0;
    let mut offset = 0;

    for line in text.split_inclusive('\n') {
        let content = line.trim_end_matches('\n');
        let trimmed = content.trim_start();

        let selected = offset < range.end && offset + content.chars().count() >= range.start;

        if selected && !trimmed.is_empty() {
            if trimmed.starts_with('}') || trimmed.starts_with(']') || trimmed.starts_with(')') {
                depth = depth.saturating_sub(1);
            }

            output.push_str(&unit.repeat(depth));
            output.push_str(trimmed);

            let opens = trimmed
                .chars()
                .filter(|c| matches!(c, '{' | '[' | '('))
                .count();

            let closes = trimmed
                .chars()
                .filter(|c| matches!(c, '}' | ']' | ')'))
                .count();

            depth = depth.saturating_add(opens).saturating_sub(closes);
        } else {
            output.push_str(content);
        }

        if line.ends_with('\n') {
            output.push('\n');
        }

        offset += line.chars().count();
    }

    output
}
