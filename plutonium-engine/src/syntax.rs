use std::borrow::Cow;
use std::path::Path;

use syntect::easy::ScopeRegionIterator;
use syntect::highlighting::{Color, Highlighter, ThemeSet};
use syntect::parsing::{ParseState, Scope, ScopeStack, SyntaxReference, SyntaxSet};
use syntect::util::LinesWithEndings;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HighlightSegment {
    pub start: usize,
    pub end: usize,
    pub text: String,
    pub foreground: [u8; 3],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HighlightSpan {
    pub start: usize,
    pub end: usize,
    pub foreground: [u8; 3],
}

pub struct SyntaxEngine {
    syntaxes: SyntaxSet,
    themes: ThemeSet,
    theme_name: String,
}

impl Default for SyntaxEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl SyntaxEngine {
    pub fn new() -> Self {
        let syntaxes = two_face::syntax::extra_newlines();
        let themes = ThemeSet::load_defaults();

        let theme_name = if themes.themes.contains_key("base16-ocean.dark") {
            "base16-ocean.dark".to_string()
        } else {
            themes.themes.keys().next().cloned().unwrap_or_default()
        };

        Self {
            syntaxes,
            themes,
            theme_name,
        }
    }

    pub fn set_theme(&mut self, name: &str) -> bool {
        if self.themes.themes.contains_key(name) {
            self.theme_name = name.to_string();
            true
        } else {
            false
        }
    }

    pub fn theme_names(&self) -> Vec<String> {
        self.themes.themes.keys().cloned().collect()
    }

    pub fn language_names(&self) -> Vec<String> {
        self.syntaxes
            .syntaxes()
            .iter()
            .map(|syntax| syntax.name.clone())
            .collect()
    }

    pub fn language_for_path(&self, path: &Path) -> Option<String> {
        self.language_for_path_and_text(path, "")
    }

    pub fn language_for_path_and_text(&self, path: &Path, text: &str) -> Option<String> {
        let syntax = self.syntax_for_path(path, text);

        Some(syntax.name.clone())
    }

    fn syntax_for_path<'a>(&'a self, path: &Path, text: &str) -> &'a SyntaxReference {
        let file_name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("");
        let file_name = lowercase_if_needed(file_name);
        let extension = path
            .extension()
            .and_then(|extension| extension.to_str())
            .unwrap_or("");
        let extension = lowercase_if_needed(extension);
        let syntax = self
            .syntaxes
            .find_syntax_by_extension(file_name.as_ref())
            .or_else(|| self.syntaxes.find_syntax_by_extension(extension.as_ref()))
            .or_else(|| {
                text.lines()
                    .next()
                    .and_then(|first_line| self.syntaxes.find_syntax_by_first_line(first_line))
            });

        syntax.unwrap_or_else(|| self.syntaxes.find_syntax_plain_text())
    }

    fn find_language(&self, language: &str) -> Option<&SyntaxReference> {
        self.syntaxes
            .find_syntax_by_name(language)
            .or_else(|| self.syntaxes.find_syntax_by_extension(language))
    }

    pub fn highlight_line(
        &self,
        full_text: &str,
        line_index: usize,
        language: &str,
    ) -> Option<Vec<HighlightSegment>> {
        let syntax = self.find_language(language)?;
        let line = LinesWithEndings::from(full_text).nth(line_index)?;

        self.highlight(full_text, syntax, line_index.saturating_add(1))?
            .into_iter()
            .nth(line_index)
            .map(|spans| materialize_line(line, spans))
    }

    pub fn highlight_all(
        &self,
        full_text: &str,
        language: &str,
    ) -> Option<Vec<Vec<HighlightSegment>>> {
        let syntax = self.find_language(language)?;

        self.highlight(full_text, syntax, usize::MAX)
            .map(|highlighted| materialize_segments(full_text, highlighted))
    }

    pub fn highlight_all_for_path(
        &self,
        full_text: &str,
        path: Option<&Path>,
    ) -> Option<Vec<Vec<HighlightSegment>>> {
        let syntax = path.map_or_else(
            || {
                full_text
                    .lines()
                    .next()
                    .and_then(|first_line| self.syntaxes.find_syntax_by_first_line(first_line))
                    .unwrap_or_else(|| self.syntaxes.find_syntax_plain_text())
            },
            |path| self.syntax_for_path(path, full_text),
        );

        self.highlight(full_text, syntax, usize::MAX)
            .map(|highlighted| materialize_segments(full_text, highlighted))
    }

    pub fn highlight_spans_for_path(
        &self,
        full_text: &str,
        path: Option<&Path>,
    ) -> Option<Vec<Vec<HighlightSpan>>> {
        let syntax = path.map_or_else(
            || {
                full_text
                    .lines()
                    .next()
                    .and_then(|first_line| self.syntaxes.find_syntax_by_first_line(first_line))
                    .unwrap_or_else(|| self.syntaxes.find_syntax_plain_text())
            },
            |path| self.syntax_for_path(path, full_text),
        );

        self.highlight(full_text, syntax, usize::MAX)
    }

    fn highlight(
        &self,
        full_text: &str,
        syntax: &SyntaxReference,
        max_lines: usize,
    ) -> Option<Vec<Vec<HighlightSpan>>> {
        let theme = self.themes.themes.get(&self.theme_name)?;
        let highlighter = Highlighter::new(theme);
        let default_color = highlighter.get_default().foreground;
        let keyword_color = keyword_color(&highlighter, default_color);
        let keyword_scopes = keyword_scopes();

        let mut parser = ParseState::new(syntax);
        let mut stack = ScopeStack::new();
        let mut output = Vec::new();

        for line in LinesWithEndings::from(full_text).take(max_lines) {
            let ops = parser.parse_line(line, &self.syntaxes).ok()?;
            let mut segments = Vec::new();
            let mut offset = 0;

            for (token, op) in ScopeRegionIterator::new(&ops, line) {
                stack.apply(op).ok()?;
                if token.is_empty() {
                    continue;
                }

                let mut color = highlighter.style_for_stack(stack.as_slice()).foreground;
                if color == default_color && is_keyword(stack.as_slice(), token, &keyword_scopes) {
                    color = keyword_color;
                }

                let start = offset;
                offset += token.len();
                segments.push(HighlightSpan {
                    start,
                    end: offset,
                    foreground: [color.r, color.g, color.b],
                });
            }

            output.push(segments);
        }

        Some(output)
    }
}

fn materialize_segments(
    full_text: &str,
    highlighted: Vec<Vec<HighlightSpan>>,
) -> Vec<Vec<HighlightSegment>> {
    LinesWithEndings::from(full_text)
        .zip(highlighted)
        .map(|(line, spans)| materialize_line(line, spans))
        .collect()
}

fn materialize_line(line: &str, spans: Vec<HighlightSpan>) -> Vec<HighlightSegment> {
    spans
        .into_iter()
        .map(|span| HighlightSegment {
            start: span.start,
            end: span.end,
            text: line[span.start..span.end].to_owned(),
            foreground: span.foreground,
        })
        .collect()
}

fn keyword_scopes() -> [Scope; 5] {
    [
        "keyword.operator",
        "keyword",
        "storage",
        "constant.language",
        "variable.language",
    ]
    .map(|name| Scope::new(name).expect("scope constant valide"))
}

fn is_keyword(stack: &[Scope], token: &str, scopes: &[Scope; 5]) -> bool {
    let Some(scope) = stack
        .iter()
        .rev()
        .find(|scope| scopes.iter().any(|prefix| prefix.is_prefix_of(**scope)))
    else {
        return false;
    };

    !scopes[0].is_prefix_of(*scope) || token.trim_start().starts_with(char::is_alphabetic)
}

fn keyword_color(highlighter: &Highlighter<'_>, default_color: Color) -> Color {
    ["keyword.control", "keyword", "storage.type"]
        .into_iter()
        .filter_map(|name| Scope::new(name).ok())
        .map(|scope| highlighter.style_for_stack(&[scope]).foreground)
        .find(|color| *color != default_color)
        .unwrap_or(Color {
            r: 180,
            g: 142,
            b: 173,
            a: 255,
        })
}

fn lowercase_if_needed(value: &str) -> Cow<'_, str> {
    if value.bytes().any(|byte| byte.is_ascii_uppercase()) {
        Cow::Owned(value.to_ascii_lowercase())
    } else {
        Cow::Borrowed(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_language_from_path_without_reading_file() {
        let engine = SyntaxEngine::new();

        assert_eq!(
            engine.language_for_path_and_text(Path::new("source.py"), ""),
            Some("Python".to_owned())
        );
    }

    #[test]
    fn detects_language_from_case_insensitive_extensions() {
        let engine = SyntaxEngine::new();

        assert_eq!(
            engine.language_for_path(Path::new("SOURCE.RS")),
            Some("Rust".to_owned())
        );
    }

    #[test]
    fn detects_language_from_shebang_for_unknown_extension() {
        let engine = SyntaxEngine::new();

        assert_eq!(
            engine.language_for_path_and_text(
                Path::new("script.custom"),
                "#!/usr/bin/env python\nprint('hello')"
            ),
            Some("Python".to_owned())
        );
    }

    #[test]
    fn highlights_unknown_file_as_plain_text_using_the_same_pipeline() {
        let engine = SyntaxEngine::new();
        let text = "unrecognized content\nsecond line";
        let highlighted = engine
            .highlight_all_for_path(text, Some(Path::new("file.unknown")))
            .expect("plain text fallback should still be highlighted");

        assert_eq!(highlighted.len(), 2);
        assert_eq!(
            highlighted
                .iter()
                .flatten()
                .map(|segment| segment.text.as_str())
                .collect::<String>(),
            text
        );
    }

    #[test]
    fn highlight_spans_reconstruct_unicode_source_without_token_strings() {
        let engine = SyntaxEngine::new();
        let text = "fn main() {\n    let crab = \"🦀\";\n}\n";
        let highlighted = engine
            .highlight_spans_for_path(text, Some(Path::new("source.rs")))
            .expect("Rust syntax should be highlighted");
        let reconstructed: String = LinesWithEndings::from(text)
            .zip(highlighted)
            .flat_map(|(line, spans)| {
                spans
                    .into_iter()
                    .map(move |span| &line[span.start..span.end])
            })
            .collect();

        assert_eq!(reconstructed, text);
    }

    #[test]
    fn syntect_assigns_keyword_scope_colors_for_recognized_languages() {
        let engine = SyntaxEngine::new();
        let highlighted = engine
            .highlight_all_for_path("fn main() {}", Some(Path::new("source.rs")))
            .expect("Rust syntax should be highlighted");
        let segments: Vec<_> = highlighted.into_iter().flatten().collect();
        let keyword = segments
            .iter()
            .find(|segment| segment.text == "fn")
            .expect("Rust keyword should have its own syntax segment");
        let identifier = segments
            .iter()
            .find(|segment| segment.text.contains("main"))
            .expect("function identifier should be present");

        assert_ne!(keyword.foreground, identifier.foreground);
    }

    #[test]
    fn recognizes_languages_missing_from_syntect_defaults() {
        let engine = SyntaxEngine::new();

        for name in ["a.ts", "a.tsx", "a.toml", "a.kt", "Dockerfile"] {
            assert_ne!(
                engine.language_for_path(Path::new(name)),
                Some("Plain Text".to_owned()),
                "{name}"
            );
        }
    }
}
