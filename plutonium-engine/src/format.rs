//! Automatic document formatting.
//!
//! * JSON is pretty-printed (key order preserved).
//! * Rust goes through `rustfmt` when it is installed.
//! * Brace based languages are re-indented with a string/comment aware scanner.
//! * Every language gets trailing whitespace removed and a final newline.

use std::io::Write;
use std::process::{Command, Stdio};

use crate::EditorConfig;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormatError(pub String);

impl std::fmt::Display for FormatError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for FormatError {}

fn is_brace_language(extension: &str) -> bool {
    matches!(
        extension,
        "rs" | "c"
            | "h"
            | "cc"
            | "cpp"
            | "cxx"
            | "hpp"
            | "cs"
            | "java"
            | "js"
            | "jsx"
            | "mjs"
            | "cjs"
            | "ts"
            | "tsx"
            | "go"
            | "css"
            | "scss"
            | "less"
            | "php"
            | "swift"
            | "kt"
            | "kts"
            | "dart"
            | "scala"
            | "glsl"
            | "wgsl"
    )
}

/// Formats `text`. `extension` selects the strategy; the result always ends
/// with a single newline when the input is not empty.
pub fn format_text(
    text: &str,
    extension: Option<&str>,
    config: &EditorConfig,
) -> Result<String, FormatError> {
    let extension = extension.unwrap_or_default().to_ascii_lowercase();

    let formatted = match extension.as_str() {
        "json" => format_json(text, config)?,
        "rs" => match run_rustfmt(text) {
            Some(formatted) => formatted,
            None => reindent_braces(text, config, &extension),
        },
        extension if is_brace_language(extension) => reindent_braces(text, config, extension),
        _ => text.to_owned(),
    };

    Ok(clean_whitespace(&formatted))
}

fn format_json(text: &str, config: &EditorConfig) -> Result<String, FormatError> {
    let value: serde_json::Value = serde_json::from_str(text)
        .map_err(|error| FormatError(format!("Invalid JSON: {error}")))?;
    let indent: Vec<u8> = if config.insert_spaces {
        b" ".repeat(config.tab_size.max(1))
    } else {
        b"\t".to_vec()
    };
    let formatter = serde_json::ser::PrettyFormatter::with_indent(&indent);
    let mut output = Vec::new();
    let mut serializer = serde_json::Serializer::with_formatter(&mut output, formatter);
    serde::Serialize::serialize(&value, &mut serializer)
        .map_err(|error| FormatError(error.to_string()))?;
    String::from_utf8(output).map_err(|error| FormatError(error.to_string()))
}

fn run_rustfmt(text: &str) -> Option<String> {
    let mut child = Command::new("rustfmt")
        .args(["--edition", "2021", "--emit", "stdout"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut stdin = child.stdin.take()?;
    let input = text.to_owned();
    let writer = std::thread::spawn(move || {
        let _ = stdin.write_all(input.as_bytes());
    });
    let output = child.wait_with_output().ok()?;
    let _ = writer.join();
    if !output.status.success() {
        return None;
    }
    String::from_utf8(output.stdout).ok()
}

/// Removes trailing whitespace, normalizes the end of the file and keeps at
/// most one blank line in a row at the very end.
fn clean_whitespace(text: &str) -> String {
    if text.trim().is_empty() {
        return String::new();
    }
    let newline = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut cleaned: Vec<&str> = text
        .split('\n')
        .map(|line| line.trim_end_matches(['\r', ' ', '\t']))
        .collect();
    while cleaned.last().is_some_and(|line| line.is_empty()) {
        cleaned.pop();
    }
    let mut output = cleaned.join(newline);
    output.push_str(newline);
    output
}

/// Lexical state carried from one line to the next while scanning.
#[derive(Default)]
struct ScanState {
    in_block_comment: bool,
    in_backtick: bool,
    in_raw_string: Option<usize>,
}

struct LineScan {
    opens: usize,
    closes: usize,
    leading_closers: usize,
    starts_in_literal: bool,
}

fn scan_line(line: &str, state: &mut ScanState, extension: &str) -> LineScan {
    let chars: Vec<char> = line.chars().collect();
    let starts_in_literal =
        state.in_block_comment || state.in_backtick || state.in_raw_string.is_some();
    let rust = extension == "rs";
    let hash_comments = false;
    let backtick = matches!(extension, "js" | "jsx" | "mjs" | "cjs" | "ts" | "tsx" | "go");

    let mut opens = 0;
    let mut closes = 0;
    let mut leading_closers = 0;
    let mut seen_code = false;
    let mut index = 0;

    while index < chars.len() {
        let character = chars[index];

        if state.in_block_comment {
            if character == '*' && chars.get(index + 1) == Some(&'/') {
                state.in_block_comment = false;
                index += 2;
            } else {
                index += 1;
            }
            continue;
        }
        if state.in_backtick {
            match character {
                '\\' => index += 2,
                '`' => {
                    state.in_backtick = false;
                    index += 1;
                }
                _ => index += 1,
            }
            continue;
        }
        if let Some(hashes) = state.in_raw_string {
            if character == '"'
                && chars[index + 1..].iter().take(hashes).filter(|c| **c == '#').count() == hashes
            {
                state.in_raw_string = None;
                index += 1 + hashes;
            } else {
                index += 1;
            }
            continue;
        }

        if character == '/' && chars.get(index + 1) == Some(&'/') && !hash_comments {
            break;
        }
        if character == '/' && chars.get(index + 1) == Some(&'*') {
            state.in_block_comment = true;
            seen_code = true;
            index += 2;
            continue;
        }
        if rust && character == 'r' && !chars.get(index.wrapping_sub(1)).is_some_and(|c| c.is_alphanumeric() || *c == '_') {
            let hashes = chars[index + 1..].iter().take_while(|c| **c == '#').count();
            if chars.get(index + 1 + hashes) == Some(&'"') {
                state.in_raw_string = Some(hashes);
                seen_code = true;
                index += 2 + hashes;
                continue;
            }
        }

        match character {
            '"' => {
                seen_code = true;
                let mut position = index + 1;
                let mut closed = false;
                while position < chars.len() {
                    match chars[position] {
                        '\\' => position += 2,
                        '"' => {
                            closed = true;
                            position += 1;
                            break;
                        }
                        _ => position += 1,
                    }
                }
                index = if closed { position } else { chars.len() };
            }
            '\'' => {
                seen_code = true;
                let literal_end = if rust {
                    if chars.get(index + 1) == Some(&'\\') {
                        (index + 3..index + 12)
                            .find(|p| chars.get(*p) == Some(&'\''))
                            .map(|p| p + 1)
                    } else if chars.get(index + 2) == Some(&'\'') {
                        Some(index + 3)
                    } else {
                        None
                    }
                } else {
                    let mut position = index + 1;
                    let mut end = None;
                    while position < chars.len() {
                        match chars[position] {
                            '\\' => position += 2,
                            '\'' => {
                                end = Some(position + 1);
                                break;
                            }
                            _ => position += 1,
                        }
                    }
                    end
                };
                index = literal_end.unwrap_or(index + 1);
            }
            '`' if backtick => {
                seen_code = true;
                state.in_backtick = true;
                index += 1;
            }
            '(' | '[' | '{' => {
                seen_code = true;
                opens += 1;
                index += 1;
            }
            ')' | ']' | '}' => {
                if !seen_code {
                    leading_closers += 1;
                }
                closes += 1;
                index += 1;
            }
            character => {
                if !character.is_whitespace() {
                    seen_code = true;
                }
                index += 1;
            }
        }
    }

    LineScan {
        opens,
        closes,
        leading_closers,
        starts_in_literal,
    }
}

/// Re-indents brace based code. Lines that start inside a block comment,
/// a template literal or a raw string are left untouched.
fn reindent_braces(text: &str, config: &EditorConfig, extension: &str) -> String {
    let unit = if config.insert_spaces {
        " ".repeat(config.tab_size.max(1))
    } else {
        "\t".to_owned()
    };

    let mut state = ScanState::default();
    let mut depth: usize = 0;
    let mut output = String::with_capacity(text.len());

    for (index, raw_line) in text.split('\n').enumerate() {
        if index > 0 {
            output.push('\n');
        }
        let (line, carriage_return) = match raw_line.strip_suffix('\r') {
            Some(line) => (line, "\r"),
            None => (raw_line, ""),
        };
        let trimmed = line.trim();
        let scan = scan_line(trimmed, &mut state, extension);

        if scan.starts_in_literal {
            output.push_str(line);
        } else if trimmed.is_empty() {
            // blank line: handled by whitespace cleanup
        } else {
            let line_depth = depth.saturating_sub(scan.leading_closers);
            output.push_str(&unit.repeat(line_depth));
            output.push_str(trimmed);
        }
        output.push_str(carriage_return);

        depth = (depth + scan.opens).saturating_sub(scan.closes);
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config() -> EditorConfig {
        EditorConfig::default()
    }

    #[test]
    fn json_is_pretty_printed_without_reordering_keys() {
        let formatted = format_text(r#"{"b":1,"a":[1,2],"c":{"x":null}}"#, Some("json"), &config())
            .unwrap();
        assert_eq!(
            formatted,
            "{\n    \"b\": 1,\n    \"a\": [\n        1,\n        2\n    ],\n    \"c\": {\n        \"x\": null\n    }\n}\n"
        );
        assert!(format_text("{oops", Some("json"), &config()).is_err());
    }

    #[test]
    fn braces_are_reindented_ignoring_strings_and_comments() {
        let source = "fn main() {\nlet a = \"{\";\n  if a {\n// }\nrun(1,\n2);\n   }\n}\n";
        let expected = "fn main() {\n    let a = \"{\";\n    if a {\n        // }\n        run(1,\n            2);\n    }\n}\n";
        assert_eq!(
            reindent_braces(source, &config(), "js"),
            expected.replace("run(1,\n            2);", "run(1,\n            2);")
        );
    }

    #[test]
    fn else_branches_keep_their_depth() {
        let source = "if (a) {\nb();\n} else {\nc();\n}\n";
        let expected = "if (a) {\n    b();\n} else {\n    c();\n}\n";
        assert_eq!(reindent_braces(source, &config(), "js"), expected);
    }

    #[test]
    fn block_comment_bodies_are_not_touched() {
        let source = "fn a() {\n/*\n   keep { me\n*/\nb();\n}\n";
        let expected = "fn a() {\n    /*\n   keep { me\n*/\n    b();\n}\n";
        assert_eq!(reindent_braces(source, &config(), "c"), expected);
    }

    #[test]
    fn indentation_languages_only_get_whitespace_cleanup() {
        let formatted = format_text("def f():  \n    return 1\n\n\n", Some("py"), &config()).unwrap();
        assert_eq!(formatted, "def f():\n    return 1\n");
        assert_eq!(format_text("  \n", Some("py"), &config()).unwrap(), "");
        assert_eq!(
            format_text("a \r\nb\r\n", Some("txt"), &config()).unwrap(),
            "a\r\nb\r\n"
        );
    }

    #[test]
    fn tabs_are_used_when_spaces_are_disabled() {
        let tabs = EditorConfig {
            insert_spaces: false,
            ..EditorConfig::default()
        };
        assert_eq!(
            reindent_braces("a {\nb\n}\n", &tabs, "js"),
            "a {\n\tb\n}\n"
        );
    }
}
