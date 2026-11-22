//! The terminal's own palette.
//!
//! Everything a `filesquirrel` screen is made of — panels, borders, text,
//! selection bars — is expressed in the terminal's sixteen colours and its
//! default background and foreground, with **not one fixed RGB value**. Whatever
//! theme the terminal runs (dark, light, solarized, a colourscheme nobody has
//! heard of) the program comes out in it, which is the point: a file manager
//! that paints its own black background over a light terminal is a window that
//! does not belong to the terminal.

use ratatui::style::Color;

use crate::file_classification::FileClass;
use crate::theme::item_styling::ClassStyle;
use crate::theme::theme_loading::CodePreviewPalette;

/// The terminal's default background and foreground, its dim colour for
/// borders, and its six ANSI colours for the things that carry meaning.
pub(super) fn palette() -> crate::theme::theme_loading::Palette {
    crate::theme::theme_loading::Palette {
        bg: Color::Reset,
        chrome: Color::Reset,
        chrome_alt: Color::Reset,
        chip_text: Color::Indexed(0),
        panel: Color::Reset,
        panel_alt: Color::Reset,
        surface: Color::Reset,
        elevated: Color::Reset,
        border: Color::Indexed(8),
        text: Color::Reset,
        muted: Color::Indexed(8),
        colored_names: true,
        accent: Color::Indexed(6),
        accent_soft: Color::Indexed(8),
        accent_text: Color::Reset,
        // No fill of its own: the selected row and the selected tile are drawn
        // in **reverse video**, which is the terminal's own idea of "this one"
        // and cannot come out as a grey slab on a theme nobody chose. See
        // `Theme::terminal_theme`, which turns the reversal on with it.
        selected_bg: Color::Reset,
        selected_border: Color::Indexed(6),
        selection_bar: Color::Indexed(3),
        yank_bar: Color::Indexed(2),
        cut_bar: Color::Indexed(1),
        progress_bar: Color::Indexed(6),
        trash_bar: Color::Indexed(1),
        restore_bar: Color::Indexed(4),
        sidebar_active: Color::Indexed(8),
        button_bg: Color::Reset,
        button_disabled_bg: Color::Reset,
        path_bg: Color::Reset,
    }
}

/// Syntax colouring in the same sixteen colours: the terminal's palette has
/// enough in it for keywords, strings and comments to be told apart, and it is
/// the palette the operator already chose to look at.
pub(super) fn code() -> CodePreviewPalette {
    CodePreviewPalette {
        fg: Color::Reset,
        bg: Color::Reset,
        selection_bg: Color::Indexed(8),
        selection_fg: Color::Reset,
        caret: Color::Indexed(6),
        line_highlight: Color::Indexed(8),
        line_number: Color::Indexed(8),
        comment: Color::Indexed(8),
        string: Color::Indexed(2),
        constant: Color::Indexed(3),
        keyword: Color::Indexed(4),
        function: Color::Indexed(6),
        r#type: Color::Indexed(5),
        parameter: Color::Indexed(3),
        tag: Color::Indexed(2),
        operator: Color::Indexed(6),
        r#macro: Color::Indexed(1),
        invalid: Color::Indexed(1),
    }
}

/// What one class of file is coloured in the terminal's palette: the colour
/// carries the meaning (a directory is a directory), and the theme decides what
/// that colour looks like.
///
/// The three a terminal user has already chosen a colour for — a directory, a
/// symlink to one, a broken one — take `LS_COLORS` when the shell sets it, so
/// they look exactly as they do in `ls`; without it they take the palette's own
/// accent, the one colour the operator set for this program. Nothing here is a
/// fixed blue.
pub(super) fn class_color(
    class: FileClass,
    palette: &crate::theme::theme_loading::Palette,
) -> Color {
    let ls = super::ls_colors::Colours::from_env();
    match class {
        FileClass::Directory => ls.directories.unwrap_or(palette.accent),
        FileClass::SymlinkDirectory => ls.symlinks.unwrap_or(palette.accent),
        FileClass::BrokenSymlink => ls.broken_symlinks.unwrap_or(palette.cut_bar),
        FileClass::Code => Color::Indexed(2),
        FileClass::Config => Color::Indexed(3),
        FileClass::Document => Color::Reset,
        FileClass::License => Color::Indexed(5),
        FileClass::Image => Color::Indexed(5),
        FileClass::Audio => Color::Indexed(6),
        FileClass::Video => Color::Indexed(5),
        FileClass::Archive => Color::Indexed(1),
        FileClass::Font => Color::Indexed(3),
        FileClass::Data => Color::Indexed(3),
        FileClass::File => Color::Reset,
    }
}

/// The default theme's classes with their colours moved onto the terminal's
/// palette, and no per-extension colour left over: a name takes its class's
/// colour, so nothing on screen is an RGB value picked for somebody else's
/// background.
pub(super) fn classes(classes: &mut std::collections::HashMap<FileClass, ClassStyle>) {
    let p = palette();
    for (class, style) in classes.iter_mut() {
        style.color = class_color(*class, &p);
        style.name_color = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The promise of this module in one assertion: the terminal theme holds no
    /// fixed colour at all, so it cannot disagree with the terminal.
    #[test]
    fn nothing_in_the_terminal_palette_is_an_rgb_value() {
        let theme = crate::theme::theme_loading::Theme::terminal_theme();
        let mut fixed = Vec::new();
        let p = theme.palette;
        for (name, colour) in [
            ("bg", p.bg),
            ("chrome", p.chrome),
            ("chrome_alt", p.chrome_alt),
            ("chip_text", p.chip_text),
            ("panel", p.panel),
            ("panel_alt", p.panel_alt),
            ("surface", p.surface),
            ("elevated", p.elevated),
            ("border", p.border),
            ("text", p.text),
            ("muted", p.muted),
            ("accent", p.accent),
            ("accent_soft", p.accent_soft),
            ("accent_text", p.accent_text),
            ("selected_bg", p.selected_bg),
            ("selected_border", p.selected_border),
            ("selection_bar", p.selection_bar),
            ("yank_bar", p.yank_bar),
            ("cut_bar", p.cut_bar),
            ("progress_bar", p.progress_bar),
            ("trash_bar", p.trash_bar),
            ("restore_bar", p.restore_bar),
            ("sidebar_active", p.sidebar_active),
            ("button_bg", p.button_bg),
            ("button_disabled_bg", p.button_disabled_bg),
            ("path_bg", p.path_bg),
        ] {
            if matches!(colour, Color::Rgb(..)) {
                fixed.push(name);
            }
        }
        let code = theme.preview.code;
        for (name, colour) in [
            ("code.fg", code.fg),
            ("code.bg", code.bg),
            ("code.string", code.string),
            ("code.keyword", code.keyword),
            ("code.comment", code.comment),
        ] {
            if matches!(colour, Color::Rgb(..)) {
                fixed.push(name);
            }
        }
        for (class, style) in &theme.classes {
            if matches!(style.color, Color::Rgb(..)) {
                fixed.push("a class");
            }
            if style
                .name_color
                .is_some_and(|c| matches!(c, Color::Rgb(..)))
            {
                fixed.push("a class name");
            }
            let _ = class;
        }
        for rule in theme.extensions.values().chain(theme.files.values()) {
            if rule.color.is_some_and(|c| matches!(c, Color::Rgb(..)))
                || rule.name_color.is_some_and(|c| matches!(c, Color::Rgb(..)))
            {
                fixed.push("a rule");
            }
        }
        assert!(
            fixed.is_empty(),
            "fixed colours in the terminal theme: {fixed:?}"
        );
    }

    #[test]
    fn the_terminal_background_and_text_are_the_terminals_own() {
        let p = palette();
        assert_eq!(p.bg, Color::Reset);
        assert_eq!(p.text, Color::Reset);
        assert_eq!(p.border, Color::Indexed(8));
    }
}
