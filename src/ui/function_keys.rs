use super::helpers;
use crate::app::App;
use crate::theme::Palette;
use ratatui::{
    Frame,
    layout::Rect,
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::Paragraph,
};

/// The always-visible MC-style function-key bar. F2 is the existing rename
/// binding; the fixed function keys call the same actions as the bar labels.
pub(super) fn render_function_key_bar(
    frame: &mut Frame<'_>,
    area: Rect,
    app: &App,
    palette: Palette,
) {
    helpers::fill_area(frame, area, palette.chrome, palette.text);

    let commander = app.commander_enabled();
    let key = |text: &'static str| {
        Span::styled(
            format!(" {text} "),
            Style::default()
                .fg(palette.accent)
                .add_modifier(Modifier::BOLD),
        )
    };
    let label = |text: &'static str, enabled: bool| {
        Span::styled(
            text,
            Style::default().fg(if enabled { palette.text } else { palette.muted }),
        )
    };
    let sep = || Span::styled("│", Style::default().fg(palette.border));

    let line = Line::from(vec![
        key("F1"),
        label("2-pane", true),
        sep(),
        key("F2"),
        label("Rename", true),
        sep(),
        key("F3"),
        label("View", true),
        sep(),
        key("F4"),
        label("Edit", true),
        sep(),
        key("F5"),
        label("Copy", commander),
        sep(),
        key("F6"),
        label("Move", commander),
        sep(),
        key("F7"),
        label("New", true),
        sep(),
        key("F8"),
        label("Delete", true),
        sep(),
        key("F9"),
        label("Help", true),
        sep(),
        key("F10"),
        label("Quit", true),
    ]);
    frame.render_widget(Paragraph::new(line), area);
}
