use super::helpers;
use super::scrollbars::{
    ScrollbarContext, ScrollbarSpec, render_browser_scrollbar, split_scrollbar_area,
};
use crate::app::{App, EntryHit, ScreenRegions, ScrollbarTarget, ViewMetrics};
use crate::file_browser::FileBrowserState;
use crate::file_browser::ViewMode;
use crate::file_operations::ClipOp;
use crate::filesystem::{
    Entry, format_size, format_size_parts, format_time_ago, sanitize_terminal_text,
    symlink_target_display_label,
};
use crate::theme::{self, Palette};
use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Paragraph},
};

pub(super) fn render_file_browser_pane(
    frame: &mut Frame<'_>,
    area: Rect,
    app: &App,
    state: &mut ScreenRegions,
    palette: Palette,
) {
    render_file_browser_pane_for(frame, area, app, &app.file_browser, state, palette, true);
}

pub(super) fn render_file_browser_pane_for(
    frame: &mut Frame<'_>,
    area: Rect,
    app: &App,
    browser: &FileBrowserState,
    state: &mut ScreenRegions,
    palette: Palette,
    active: bool,
) {
    state.entries_panel = Some(area);
    let path_text = helpers::stable_path_label(
        &browser.cwd,
        area.width.saturating_sub(10) as usize,
    );
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .style(Style::default().bg(palette.panel_alt).fg(palette.text))
        .border_style(Style::default().fg(if active {
            palette.accent
        } else {
            palette.border
        }));
    frame.render_widget(&block, area);
    helpers::render_panel_title(
        frame,
        area,
        Line::from(vec![
            Span::styled(
                " 󰉖 ",
                Style::default()
                    .fg(palette.accent)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                path_text,
                Style::default()
                    .fg(palette.accent_text)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw(" "),
        ]),
    );
    let inner = block.inner(area);
    helpers::fill_area(frame, inner, palette.panel_alt, palette.text);

    if browser.view_mode == ViewMode::Grid && !browser.tree_view {
        render_grid_view(frame, inner, app, browser, state, palette);
    } else {
        render_list_view(frame, inner, app, browser, state, palette);
    }
}

fn entry_detail(app: &App, entry: &Entry) -> Option<String> {
    if let Some(target) = symlink_target_detail(entry) {
        Some(target)
    } else if entry.is_dir() {
        app.directory_item_count_label(entry)
    } else {
        Some(format_size(entry.size))
    }
}

fn entry_modified(entry: &Entry) -> String {
    entry
        .modified
        .map(format_time_ago)
        .unwrap_or_else(|| "unknown".to_string())
}

fn directory_secondary(app: &App, entry: &Entry) -> String {
    if let Some(target) = symlink_target_detail(entry) {
        let mut parts = vec![target];
        if !entry.is_broken_symlink()
            && let Some(count) = app.directory_item_count_label(entry)
        {
            parts.push(count);
        }
        parts.push(entry_modified(entry));
        return parts.join("  •  ");
    }

    match app.directory_item_count_label(entry) {
        Some(count) => format!("{count}  •  {}", entry_modified(entry)),
        None => entry_modified(entry),
    }
}

pub(super) fn symlink_target_detail(entry: &Entry) -> Option<String> {
    let target = symlink_target_label(entry)?;
    Some(if entry.is_broken_symlink() {
        format!("broken -> {target}")
    } else {
        format!("-> {target}")
    })
}

fn symlink_target_label(entry: &Entry) -> Option<String> {
    entry.symlink.as_ref().map(symlink_target_display_label)
}

fn render_list_view(
    frame: &mut Frame<'_>,
    area: Rect,
    app: &App,
    browser: &FileBrowserState,
    state: &mut ScreenRegions,
    palette: Palette,
) {
    let (content_area, scrollbar_area) = split_scrollbar_area(area);

    helpers::fill_area(frame, content_area, palette.panel_alt, palette.text);
    if let Some(sb) = scrollbar_area {
        helpers::fill_area(frame, sb, palette.panel_alt, palette.border);
    }

    const ROW_HEIGHT: u16 = 1;
    let row_height = ROW_HEIGHT;
    state.metrics = ViewMetrics {
        cols: 1,
        rows_visible: (content_area.height / row_height.max(1)).max(1) as usize,
    };

    if browser.entries.is_empty() {
        let message = if browser.local_filter.has_query() {
            "No matches"
        } else {
            "This folder is empty"
        };
        helpers::render_empty_state(frame, content_area, message, palette);
        return;
    }

    for (visible_index, entry_index) in (browser.scroll_row
        ..browser.entries.len())
        .take(state.metrics.rows_visible)
        .enumerate()
    {
        let entry = &browser.entries[entry_index];
        let row = Rect {
            x: content_area.x,
            y: content_area.y + visible_index as u16 * row_height,
            width: content_area.width,
            height: row_height,
        };
        let selected = entry_index == browser.selected;
        let multi_selected = browser.is_selected(&entry.path);
        let clip_op = app.file_operations.clipboard_op_for(&entry.path);
        let appearance = theme::resolve_browser_entry(entry);
        let icon_color = appearance.color;
        let entry_text_color = theme::entry_name_color(&appearance, palette);
        let bg = theme::focused_entry_reverse_background(
            selected,
            entry_text_color,
            if selected {
                palette.selected_bg
            } else {
                palette.panel_alt
            },
        );
        if row_height == 1 {
            let tree_prefix = if browser.tree_view {
                let depth = browser.tree_depths.get(entry_index).copied().unwrap_or(0);
                let marker = if entry.is_dir() {
                    if browser.tree_expanded.contains(&entry.path) {
                        "▾ "
                    } else {
                        "▸ "
                    }
                } else {
                    "  "
                };
                format!("{}{}", "  ".repeat(depth), marker)
            } else {
                String::new()
            };
            let prefix_width = helpers::display_width(&tree_prefix) as u16;
            let content_width = row.width.saturating_sub(prefix_width);
            let mut line = render_compact_list_row_marked(
                app,
                entry,
                selected,
                multi_selected,
                content_width,
                palette,
            );
            if !tree_prefix.is_empty() {
                let mut spans = vec![Span::raw(tree_prefix)];
                spans.extend(line.spans);
                line = Line::from(spans);
            }
            frame.render_widget(
                Paragraph::new(line).style(theme::focused_entry_reverse_style(
                    selected,
                    bg,
                    Style::default().bg(bg).fg(palette.text),
                )),
                row,
            );
        } else {
            // All mark states take priority over the cursor colour for the bar —
            // the cursor position is already communicated by the row background.
            let indicator_color =
                active_indicator_color(clip_op, multi_selected, selected, palette);
            let columns = Layout::default()
                .direction(Direction::Horizontal)
                .constraints([Constraint::Length(1), Constraint::Min(1)])
                .split(row);
            frame.render_widget(
                Paragraph::new(if indicator_color.is_some() {
                    "▌"
                } else {
                    " "
                })
                .alignment(Alignment::Left)
                .style(Style::default().bg(bg).fg(indicator_color.unwrap_or(bg))),
                columns[0],
            );
            let secondary = if entry.is_dir() {
                directory_secondary(app, entry)
            } else if row_height >= 3 {
                format!(
                    "{}  •  {}",
                    entry_detail(app, entry).unwrap_or_default(),
                    entry_modified(entry)
                )
            } else {
                entry_detail(app, entry).unwrap_or_default()
            };
            frame.render_widget(
                Paragraph::new(vec![
                    Line::from(vec![
                        Span::styled(
                            appearance.icon,
                            theme::focused_entry_reverse_style(
                                selected,
                                bg,
                                Style::default().fg(icon_color).add_modifier(Modifier::BOLD),
                            ),
                        ),
                        Span::raw(" "),
                        Span::styled(
                            helpers::clamp_label(&entry.name, row.width.saturating_sub(8) as usize),
                            theme::focused_entry_reverse_style(
                                selected,
                                bg,
                                Style::default()
                                    .fg(entry_text_color)
                                    .add_modifier(Modifier::BOLD),
                            ),
                        ),
                    ]),
                    Line::from(vec![
                        Span::raw("  "),
                        Span::styled(
                            secondary,
                            theme::focused_entry_reverse_style(
                                selected,
                                bg,
                                Style::default().fg(palette.muted),
                            ),
                        ),
                    ]),
                ])
                .style(theme::focused_entry_reverse_style(
                    selected,
                    bg,
                    Style::default().bg(bg).fg(palette.text),
                )),
                columns[1],
            );
        }
        state.entry_hits.push(EntryHit {
            rect: row,
            index: entry_index,
        });
    }

    if let Some(sb) = scrollbar_area {
        render_browser_scrollbar(
            frame,
            sb,
            ScrollbarSpec::new(
                browser.entries.len(),
                state.metrics.rows_visible,
                browser.scroll_row,
            ),
            palette,
            ScrollbarContext::new(state, ScrollbarTarget::Browser),
        );
    }
}

#[allow(dead_code)]
pub(super) fn render_compact_list_row(
    app: &App,
    entry: &Entry,
    selected: bool,
    row_width: u16,
    palette: Palette,
) -> Line<'static> {
    let multi_selected = app.is_selected(&entry.path);
    render_compact_list_row_marked(app, entry, selected, multi_selected, row_width, palette)
}

fn render_compact_list_row_marked(
    app: &App,
    entry: &Entry,
    selected: bool,
    multi_selected: bool,
    row_width: u16,
    palette: Palette,
) -> Line<'static> {
    const COMPACT_PREFIX_WIDTH: usize = 4;
    const COMPACT_NAME_MIN_WIDTH: usize = 18;
    const COMPACT_NAME_SOFT_MAX_WIDTH: usize = 56;
    const COMPACT_DETAIL_SLOT_WIDTH: usize = 10;
    const COMPACT_MODIFIED_SLOT_WIDTH: usize = 10;
    const COMPACT_METADATA_LEADING_GAP: usize = 2;
    const COMPACT_METADATA_COLUMN_GAP: usize = 1;
    const COMPACT_MAX_TRAILING_GAP: usize = 1;
    const COMPACT_SYMLINK_INLINE_MIN_WIDTH: usize = 12;

    let clip_op = app.file_operations.clipboard_op_for(&entry.path);
    // All mark states take priority over the cursor colour for the bar — the
    // cursor position is already communicated by the row background.
    let indicator_color = active_indicator_color(clip_op, multi_selected, selected, palette);
    let marker_color = indicator_color.unwrap_or(palette.panel_alt);
    let appearance = theme::resolve_browser_entry(entry);
    let icon = appearance.icon;
    let name_color = theme::entry_name_color(&appearance, palette);
    let background = theme::focused_entry_reverse_background(
        selected,
        name_color,
        if selected {
            palette.selected_bg
        } else {
            palette.panel_alt
        },
    );
    let icon_style = theme::focused_entry_reverse_style(
        selected,
        background,
        Style::default()
            .fg(appearance.color)
            .add_modifier(Modifier::BOLD),
    );
    let name_style = theme::focused_entry_reverse_style(
        selected,
        background,
        Style::default().fg(name_color).add_modifier(if selected {
            theme::focused_entry_style().modifiers()
        } else {
            Modifier::empty()
        }),
    );
    let muted_style = theme::focused_entry_reverse_style(
        selected,
        background,
        Style::default().fg(palette.muted),
    );
    let marker_style =
        if indicator_color.is_some() && selected && theme::focused_entry_style().reversed {
            Style::default()
                .fg(marker_color)
                .bg(background)
                .remove_modifier(Modifier::REVERSED)
        } else {
            Style::default().fg(marker_color)
        };
    let available_width = row_width.saturating_sub(COMPACT_PREFIX_WIDTH as u16).max(1) as usize;
    let min_name_width = available_width.min(COMPACT_NAME_MIN_WIDTH);
    let symlink_target = symlink_target_label(entry);
    let show_inline_symlink_target =
        symlink_target.is_some() && available_width >= COMPACT_SYMLINK_INLINE_MIN_WIDTH;
    let detail_text = if show_inline_symlink_target {
        String::new()
    } else {
        compact_entry_detail(app, entry, COMPACT_DETAIL_SLOT_WIDTH).unwrap_or_default()
    };
    let detail_slot_width = if detail_text.is_empty() {
        0
    } else {
        COMPACT_DETAIL_SLOT_WIDTH
    };
    let modified_text = entry_modified(entry);

    let mut reserved_metadata_width = 0usize;
    let mut show_detail = false;
    let mut show_modified = false;

    if !show_inline_symlink_target
        && detail_slot_width > 0
        && available_width
            >= min_name_width
                .saturating_add(COMPACT_METADATA_LEADING_GAP)
                .saturating_add(detail_slot_width)
    {
        show_detail = true;
        reserved_metadata_width = reserved_metadata_width
            .saturating_add(COMPACT_METADATA_LEADING_GAP)
            .saturating_add(detail_slot_width);
    }
    if !show_inline_symlink_target
        && available_width
            >= min_name_width
                .saturating_add(reserved_metadata_width)
                .saturating_add(if show_detail {
                    COMPACT_METADATA_COLUMN_GAP + 1
                } else {
                    COMPACT_METADATA_LEADING_GAP
                })
                .saturating_add(COMPACT_MODIFIED_SLOT_WIDTH)
    {
        show_modified = true;
        reserved_metadata_width = reserved_metadata_width
            .saturating_add(if show_detail {
                COMPACT_METADATA_COLUMN_GAP + 1
            } else {
                COMPACT_METADATA_LEADING_GAP
            })
            .saturating_add(COMPACT_MODIFIED_SLOT_WIDTH);
    }

    let max_name_width = available_width
        .saturating_sub(reserved_metadata_width)
        .max(1);
    let trailing_gap_width = max_name_width
        .saturating_sub(COMPACT_NAME_SOFT_MAX_WIDTH)
        .min(COMPACT_MAX_TRAILING_GAP);
    let name_width = max_name_width
        .saturating_sub(trailing_gap_width)
        .max(min_name_width);
    let marker = if indicator_color.is_some() {
        Span::styled("▌", marker_style)
    } else {
        // A transparent marker must not introduce an explicit reset style:
        // child spans override the reversed style used for a focused row.
        Span::raw(" ")
    };
    let mut spans = vec![
        marker,
        Span::raw(" "),
        Span::styled(icon.to_string(), icon_style),
        Span::raw(" "),
    ];
    spans.extend(compact_entry_name_spans(
        entry,
        name_width,
        symlink_target.as_deref(),
        show_inline_symlink_target,
        name_style,
        muted_style,
    ));
    if show_detail {
        spans.push(Span::raw(if show_modified { "   " } else { "  " }));
        spans.push(Span::styled(detail_text, muted_style));
    }
    if show_modified {
        spans.push(Span::raw(if show_detail { " " } else { "  " }));
        spans.push(Span::styled(
            pad_left(modified_text, COMPACT_MODIFIED_SLOT_WIDTH),
            muted_style,
        ));
    }

    Line::from(spans)
}

pub(super) fn compact_entry_name_spans(
    entry: &Entry,
    width: usize,
    symlink_target: Option<&str>,
    show_symlink_target: bool,
    name_style: Style,
    muted_style: Style,
) -> Vec<Span<'static>> {
    if show_symlink_target && let Some(target) = symlink_target {
        // Broken links already carry the error state through icon/color, so keep
        // the inline suffix focused on the target path.
        let suffix = format!(" -> {target}");
        return compact_symlink_name_spans(&entry.name, &suffix, width, name_style, muted_style);
    }

    let label = helpers::clamp_label(&entry.name, width);
    let padding = width.saturating_sub(helpers::display_width(&label));
    vec![
        Span::styled(label, name_style),
        Span::raw(" ".repeat(padding)),
    ]
}

fn compact_symlink_name_spans(
    name: &str,
    suffix: &str,
    width: usize,
    name_style: Style,
    muted_style: Style,
) -> Vec<Span<'static>> {
    const MIN_NAME_WIDTH: usize = 4;
    const MIN_SUFFIX_WIDTH: usize = 8;

    let name = sanitize_terminal_text(name);
    let suffix = sanitize_terminal_text(suffix);

    if width < MIN_NAME_WIDTH + MIN_SUFFIX_WIDTH {
        let label = helpers::truncate_middle(&format!("{name}{suffix}"), width);
        let padding = width.saturating_sub(helpers::display_width(&label));
        return vec![
            Span::styled(label, name_style),
            Span::raw(" ".repeat(padding)),
        ];
    }

    let name_width = helpers::display_width(&name);
    let suffix_width = helpers::display_width(&suffix);
    let (name_text, suffix_text) = if name_width + suffix_width <= width {
        (name, suffix)
    } else {
        let suffix_slot = suffix_width
            .min((width / 2).max(MIN_SUFFIX_WIDTH))
            .min(width.saturating_sub(MIN_NAME_WIDTH));
        let name_slot = width.saturating_sub(suffix_slot).max(MIN_NAME_WIDTH);
        (
            helpers::clamp_label(&name, name_slot),
            clamp_symlink_suffix(&suffix, suffix_slot),
        )
    };

    let used_width = helpers::display_width(&name_text) + helpers::display_width(&suffix_text);
    let mut spans = vec![
        Span::styled(name_text, name_style),
        Span::styled(suffix_text, muted_style),
    ];
    if used_width < width {
        spans.push(Span::raw(" ".repeat(width - used_width)));
    }
    spans
}

fn clamp_symlink_suffix(suffix: &str, width: usize) -> String {
    const ARROW: &str = " -> ";

    if helpers::display_width(suffix) <= width {
        return suffix.to_string();
    }

    let arrow_width = helpers::display_width(ARROW);
    if width <= arrow_width + 1 {
        return helpers::clamp_label(suffix, width);
    }

    let target = suffix.strip_prefix(ARROW).unwrap_or(suffix);
    format!(
        "{ARROW}{}",
        helpers::truncate_middle(target, width.saturating_sub(arrow_width))
    )
}

fn pad_left(mut text: String, width: usize) -> String {
    let visible = helpers::display_width(&text);
    if visible >= width {
        return helpers::clamp_label(&text, width);
    }
    text = format!("{}{}", " ".repeat(width - visible), text);
    text
}

fn pad_right(text: String, width: usize) -> String {
    let visible = helpers::display_width(&text);
    if visible >= width {
        return helpers::clamp_label(&text, width);
    }
    format!("{text}{}", " ".repeat(width - visible))
}

fn compact_entry_detail(app: &App, entry: &Entry, width: usize) -> Option<String> {
    if entry.is_broken_symlink() {
        Some(helpers::clamp_label("broken", width))
    } else if entry.is_symlink() {
        Some(helpers::clamp_label("link", width))
    } else if entry.is_dir() {
        app.directory_item_count_value(entry)
            .map(|count| format_compact_directory_count(count, width))
    } else {
        Some(format_compact_file_size(entry.size, width))
    }
}

fn format_compact_directory_count(count: usize, width: usize) -> String {
    const NOUN_WIDTH: usize = 5;
    let quantity_width = width.saturating_sub(NOUN_WIDTH + 1);
    let quantity = format_compact_directory_quantity(count, quantity_width);
    let noun = if count == 1 { "item" } else { "items" };
    format_compact_measure(quantity, noun, width, NOUN_WIDTH)
}

fn format_compact_directory_quantity(count: usize, width: usize) -> String {
    let count = count as u64;
    let exact = count.to_string();
    if helpers::display_width(&exact) <= width {
        return exact;
    }

    for (divisor, suffix) in [
        (1_000_000_000_000u64, "T"),
        (1_000_000_000u64, "B"),
        (1_000_000u64, "M"),
        (1_000u64, "K"),
    ] {
        if count < divisor {
            continue;
        }

        let whole = count / divisor;
        if whole < 10 && width >= 4 {
            let tenth = (count % divisor) * 10 / divisor;
            if tenth > 0 {
                let decimal = format!("{whole}.{tenth}{suffix}");
                if helpers::display_width(&decimal) <= width {
                    return decimal;
                }
            }
        }

        let compact = format!("{whole}{suffix}");
        if helpers::display_width(&compact) <= width {
            return compact;
        }
    }

    helpers::clamp_label(&exact, width)
}

fn format_compact_file_size(size: u64, width: usize) -> String {
    const UNIT_WIDTH: usize = 2;

    let (quantity, unit) = format_size_parts(size);
    format_compact_measure(quantity, unit, width, UNIT_WIDTH)
}

fn format_compact_measure(
    quantity: String,
    suffix: &str,
    width: usize,
    suffix_width: usize,
) -> String {
    if width <= suffix_width + 1 {
        return helpers::clamp_label(&format!("{quantity} {suffix}"), width);
    }

    let quantity_width = width - suffix_width - 1;
    let quantity = if helpers::display_width(&quantity) > quantity_width {
        helpers::clamp_label(&quantity, quantity_width)
    } else {
        pad_left(quantity, quantity_width)
    };

    format!("{quantity} {}", pad_right(suffix.to_string(), suffix_width))
}

#[derive(Clone, Copy)]
struct GridZoomSpec {
    tile_width_hint: u16,
    min_tile_width: u16,
    tile_height: u16,
    gap_x: u16,
    gap_y: u16,
    padding_x: u16,
}

fn grid_zoom_spec(zoom: u8) -> GridZoomSpec {
    // A polaroid, not a card: the tile is tall enough for a picture area and the
    // two rows of chin under it that carry the name (peepin's 44-point chin at
    // terminal scale). The print itself is drawn into the picture area.
    let (hint, min, height) = match zoom {
        0 => (18, 16, 7),
        1 => (22, 20, 9),
        _ => (26, 24, 11),
    };
    GridZoomSpec {
        tile_width_hint: hint,
        min_tile_width: min,
        tile_height: height,
        gap_x: 2,
        gap_y: 1,
        padding_x: 1,
    }
}

fn render_grid_view(
    frame: &mut Frame<'_>,
    area: Rect,
    app: &App,
    browser: &FileBrowserState,
    state: &mut ScreenRegions,
    palette: Palette,
) {
    let (content_area, scrollbar_area) = split_scrollbar_area(area);

    helpers::fill_area(frame, content_area, palette.panel_alt, palette.text);
    if let Some(sb) = scrollbar_area {
        helpers::fill_area(frame, sb, palette.panel_alt, palette.border);
    }

    let spec = grid_zoom_spec(browser.zoom_level);
    let gap_x = spec.gap_x;
    let gap_y = spec.gap_y;
    let cols = ((content_area.width + gap_x) / (spec.tile_width_hint + gap_x)).max(1) as usize;
    let total_gap_x = gap_x.saturating_mul(cols.saturating_sub(1) as u16);
    let tile_width =
        (content_area.width.saturating_sub(total_gap_x) / cols as u16).max(spec.min_tile_width);
    let rows_visible = ((content_area.height + gap_y) / (spec.tile_height + gap_y)).max(1) as usize;
    state.metrics = ViewMetrics { cols, rows_visible };

    if browser.entries.is_empty() {
        let message = if browser.local_filter.has_query() {
            "No matches"
        } else {
            "This folder is empty"
        };
        helpers::render_empty_state(frame, content_area, message, palette);
        return;
    }

    let start = browser.scroll_row * cols;
    let limit = rows_visible * cols;

    for (visible_index, entry_index) in (start..browser.entries.len())
        .take(limit)
        .enumerate()
    {
        let row = visible_index / cols;
        let col = visible_index % cols;
        let tile_x = content_area.x + col as u16 * (tile_width + gap_x);
        let tile_y = content_area.y + row as u16 * (spec.tile_height + gap_y);
        // Last column in each row absorbs the integer-division remainder so there
        // is no dead pixel strip along the right edge of the content area.
        let actual_tile_width = if col == cols - 1 {
            (content_area.x + content_area.width).saturating_sub(tile_x)
        } else {
            tile_width
        };
        let rect = Rect {
            x: tile_x,
            y: tile_y,
            width: actual_tile_width,
            height: spec.tile_height,
        };
        let entry = &browser.entries[entry_index];
        let tile_state = TileState {
            selected: entry_index == browser.selected,
            multi_selected: browser.is_selected(&entry.path),
            clip_op: app.file_operations.clipboard_op_for(&entry.path),
        };
        render_tile(frame, rect, app, entry, tile_state, palette, spec);
        state.entry_hits.push(EntryHit {
            rect,
            index: entry_index,
        });
    }

    if let Some(sb) = scrollbar_area {
        let total_rows = browser.entries.len().div_ceil(cols);
        render_browser_scrollbar(
            frame,
            sb,
            ScrollbarSpec::new(total_rows, rows_visible, browser.scroll_row),
            palette,
            ScrollbarContext::new(state, ScrollbarTarget::Browser),
        );
    }
}

struct TileState {
    selected: bool,
    multi_selected: bool,
    clip_op: Option<ClipOp>,
}

pub(super) fn active_indicator_color(
    clip_op: Option<ClipOp>,
    multi_selected: bool,
    selected: bool,
    palette: Palette,
) -> Option<Color> {
    let color = if clip_op == Some(ClipOp::Yank) {
        Some(palette.yank_bar)
    } else if clip_op == Some(ClipOp::Cut) {
        Some(palette.cut_bar)
    } else if multi_selected {
        Some(palette.selection_bar)
    } else if selected {
        Some(palette.selected_border)
    } else {
        None
    };

    color.filter(|color| *color != Color::Reset)
}

fn render_tile(
    frame: &mut Frame<'_>,
    rect: Rect,
    app: &App,
    entry: &Entry,
    tile_state: TileState,
    palette: Palette,
    spec: GridZoomSpec,
) {
    let TileState {
        selected,
        multi_selected,
        clip_op,
    } = tile_state;
    let appearance = theme::resolve_browser_entry(entry);
    // **Two kinds of tile, and they must not look alike.** A picture's tile is a
    // print: paper, the picture, and the name baked into the chin by the
    // compositor, so no cells of text go on top of it (the same words twice, in
    // two faces). Everything else — a folder, a document, an archive — is not a
    // print, and drawing it as an empty polaroid with one tiny glyph in the
    // middle was neither: the operator read it as a half-drawn picture. It gets
    // the list view's own look instead — the panel's background, the entry's
    // icon in its own colour, the name under it — so a tile is either a
    // photograph or an icon, and never a broken photograph.
    let printed = !entry.is_dir()
        && crate::app::preview::static_images::static_image_detail_label(entry).is_some();
    // The print is paper, not the terminal's surface: peepin's contact sheet is
    // off-white for the same reason, and the name on the chin is pencil rather
    // than ink. Two ANSI colours, so the terminal still decides what they are.
    let paper = Color::Indexed(7);
    let pencil = Color::Indexed(0);
    let indicator_color = active_indicator_color(clip_op, multi_selected, selected, palette);

    // The picture area keeps one column of paper either side and the top row,
    // and the chin takes the bottom two rows — a print with a name, not a card
    // with metadata.
    let chin = rect.height.min(2);
    let picture = Rect {
        x: rect.x.saturating_add(spec.padding_x),
        y: rect.y.saturating_add(1),
        width: rect.width.saturating_sub(spec.padding_x.saturating_mul(2)),
        height: rect.height.saturating_sub(chin).saturating_sub(1),
    };
    let chin_rect = Rect {
        x: rect.x.saturating_add(spec.padding_x),
        y: rect.bottom().saturating_sub(chin),
        width: rect.width.saturating_sub(spec.padding_x.saturating_mul(2)),
        height: chin,
    };

    if printed {
        frame.render_widget(Block::default().style(Style::default().bg(paper).fg(pencil)), rect);
    } else {
        let name_color = theme::entry_name_color(&appearance, palette);
        let background = theme::focused_entry_reverse_background(
            selected,
            name_color,
            if selected { palette.selected_bg } else { palette.panel_alt },
        );
        frame.render_widget(
            Block::default().style(Style::default().bg(background)),
            rect,
        );

        let icon_style = theme::focused_entry_reverse_style(
            selected,
            background,
            Style::default()
                .fg(appearance.color)
                .add_modifier(Modifier::BOLD),
        );
        // With a Nerd Font and images on, the picture area is filled by the
        // icon composed for it (see `thumbnails::icons`), and the one-cell glyph
        // would show through that image's transparency as a smudge in the
        // middle of it. It stays as the fallback for everything else: no image
        // protocol, no font, or a terminal that cannot place a picture at all.
        let icon_as_image = app.terminal_image_overlay_available()
            && crate::thumbnails::icons::available();
        if !icon_as_image && picture.height > 0 && picture.width > 0 {
            frame.render_widget(
                Paragraph::new(Span::styled(appearance.icon, icon_style))
                    .alignment(Alignment::Center),
                Rect {
                    x: picture.x,
                    y: picture.y + picture.height / 2,
                    width: picture.width,
                    height: 1,
                },
            );
        }

        let name_style = theme::focused_entry_reverse_style(
            selected,
            background,
            Style::default().fg(name_color).add_modifier(if selected {
                theme::focused_entry_style().modifiers()
            } else {
                Modifier::empty()
            }),
        );
        if chin_rect.height > 0 && chin_rect.width > 0 {
            let name = helpers::clamp_label(&entry.name, usize::from(chin_rect.width));
            frame.render_widget(
                Paragraph::new(Line::from(Span::styled(name, name_style)))
                    .style(Style::default().bg(background))
                    .wrap(egui_wrap()),
                chin_rect,
            );
        }
    }

    if let Some(indicator_color) = indicator_color {
        frame.render_widget(
            Paragraph::new("▌\n".repeat(rect.height as usize))
                .style(Style::default().fg(indicator_color)),
            Rect {
                x: rect.x,
                y: rect.y,
                width: 1,
                height: rect.height,
            },
        );
    }
}

fn egui_wrap() -> ratatui::widgets::Wrap {
    ratatui::widgets::Wrap { trim: true }
}
