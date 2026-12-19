pub fn matching_pair(text: &str, cursor: usize) -> Option<usize> {
    let chars: Vec<char> = text.chars().collect();

    if cursor > chars.len() {
        return None;
    }

    let pairs = [('(', ')'), ('[', ']'), ('{', '}')];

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

const BRACKETS: [(char, char); 3] = [('(', ')'), ('[', ']'), ('{', '}')];

/// Finds the bracket touching the cursor and its partner.
///
/// Both the character right after the cursor and the one right before it are
/// considered, openers and closers alike. Returns the two char indices.
pub fn find_bracket_match(text: &str, cursor: usize) -> Option<(usize, usize)> {
    let chars: Vec<char> = text.chars().collect();
    if cursor > chars.len() {
        return None;
    }

    let after = (cursor < chars.len()).then_some(cursor);
    let before = cursor.checked_sub(1);
    let is_opener = |index: usize| BRACKETS.iter().any(|(open, _)| *open == chars[index]);

    let candidates = [
        after.filter(|index| is_opener(*index)),
        before.filter(|index| !is_opener(*index)),
        before.filter(|index| is_opener(*index)),
        after.filter(|index| !is_opener(*index)),
    ];

    candidates
        .into_iter()
        .flatten()
        .find_map(|index| match_from(&chars, index).map(|other| (index, other)))
}

fn match_from(chars: &[char], index: usize) -> Option<usize> {
    let current = chars[index];
    if let Some(&(open, close)) = BRACKETS.iter().find(|(open, _)| *open == current) {
        let mut depth = 0usize;
        for (offset, ch) in chars[index..].iter().enumerate() {
            if *ch == open {
                depth += 1;
            } else if *ch == close {
                depth -= 1;
                if depth == 0 {
                    return Some(index + offset);
                }
            }
        }
    } else if let Some(&(open, close)) = BRACKETS.iter().find(|(_, close)| *close == current) {
        let mut depth = 0usize;
        for position in (0..=index).rev() {
            if chars[position] == close {
                depth += 1;
            } else if chars[position] == open {
                depth -= 1;
                if depth == 0 {
                    return Some(position);
                }
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_openers_and_closers_on_both_sides_of_the_cursor() {
        let text = "f(a[1], {b})";
        // cursor right before '('
        assert_eq!(find_bracket_match(text, 1), Some((1, 11)));
        // cursor right after ')'
        assert_eq!(find_bracket_match(text, 12), Some((11, 1)));
        // cursor right after '(' → opener before the cursor
        assert_eq!(find_bracket_match(text, 2), Some((1, 11)));
        // cursor between '}' and ')' → the bracket before the cursor wins
        assert_eq!(find_bracket_match(text, 11), Some((10, 8)));
        // nested
        assert_eq!(find_bracket_match(text, 3), Some((3, 5)));
        assert_eq!(find_bracket_match(text, 0), None);
    }

    #[test]
    fn unmatched_brackets_return_none() {
        assert_eq!(find_bracket_match("(()", 0), None);
        assert_eq!(find_bracket_match("())", 3), None);
    }
}
