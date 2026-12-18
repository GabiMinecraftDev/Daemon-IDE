pub fn matching_pair(text: &str, cursor: usize) -> Option<usize> {
    let chars: Vec<char> = text.chars().collect();

    if cursor > chars.len() {
        return None;
    }

    let pairs = [('(', ')'), ('[', ']'), ('{', '}')];

    // Recherche depuis une ouverture.
    if cursor < chars.len() {
        if let Some(&(open, close)) = pairs.iter().find(|&&(open, _)| chars[cursor] == open) {
            let mut depth = 0;

            for (index, ch) in chars.iter().enumerate().skip(cursor) {
                if *ch == open {
                    depth += 1;
                }

                if *ch == close {
                    depth -= 1;

                    if depth == 0 {
                        return Some(index);
                    }
                }
            }
        }
    }

    // Recherche depuis une fermeture.
    if cursor > 0 {
        if let Some(&(open, close)) = pairs.iter().find(|&&(_, close)| chars[cursor - 1] == close) {
            let mut depth = 0;

            for index in (0..cursor).rev() {
                if chars[index] == close {
                    depth += 1;
                }

                if chars[index] == open {
                    depth -= 1;

                    if depth == 0 {
                        return Some(index);
                    }
                }
            }
        }
    }

    None
}

pub fn should_insert_pair(text: &str, cursor: usize, character: char) -> bool {
    let chars: Vec<char> = text.chars().collect();

    if cursor > chars.len() {
        return false;
    }

    let next = chars.get(cursor).copied();

    match character {
        '(' => next != Some(')'),
        '[' => next != Some(']'),
        '{' => next != Some('}'),
        '"' | '\'' => next != Some(character),
        _ => false,
    }
}
