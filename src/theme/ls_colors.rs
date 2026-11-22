//! The terminal's own file-type colours, as `LS_COLORS` defines them.
//!
//! A terminal user already has a colourscheme for file types — the one `ls`,
//! `eza`, `tree` and half the terminal world draw with — and it is set in
//! `LS_COLORS`. Reading the three entries that matter here (a directory, a
//! symlink to one, a broken one) means `filesquirrel` is coloured the way the
//! operator's own terminal colours those things, rather than by an idea of blue
//! that a file manager had.
//!
//! Truecolor (`38;2;r;g;b`) is deliberately **not** taken: the terminal theme
//! promises no fixed RGB value, and honouring one would break that promise. The
//! next entry along is the nearest the sixteen colours go.

use ratatui::style::Color;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct Colours {
    pub directories: Option<Color>,
    pub symlinks: Option<Color>,
    pub broken_symlinks: Option<Color>,
}

impl Colours {
    /// What the shell's `LS_COLORS` says, if the shell says anything.
    pub(crate) fn from_env() -> Self {
        match std::env::var("LS_COLORS") {
            Ok(value) => Self::parse(&value),
            Err(_) => Self::default(),
        }
    }

    /// The three entries this program draws with. Everything else in
    /// `LS_COLORS` belongs to `ls`'s own list of extensions.
    pub(crate) fn parse(value: &str) -> Self {
        let mut colours = Self::default();
        for field in value.split(':') {
            let Some((key, spec)) = field.split_once('=') else {
                continue;
            };
            let colour = sgr_colour(spec);
            match key {
                "di" => colours.directories = colour,
                "ln" => colours.symlinks = colour,
                "or" => colours.broken_symlinks = colour,
                _ => {}
            }
        }
        colours
    }
}

/// The foreground a `di=01;34`-style value names: `Builtin`, `Indexed` or the
/// default. Attributes (bold, underline) are not read — this program has its own
/// idea of emphasis — and neither are fixed RGB values (see the module note).
fn sgr_colour(spec: &str) -> Option<Color> {
    let mut parts = spec.split(';').filter(|part| !part.is_empty());
    while let Some(part) = parts.next() {
        let Ok(code) = part.parse::<u16>() else {
            continue;
        };
        match code {
            30..=37 => return Some(Color::Indexed((code - 30) as u8)),
            39 => return Some(Color::Reset),
            90..=97 => return Some(Color::Indexed((code - 90 + 8) as u8)),
            // 38;5;n — the 256-colour form; 38;2;r;g;b is skipped on purpose.
            38 => match parts.next().and_then(|kind| kind.parse::<u8>().ok()) {
                Some(5) => {
                    return parts
                        .next()
                        .and_then(|n| n.parse::<u8>().ok())
                        .map(Color::Indexed);
                }
                Some(2) => return None,
                _ => return None,
            },
            0 => return None,
            _ => {}
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_three_entries_this_program_draws_with_are_read() {
        // A typical dircolors: bold blue directories, cyan symlinks, red broken
        // ones, and an extension entry that must not be mistaken for any of them.
        let c = Colours::parse("rs=0:di=01;34:ln=01;36:or=01;31:*.tar=01;31");
        assert_eq!(c.directories, Some(Color::Indexed(4)));
        assert_eq!(c.symlinks, Some(Color::Indexed(6)));
        assert_eq!(c.broken_symlinks, Some(Color::Indexed(1)));
    }

    #[test]
    fn bright_and_256_colours_are_read_and_truecolor_is_left_alone() {
        let bright = Colours::parse("di=01;94");
        assert_eq!(bright.directories, Some(Color::Indexed(12)));
        let deep = Colours::parse("di=38;5;208");
        assert_eq!(deep.directories, Some(Color::Indexed(208)));
        // No fixed RGB in this program: the entry is skipped rather than obeyed.
        let rgb = Colours::parse("di=38;2;130;170;255");
        assert_eq!(rgb.directories, None);
    }

    #[test]
    fn an_empty_or_missing_value_leaves_the_default_in_place() {
        let c = Colours::parse("");
        assert_eq!(c, Colours::default());
        let c = Colours::parse("di=:ln=01;36");
        assert_eq!(c.directories, None);
        assert_eq!(c.symlinks, Some(Color::Indexed(6)));
    }
}
