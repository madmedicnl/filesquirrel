//! The icon a tile shows when it is not a picture, drawn at the size of the
//! tile's picture area instead of one character cell.
//!
//! The gallery's tiles are two kinds — a print, or an icon — and a one-cell font
//! glyph in a five-row picture area reads as a smudge (operator: "beetje zielig
//! zo"). The glyph itself is the theme's, so what this does is **rasterise the
//! same glyph** from a Nerd Font at the size the tile can hold and cache it as a
//! PNG, which the wall places like any other print. Same icon, same colour, as
//! large as the tile.
//!
//! Two properties worth keeping:
//!
//! - **The image is transparent.** The tile's cells already paint the focus
//!   background and the name; the icon is the only thing drawn over them.
//! - **No Nerd Font is not an error.** The cell glyph the tile draws underneath
//!   is the fallback, so a machine without one looks exactly as it did before
//!   this existed.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use image::{Rgba, RgbaImage};

/// Whether a Nerd Font was found at all.
///
/// The tile asks before it decides to leave its picture area empty: with no font
/// there are no icon images, and the cell glyph it already knows how to draw is
/// the only icon there is.
pub(crate) fn available() -> bool {
    icon_font().is_some()
}

/// The cached icon for `glyph` in `rgb` at `px` pixels square, composing it on
/// first use. `None` when no font carries the glyph — the caller then keeps the
/// cell glyph.
pub(crate) fn cached_icon(
    cache_dir: &Path,
    glyph: &str,
    rgb: [u8; 3],
    width: u32,
    height: u32,
) -> Option<PathBuf> {
    if glyph.trim().is_empty() || width < 8 || height < 8 {
        return None;
    }
    let path = cache_path(cache_dir, glyph, rgb, width, height);
    if path.is_file() {
        return Some(path);
    }
    let image = compose(glyph, rgb, width, height)?;
    std::fs::create_dir_all(cache_dir).ok()?;
    image.save(&path).ok()?;
    Some(path)
}

/// One glyph in a transparent `width` × `height` box, centred.
///
/// The box is the tile's picture area, not a square: the terminal scales a
/// placed image to the cells it was given, so composing at the area's own aspect
/// is what keeps the icon round.
fn compose(glyph: &str, rgb: [u8; 3], width: u32, height: u32) -> Option<RgbaImage> {
    let font = icon_font()?;
    let ch = glyph.chars().next()?;
    // Four fifths of the shorter side, so the icon has the air a print's
    // picture has and never touches the tile's edge.
    let size = (width.min(height) as f32 * 0.8).max(6.0);
    let (metrics, bitmap) = font.rasterize(ch, size);
    if metrics.width == 0 || metrics.height == 0 {
        return None;
    }
    let mut out = RgbaImage::from_pixel(width, height, Rgba([0, 0, 0, 0]));
    let x0 = (i64::from(width) - metrics.width as i64) / 2;
    let y0 = (i64::from(height) - metrics.height as i64) / 2;
    let ink = Rgba([rgb[0], rgb[1], rgb[2], 255]);
    for row in 0..metrics.height {
        for col in 0..metrics.width {
            let coverage = bitmap[row * metrics.width + col];
            if coverage == 0 {
                continue;
            }
            let x = x0 + col as i64;
            let y = y0 + row as i64;
            if x < 0 || y < 0 || x >= i64::from(width) || y >= i64::from(height) {
                continue;
            }
            blend(out.get_pixel_mut(x as u32, y as u32), ink, coverage);
        }
    }
    Some(out)
}

fn blend(dst: &mut Rgba<u8>, ink: Rgba<u8>, coverage: u8) {
    let a = f32::from(coverage) / 255.0;
    for i in 0..3 {
        let under = f32::from(dst[i]);
        let over = a * f32::from(ink[i]) + (1.0 - a) * under;
        dst[i] = over.round().clamp(0.0, 255.0) as u8;
    }
    dst[3] = ((f32::from(dst[3]) + a * 255.0) as u32).min(255) as u8;
}

fn cache_path(cache_dir: &Path, glyph: &str, rgb: [u8; 3], width: u32, height: u32) -> PathBuf {
    let key = format!(
        "{glyph}\u{1f}{:02x}{:02x}{:02x}\u{1f}{width}x{height}",
        rgb[0], rgb[1], rgb[2]
    );
    let digest = blake3::hash(key.as_bytes());
    cache_dir.join(format!("icon-{}.png", &digest.to_hex()[..32]))
}

/// A Nerd Font, found once: the theme's icons live there and the monospace faces
/// the chin uses do not — rasterising a folder glyph from those draws a box.
fn icon_font() -> Option<&'static fontdue::Font> {
    static FONT: OnceLock<Option<fontdue::Font>> = OnceLock::new();
    FONT.get_or_init(|| {
        for path in nerd_font_files() {
            let Ok(bytes) = std::fs::read(&path) else {
                continue;
            };
            if let Ok(font) = fontdue::Font::from_bytes(bytes, fontdue::FontSettings::default()) {
                return Some(font);
            }
        }
        None
    })
    .as_ref()
}

/// The Nerd Font files on this machine, in the order worth trying.
///
/// A scan rather than a list of paths: which Nerd Font is installed is the
/// user's choice, and this program has no business naming one. "Mono" faces
/// first — their glyphs are drawn for a cell, so they are the ones the theme's
/// icon choices were made against.
fn nerd_font_files() -> Vec<PathBuf> {
    let mut dirs = vec![
        PathBuf::from("/usr/share/fonts"),
        PathBuf::from("/usr/local/share/fonts"),
        PathBuf::from("/usr/share/fonts/TTF"),
        PathBuf::from("/usr/share/fonts/truetype"),
    ];
    if let Some(home) = std::env::var_os("HOME") {
        dirs.push(PathBuf::from(&home).join(".local/share/fonts"));
        dirs.push(PathBuf::from(&home).join(".fonts"));
    }
    let mut found = Vec::new();
    for dir in dirs {
        collect_fonts(&dir, 0, &mut found);
    }
    found.sort_by_key(|p| {
        let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("").to_ascii_lowercase();
        let mono = if name.contains("mono") { 0 } else { 1 };
        let regular = if name.contains("regular") || !name.contains("bold") { 0 } else { 1 };
        // Short names first: "CascadiaMonoNF.ttf" before a variant of it.
        (mono, regular, name.len())
    });
    found
}

fn collect_fonts(dir: &Path, depth: u8, out: &mut Vec<PathBuf>) {
    if depth > 4 || out.len() > 200 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_fonts(&path, depth + 1, out);
            continue;
        }
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("").to_ascii_lowercase();
        if name.contains("nerdfont") && (name.ends_with(".ttf") || name.ends_with(".otf")) {
            out.push(path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_glyph_and_colour_is_the_same_file() {
        let dir = std::path::Path::new("/tmp/unused");
        let a = cache_path(dir, "\u{f07b}", [200, 60, 60], 64, 48);
        let b = cache_path(dir, "\u{f07b}", [200, 60, 60], 64, 48);
        assert_eq!(a, b);
        // A different colour, size or glyph is a different print.
        assert_ne!(a, cache_path(dir, "\u{f07b}", [60, 200, 60], 64, 48));
        assert_ne!(a, cache_path(dir, "\u{f07b}", [200, 60, 60], 96, 48));
        assert_ne!(a, cache_path(dir, "\u{f15b}", [200, 60, 60], 64, 48));
    }

    #[test]
    fn a_glyph_becomes_ink_in_the_middle_of_a_transparent_square() {
        let Some(image) = compose("\u{f07b}", [10, 200, 10], 64, 48) else {
            // No Nerd Font on this machine: the tile keeps its cell glyph.
            return;
        };
        assert_eq!((image.width(), image.height()), (64, 48));
        let alpha: u64 = image.pixels().map(|p| u64::from(p[3])).sum();
        assert!(alpha > 0, "the glyph drew nothing");
        // Transparent at the corners, so the tile's own background shows there.
        assert_eq!(image.get_pixel(0, 0)[3], 0);
        // And the ink is the colour asked for, not black.
        let (mut mid_alpha, mut mid_rgb) = (0u8, [0u8; 3]);
        let mut best = 0u8;
        for p in image.pixels() {
            if p[3] > best {
                best = p[3];
                mid_alpha = p[3];
                mid_rgb = [p[0], p[1], p[2]];
            }
        }
        assert!(mid_alpha > 0 && mid_rgb[1] > mid_rgb[0], "ink is {mid_rgb:?}");
    }

    #[test]
    fn an_empty_glyph_or_a_tiny_box_is_refused() {
        let dir = std::path::Path::new("/tmp/unused");
        assert!(cached_icon(dir, "", [1, 2, 3], 64, 48).is_none());
        assert!(cached_icon(dir, " ", [1, 2, 3], 64, 48).is_none());
        assert!(cached_icon(dir, "\u{f07b}", [1, 2, 3], 4, 4).is_none());
    }
}
