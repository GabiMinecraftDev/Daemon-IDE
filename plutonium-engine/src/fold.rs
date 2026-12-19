//! Detection of foldable code regions (brackets or indentation based).

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

/// A foldable region. Folding hides the lines `start_line + 1 ..= last_hidden_line`;
/// `start_line` always stays visible.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FoldRegion {
    pub start_line: usize,
    pub last_hidden_line: usize,
}

struct Lexical {
    line_comment: Option<&'static str>,
    block_comment: bool,
    backtick: bool,
    triple_quotes: bool,
    rust_char_literals: bool,
}

fn is_indentation_language(extension: &str) -> bool {
    matches!(extension, "py" | "pyi" | "yml" | "yaml")
}

fn lexical_rules(extension: &str) -> Lexical {
    let hash_comment = matches!(
        extension,
        "py" | "pyi" | "sh" | "bash" | "zsh" | "toml" | "rb" | "ps1" | "conf" | "cfg" | "ini"
    );
    let json_like = matches!(extension, "json" | "jsonc");
    Lexical {
        line_comment: if hash_comment {
            Some("#")
        } else if json_like {
            None
        } else {
            Some("//")
        },
        block_comment: !hash_comment,
        backtick: matches!(extension, "js" | "jsx" | "ts" | "tsx" | "go" | "mjs" | "cjs"),
        triple_quotes: matches!(extension, "py" | "pyi"),
        rust_char_literals: extension == "rs",
    }
}

fn starts_with_at(chars: &[char], index: usize, pattern: &str) -> bool {
    pattern
        .chars()
        .enumerate()
        .all(|(offset, expected)| chars.get(index + offset) == Some(&expected))
}

/// Index just after the string literal opened at `index`, or `index + 1` when it
/// is not closed on the same line.
fn skip_string(chars: &[char], index: usize, quote: char) -> usize {
    let mut position = index + 1;
    while position < chars.len() {
        match chars[position] {
            '\\' => position += 2,
            character if character == quote => return position + 1,
            _ => position += 1,
        }
    }
    index + 1
}

fn rust_char_literal_end(chars: &[char], index: usize) -> Option<usize> {
    if chars.get(index + 1) == Some(&'\\') {
        (index + 3..index + 12)
            .find(|position| chars.get(*position) == Some(&'\''))
            .map(|position| position + 1)
    } else if chars.get(index + 2) == Some(&'\'') {
        Some(index + 3)
    } else {
        None
    }
}

fn bracket_regions(text: &str, rules: &Lexical) -> Vec<FoldRegion> {
    let mut best: BTreeMap<usize, usize> = BTreeMap::new();
    let mut stack: Vec<(usize, char)> = Vec::new();
    let mut in_block_comment = false;
    let mut in_backtick = false;
    let mut in_triple: Option<char> = None;

    for (line_index, line) in text.lines().enumerate() {
        let chars: Vec<char> = line.chars().collect();
        let mut index = 0;
        while index < chars.len() {
            let character = chars[index];
            if in_block_comment {
                if character == '*' && chars.get(index + 1) == Some(&'/') {
                    in_block_comment = false;
                    index += 2;
                } else {
                    index += 1;
                }
                continue;
            }
            if in_backtick {
                match character {
                    '\\' => index += 2,
                    '`' => {
                        in_backtick = false;
                        index += 1;
                    }
                    _ => index += 1,
                }
                continue;
            }
            if let Some(quote) = in_triple {
                if character == quote && starts_with_at(&chars, index, &quote.to_string().repeat(3))
                {
                    in_triple = None;
                    index += 3;
                } else {
                    index += 1;
                }
                continue;
            }
            if rules
                .line_comment
                .is_some_and(|marker| starts_with_at(&chars, index, marker))
            {
                break;
            }
            if rules.block_comment && character == '/' && chars.get(index + 1) == Some(&'*') {
                in_block_comment = true;
                index += 2;
                continue;
            }
            if rules.triple_quotes
                && (character == '"' || character == '\'')
                && starts_with_at(&chars, index, &character.to_string().repeat(3))
            {
                in_triple = Some(character);
                index += 3;
                continue;
            }

            match character {
                '"' => index = skip_string(&chars, index, '"'),
                '\'' => {
                    index = if rules.rust_char_literals {
                        rust_char_literal_end(&chars, index).unwrap_or(index + 1)
                    } else {
                        skip_string(&chars, index, '\'')
                    };
                }
                '`' if rules.backtick => {
                    in_backtick = true;
                    index += 1;
                }
                '(' | '[' | '{' => {
                    stack.push((line_index, character));
                    index += 1;
                }
                ')' | ']' | '}' => {
                    let expected = match character {
                        ')' => '(',
                        ']' => '[',
                        _ => '{',
                    };
                    let matching = stack.last().copied().filter(|(_, opener)| *opener == expected);
                    if let Some((start_line, _)) = matching {
                        stack.pop();
                        if line_index > start_line {
                            let first_visible = chars.iter().position(|c| !c.is_whitespace());
                            let last_hidden = if first_visible == Some(index) {
                                line_index - 1
                            } else {
                                line_index
                            };
                            if last_hidden > start_line {
                                let entry = best.entry(start_line).or_insert(last_hidden);
                                *entry = (*entry).max(last_hidden);
                            }
                        }
                    }
                    index += 1;
                }
                _ => index += 1,
            }
        }
    }

    best.into_iter()
        .map(|(start_line, last_hidden_line)| FoldRegion {
            start_line,
            last_hidden_line,
        })
        .collect()
}

fn indentation_regions(text: &str) -> Vec<FoldRegion> {
    let lines: Vec<(usize, bool)> = text
        .lines()
        .map(|line| {
            let blank = line.trim().is_empty();
            let indent = line
                .chars()
                .take_while(|c| c.is_whitespace())
                .map(|c| if c == '\t' { 4 } else { 1 })
                .sum();
            (indent, blank)
        })
        .collect();

    let mut regions = Vec::new();
    for (start, &(base, blank)) in lines.iter().enumerate() {
        if blank {
            continue;
        }
        let mut last = None;
        for (offset, &(indent, blank)) in lines[start + 1..].iter().enumerate() {
            if blank {
                continue;
            }
            if indent > base {
                last = Some(start + 1 + offset);
            } else {
                break;
            }
        }
        if let Some(last_hidden_line) = last {
            regions.push(FoldRegion {
                start_line: start,
                last_hidden_line,
            });
        }
    }
    regions
}

/// Foldable regions of `text`, sorted by start line (one region per line).
pub fn fold_regions(text: &str, extension: Option<&str>) -> Vec<FoldRegion> {
    let extension = extension.unwrap_or_default().to_ascii_lowercase();
    if is_indentation_language(&extension) {
        indentation_regions(text)
    } else {
        bracket_regions(text, &lexical_rules(&extension))
    }
}

/// The region starting at `line`, if any.
pub fn region_starting_at(regions: &[FoldRegion], line: usize) -> Option<FoldRegion> {
    regions
        .binary_search_by_key(&line, |region| region.start_line)
        .ok()
        .map(|index| regions[index])
}

/// Merged, sorted line ranges hidden by the folded start lines.
pub fn hidden_line_ranges(
    regions: &[FoldRegion],
    folded_lines: &BTreeSet<usize>,
) -> Vec<Range<usize>> {
    let mut ranges: Vec<Range<usize>> = folded_lines
        .iter()
        .filter_map(|line| region_starting_at(regions, *line))
        .map(|region| region.start_line + 1..region.last_hidden_line + 1)
        .collect();
    ranges.sort_by_key(|range| range.start);

    let mut merged: Vec<Range<usize>> = Vec::new();
    for range in ranges {
        match merged.last_mut() {
            Some(last) if range.start <= last.end => last.end = last.end.max(range.end),
            _ => merged.push(range),
        }
    }
    merged
}

/// Whether `line` belongs to one of the (sorted) hidden ranges.
pub fn is_line_hidden(hidden: &[Range<usize>], line: usize) -> bool {
    let index = hidden.partition_point(|range| range.end <= line);
    hidden.get(index).is_some_and(|range| range.start <= line)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn region(start: usize, end: usize) -> FoldRegion {
        FoldRegion {
            start_line: start,
            last_hidden_line: end,
        }
    }

    #[test]
    fn brace_blocks_keep_the_closing_line_visible() {
        let text = "fn main() {\n    let x = 1;\n    if x {\n        run();\n    }\n}\n";
        assert_eq!(
            fold_regions(text, Some("rs")),
            vec![region(0, 4), region(2, 3)]
        );
    }

    #[test]
    fn closers_that_share_a_line_with_code_are_hidden_too() {
        let text = "call(\n  a,\n  b);\nnext();";
        assert_eq!(fold_regions(text, Some("js")), vec![region(0, 2)]);
    }

    #[test]
    fn empty_blocks_and_one_line_blocks_are_not_foldable() {
        assert!(fold_regions("{\n}\n", Some("rs")).is_empty());
        assert!(fold_regions("fn a() { b() }\n", Some("rs")).is_empty());
    }

    #[test]
    fn brackets_in_strings_and_comments_are_ignored() {
        let text = "let s = \"{\";\n// }\n/* {\n*/\nlet c = '{';\nfn f<'a>() {\n    x\n}\n";
        assert_eq!(fold_regions(text, Some("rs")), vec![region(5, 6)]);
    }

    #[test]
    fn python_regions_follow_indentation() {
        let text = "def f():\n    a = 1\n\n    if a:\n        b()\n\nprint(f())\n";
        assert_eq!(
            fold_regions(text, Some("py")),
            vec![region(0, 4), region(3, 4)]
        );
    }

    #[test]
    fn python_docstring_brackets_are_ignored_by_bracket_scanner() {
        let rules = lexical_rules("py");
        let text = "x = \"\"\"\n{\n\"\"\"\nd = {\n  1: 2,\n}\n";
        assert_eq!(bracket_regions(text, &rules), vec![region(3, 4)]);
    }

    #[test]
    fn hidden_ranges_are_merged_and_queryable() {
        let regions = vec![region(0, 6), region(2, 4), region(8, 10)];
        let folded: BTreeSet<usize> = [0, 2, 8, 99].into_iter().collect();
        let hidden = hidden_line_ranges(&regions, &folded);

        assert_eq!(hidden, vec![1..7, 9..11]);
        assert!(!is_line_hidden(&hidden, 0));
        assert!(is_line_hidden(&hidden, 1));
        assert!(is_line_hidden(&hidden, 6));
        assert!(!is_line_hidden(&hidden, 7));
        assert!(!is_line_hidden(&hidden, 8));
        assert!(is_line_hidden(&hidden, 10));
        assert!(!is_line_hidden(&hidden, 11));
        assert_eq!(region_starting_at(&regions, 2), Some(region(2, 4)));
        assert_eq!(region_starting_at(&regions, 3), None);
    }
}
