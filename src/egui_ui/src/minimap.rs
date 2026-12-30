use crate::theme;
use egui::{Color32, CornerRadius, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};
use plutonium_engine::{HighlightSegment, HighlightSpan};

pub const MINIMAP_WIDTH: f32 = 96.0;
const MAX_COLUMNS: usize = 120;
const COLUMN_WIDTH: f32 = 0.7;
const PADDING: f32 = 6.0;

pub type MinimapLine = Vec<(u16, u16, Color32)>;

pub fn lines_from_highlight(highlighted: &[Vec<HighlightSegment>]) -> Vec<MinimapLine> {
    highlighted
        .iter()
        .map(|segments| {
            line_from_segments(
                segments
                    .iter()
                    .map(|segment| (segment.text.as_str(), segment.foreground)),
            )
        })
        .collect()
}

pub fn lines_from_highlight_spans(
    text: &str,
    highlighted: &[Vec<HighlightSpan>],
) -> Vec<MinimapLine> {
    text.split_inclusive('\n')
        .zip(highlighted)
        .map(|(line, spans)| {
            line_from_segments(
                spans
                    .iter()
                    .map(|span| (&line[span.start..span.end], span.foreground)),
            )
        })
        .collect()
}

fn line_from_segments<'a>(segments: impl IntoIterator<Item = (&'a str, [u8; 3])>) -> MinimapLine {
    let mut runs: MinimapLine = Vec::new();
    let mut column = 0usize;
    for (text, foreground) in segments {
        let color = Color32::from_rgb(foreground[0], foreground[1], foreground[2]);
        let mut run_start: Option<usize> = None;
        for character in text.chars() {
            if column >= MAX_COLUMNS {
                break;
            }
            if character.is_whitespace() {
                if let Some(start) = run_start.take() {
                    runs.push((start as u16, (column - start) as u16, color));
                }
            } else if run_start.is_none() {
                run_start = Some(column);
            }
            column += if character == '\t' { 4 } else { 1 };
        }
        if let Some(start) = run_start.take() {
            runs.push((
                start as u16,
                (column.min(MAX_COLUMNS) - start) as u16,
                color,
            ));
        }
    }
    runs
}

pub struct MinimapView {
    pub scroll_offset: f32,
    pub viewport_height: f32,
    pub content_height: f32,
    pub active_line: Option<usize>,
}

pub fn show(
    ui: &mut Ui,
    size: Vec2,
    lines: Option<&[MinimapLine]>,
    total_lines: usize,
    view: &MinimapView,
) -> Option<f32> {
    let (rect, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, CornerRadius::ZERO, theme::panel());
    painter.line_segment(
        [rect.left_top(), rect.left_bottom()],
        Stroke::new(1.0, theme::border_soft()),
    );

    let total_lines = total_lines.max(1);
    let line_height = (rect.height() / total_lines as f32).clamp(0.02, 2.0);
    let drawn_height = line_height * total_lines as f32;
    let step = (1.0 / line_height).ceil().max(1.0) as usize;
    let run_height = (line_height * step as f32).clamp(1.0, 2.0);

    if let Some(lines) = lines {
        for (index, runs) in lines.iter().enumerate().step_by(step) {
            let y = rect.top() + index as f32 * line_height;
            for (start, length, color) in runs {
                let x = rect.left() + PADDING + f32::from(*start) * COLUMN_WIDTH;
                let width = (f32::from(*length) * COLUMN_WIDTH).max(1.0);
                painter.rect_filled(
                    Rect::from_min_size(pos2(x, y), vec2(width, run_height)),
                    CornerRadius::ZERO,
                    color.gamma_multiply(0.7),
                );
            }
        }
    }

    if let Some(line) = view.active_line {
        let y = rect.top() + line as f32 * line_height;
        painter.rect_filled(
            Rect::from_min_size(
                pos2(rect.left(), y),
                vec2(rect.width(), run_height.max(2.0)),
            ),
            CornerRadius::ZERO,
            theme::accent().gamma_multiply(0.45),
        );
    }

    if view.content_height > 1.0 {
        let scale = drawn_height / view.content_height;
        let top = rect.top() + view.scroll_offset * scale;
        let height = (view.viewport_height * scale).max(14.0);
        let slider = Rect::from_min_max(
            pos2(rect.left() + 1.0, top.min(rect.bottom() - 14.0)),
            pos2(rect.right(), (top + height).min(rect.bottom())),
        );
        let hovered = response.hovered() || response.dragged();
        painter.rect(
            slider,
            CornerRadius::ZERO,
            Color32::from_white_alpha(if hovered { 26 } else { 16 }),
            Stroke::new(1.0, Color32::from_white_alpha(24)),
            StrokeKind::Inside,
        );
    }

    if (response.clicked() || response.dragged())
        && let Some(pointer) = response.interact_pointer_pos()
        && view.content_height > 1.0
        && drawn_height > 0.0
    {
        let ratio = ((pointer.y - rect.top()) / drawn_height).clamp(0.0, 1.0);
        let target = ratio * view.content_height - view.viewport_height / 2.0;
        let max_offset = (view.content_height - view.viewport_height).max(0.0);
        return Some(target.clamp(0.0, max_offset));
    }
    let _: Option<Pos2> = None;
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn segment(text: &str, color: [u8; 3]) -> HighlightSegment {
        HighlightSegment {
            start: 0,
            end: text.len(),
            text: text.to_owned(),
            foreground: color,
        }
    }

    #[test]
    fn runs_skip_whitespace_and_keep_columns() {
        let lines = lines_from_highlight(&[vec![
            segment("    fn ", [1, 2, 3]),
            segment("main() {\n", [4, 5, 6]),
        ]]);
        let runs = &lines[0];
        assert_eq!(runs[0], (4, 2, Color32::from_rgb(1, 2, 3)));
        assert_eq!(runs[1], (7, 6, Color32::from_rgb(4, 5, 6)));
        assert_eq!(runs[2], (14, 1, Color32::from_rgb(4, 5, 6)));
    }

    #[test]
    fn span_based_minimap_matches_owned_highlight_segments() {
        let text = "    fn main() {\n\tlet crab = \"🦀\";\n}";
        let syntax = plutonium_engine::SyntaxEngine::new();
        let path = std::path::Path::new("source.rs");
        let spans = syntax
            .highlight_spans_for_path(text, Some(path))
            .expect("Rust syntax should be highlighted");
        let segments = syntax
            .highlight_all_for_path(text, Some(path))
            .expect("Rust syntax should be highlighted");

        assert_eq!(
            lines_from_highlight_spans(text, &spans),
            lines_from_highlight(&segments)
        );
    }

    #[test]
    fn very_long_lines_are_truncated() {
        let long = "x".repeat(500);
        let lines = lines_from_highlight(&[vec![segment(&long, [9, 9, 9])]]);
        assert_eq!(
            lines[0],
            vec![(0, MAX_COLUMNS as u16, Color32::from_rgb(9, 9, 9))]
        );
    }
}
