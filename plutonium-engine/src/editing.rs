use crate::{completion_candidates, indentation, pairs, EditorBuffer, EditorConfig, EditorError};

pub fn apply_text_edit(
    buffer: &mut EditorBuffer,
    config: &EditorConfig,
    text: &str,
    index: usize,
    extension: Option<&str>,
) -> Result<usize, EditorError> {
    if text == "\t" {
        let (range, suggestions) = completion_candidates(buffer.text(), index, extension);
        if let Some(suggestion) = suggestions.first() {
            let cursor_advance = suggestion.chars().count() - (index.saturating_sub(range.start));
            buffer.apply_edit(range, suggestion)?;
            return Ok(cursor_advance);
        }

        let indentation = if config.insert_spaces {
            " ".repeat(config.tab_size.max(1))
        } else {
            "\t".to_owned()
        };
        buffer.insert_text(index, &indentation);
        return Ok(indentation.chars().count());
    }

    if text == "\n" && config.auto_indent {
        let base = indentation::indentation_for_newline(buffer.text(), index);
        let before: String = buffer.text().chars().take(index).collect();
        let line = before.rsplit('\n').next().unwrap_or_default();
        let opener = line.trim_end().chars().last();
        let closing = match opener {
            Some('{') => Some('}'),
            Some('[') => Some(']'),
            Some('(') => Some(')'),
            _ => None,
        };
        let unit = if config.insert_spaces {
            " ".repeat(config.tab_size.max(1))
        } else {
            "\t".to_owned()
        };
        let mut line_indentation = base.clone();
        if closing.is_some() {
            line_indentation.push_str(&unit);
        }

        let suffix: String = buffer.text().chars().skip(index).collect();
        let line_suffix = suffix.lines().next().unwrap_or(&suffix);
        if let Some(closing) = closing {
            if line_suffix
                .trim_start()
                .strip_prefix(closing)
                .is_some_and(|rest| rest.trim().is_empty())
            {
                let cursor_advance = 1 + line_indentation.chars().count();
                let insertion = format!("\n{line_indentation}\n{base}");
                buffer.insert_text(index, &insertion);
                return Ok(cursor_advance);
            }
        }

        let insertion = format!("\n{line_indentation}");
        buffer.insert_text(index, &insertion);
        return Ok(insertion.chars().count());
    }

    if text.chars().count() == 1 {
        let character = text.chars().next().unwrap_or_default();
        let enabled = match character {
            '(' | '[' | '{' => config.auto_close_brackets,
            '"' | '\'' => config.auto_close_quotes,
            ')' | ']' | '}' => config.auto_close_brackets,
            _ => false,
        };
        if enabled
            && matches!(character, ')' | ']' | '}' | '"' | '\'')
            && buffer.text().chars().nth(index) == Some(character)
        {
            return Ok(1);
        }

        if matches!(character, '(' | '[' | '{' | '"' | '\'')
            && pairs::should_insert_pair(buffer.text(), index, character)
        {
            let closing = match character {
                '(' => ')',
                '[' => ']',
                '{' => '}',
                '"' | '\'' => character,
                _ => unreachable!(),
            };
            buffer.insert_text(index, &format!("{character}{closing}"));
            return Ok(1);
        }
    }

    buffer.insert_text(index, text);
    Ok(text.chars().count())
}
