//! A thumbnail as a polaroid, in peepin's proportions.
//!
//! Peepin's contact sheet draws every picture the same way: a **264 × 198**
//! picture, **16** points of border round it, and a **44**-point chin under it
//! carrying the name, on a board of `#ECE9E2`. That chin is what makes it read
//! as a print rather than a tile, and it is the look the gallery is built on.
//!
//! This module composes one of those from any image, at whatever size the tile
//! asks for, and keeps the result on disk: a gallery of twenty tiles should
//! decode twenty small pictures once, not on every redraw.

pub(crate) mod icons;

use std::path::{Path, PathBuf};

use image::{Rgba, RgbaImage, imageops};

/// The board a polaroid sits on — peepin's own off-white, not the terminal's
/// background: the print is the subject here, the terminal is the desk.
const PAPER: Rgba<u8> = Rgba([236, 233, 226, 255]);
/// The name is written on the chin in pencil rather than ink.
const INK: Rgba<u8> = Rgba([43, 43, 43, 255]);

/// The proportions, taken from the sheet peepin builds.
const PICTURE_W: u32 = 264;
const PICTURE_H: u32 = 198;
const MARGIN: u32 = 16;
const CHIN: u32 = 44;

pub(crate) struct Polaroid {
    pub image: RgbaImage,
}

impl Polaroid {
    /// The whole print, at a scale that keeps its proportions.
    pub(crate) fn width(&self) -> u32 {
        self.image.width()
    }

    pub(crate) fn height(&self) -> u32 {
        self.image.height()
    }
}

/// Compose `source` as a polaroid whose picture area is at most `picture_px`
/// wide, with `name` written on the chin.
pub(crate) fn compose(source: &Path, picture_px: u32, name: &str) -> Option<Polaroid> {
    let decoded = crate::preview::images::decode_static_image(source)?;
    let scale = f64::from(picture_px.max(32)) / f64::from(PICTURE_W);
    let margin = ((f64::from(MARGIN) * scale).round() as u32).max(2);
    let chin = ((f64::from(CHIN) * scale).round() as u32).max(6);
    let picture_w = picture_px.max(32);
    let picture_h =
        ((picture_w as f64) * f64::from(PICTURE_H) / f64::from(PICTURE_W)).round() as u32;
    let cell_w = picture_w + margin * 2;
    let cell_h = picture_h + margin + chin;

    let mut print = RgbaImage::from_pixel(cell_w, cell_h, PAPER);

    // The picture is fitted inside its area and centred, so a portrait or a
    // panorama keeps its shape and shows paper either side — as a real print
    // does, rather than being cropped or squashed to the frame.
    let fitted = decoded.resize(picture_w, picture_h, image::imageops::FilterType::Triangle);
    let x = margin + (picture_w.saturating_sub(fitted.width())) / 2;
    let y = margin + (picture_h.saturating_sub(fitted.height())) / 2;
    imageops::overlay(&mut print, &fitted.to_rgba8(), i64::from(x), i64::from(y));

    draw_chin(&mut print, margin, cell_w, cell_h - chin, chin, name);
    Some(Polaroid { image: print })
}

/// The name on the chin, as much of it as fits on one line.
fn draw_chin(print: &mut RgbaImage, margin: u32, cell_w: u32, top: u32, chin: u32, name: &str) {
    let Some(font) = chin_font() else {
        return;
    };
    let size = (f64::from(chin) * 0.42).clamp(9.0, 28.0) as f32;
    let mut x = margin as f32;
    let baseline = top as f32 + f32::from(size) * 1.15;
    let limit = cell_w.saturating_sub(margin);
    for ch in name.chars() {
        if x >= limit as f32 {
            break;
        }
        let (metrics, bitmap) = font.rasterize(ch, size);
        let gx = x as i64 + i64::from(metrics.xmin.max(0));
        let gy = baseline as i64 - i64::from(metrics.height as i32 + metrics.ymin);
        for row in 0..metrics.height {
            for col in 0..metrics.width {
                let coverage = bitmap[row * metrics.width + col];
                if coverage == 0 {
                    continue;
                }
                let px = gx + col as i64;
                let py = gy + row as i64;
                if px < 0
                    || py < 0
                    || px >= i64::from(print.width())
                    || py >= i64::from(print.height())
                {
                    continue;
                }
                blend(print.get_pixel_mut(px as u32, py as u32), INK, coverage);
            }
        }
        x += metrics.advance_width;
    }
}

fn blend(dst: &mut Rgba<u8>, ink: Rgba<u8>, coverage: u8) {
    let a = f32::from(coverage) / 255.0;
    for i in 0..3 {
        let under = f32::from(dst[i]);
        let over = a * f32::from(ink[i]) + (1.0 - a) * under;
        dst[i] = over.round().clamp(0.0, 255.0) as u8;
    }
    dst[3] = 255;
}

/// A monospace face for the chin: the first that installs and parses, read once.
fn chin_font() -> Option<&'static fontdue::Font> {
    static FONT: std::sync::OnceLock<Option<fontdue::Font>> = std::sync::OnceLock::new();
    FONT.get_or_init(|| {
        for path in [
            "/usr/share/fonts/TTF/CascadiaCode.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf",
            "/usr/share/fonts/liberation/LiberationMono-Regular.ttf",
            "/usr/share/fonts/TTF/AdwaitaMono-Regular.ttf",
            "/usr/share/fonts/truetype/noto/NotoSansMono-Regular.ttf",
        ] {
            if let Ok(bytes) = std::fs::read(path)
                && let Ok(font) = fontdue::Font::from_bytes(bytes, fontdue::FontSettings::default())
            {
                return Some(font);
            }
        }
        None
    })
    .as_ref()
}

/// Where a polaroid for `source` lives in the cache: its own path, its size and
/// modification time, and the size asked for all in the key, so a re-encoded
/// picture or a wider tile is a new entry rather than a stale one.
pub(crate) fn cache_path(cache_dir: &Path, source: &Path, picture_px: u32) -> PathBuf {
    let meta = std::fs::metadata(source).ok();
    let modified = meta
        .as_ref()
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_nanos());
    let len = meta.as_ref().map_or(0, std::fs::Metadata::len);
    let key = format!(
        "{}\u{1f}{modified}\u{1f}{len}\u{1f}{picture_px}",
        source.display()
    );
    let digest = blake3::hash(key.as_bytes());
    cache_dir.join(format!("{}.png", &digest.to_hex()[..32]))
}

/// The cached print for `source`, composing and storing it on first use.
pub(crate) fn cached(
    cache_dir: &Path,
    source: &Path,
    picture_px: u32,
    name: &str,
) -> Option<Polaroid> {
    let path = cache_path(cache_dir, source, picture_px);
    if let Ok(decoded) = image::open(&path)
        && let Some(rgba) = decoded.as_rgba8().map(RgbaImage::clone)
    {
        return Some(Polaroid { image: rgba });
    }
    let print = compose(source, picture_px, name)?;
    let _ = std::fs::create_dir_all(cache_dir);
    let _ = print.image.save(&path);
    Some(print)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(dir: &Path, w: u32, h: u32) -> PathBuf {
        let path = dir.join("foto.png");
        let mut img = RgbaImage::from_pixel(w, h, Rgba([200, 30, 30, 255]));
        img.put_pixel(0, 0, Rgba([0, 0, 255, 255]));
        img.save(&path).expect("fixture");
        path
    }

    fn temp(label: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("filesquirrel-polaroid-{label}-{nanos}"));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_print_keeps_peepins_proportions() {
        let dir = temp("proportions");
        let src = picture(&dir, 400, 300);
        let print = compose(&src, 264, "foto.png").expect("composed");
        // 264 wide picture, 16 of border either side, 44 of chin under it.
        assert_eq!(print.width(), 264 + 16 * 2);
        assert_eq!(print.height(), 198 + 16 + 44);
        // The paper runs round the picture and under it.
        assert_eq!(*print.image.get_pixel(0, 0), PAPER);
        assert_eq!(*print.image.get_pixel(print.width() - 1, 2), PAPER);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_tall_picture_is_letterboxed_on_paper_rather_than_cropped() {
        let dir = temp("letterbox");
        let src = picture(&dir, 100, 600);
        let print = compose(&src, 264, "hoog.png").expect("composed");
        // The picture is centred: the left column beside it is paper, and the
        // top of the picture area — where a portrait cannot reach — is paper too.
        assert_eq!(*print.image.get_pixel(17, 17), PAPER);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn the_cache_returns_the_same_print_and_respects_the_tile_size() {
        let dir = temp("cache");
        let src = picture(&dir, 400, 300);
        let cache = dir.join("cache");
        let first = cached(&cache, &src, 264, "foto.png").expect("composed");
        let again = cached(&cache, &src, 264, "foto.png").expect("from cache");
        assert_eq!(first.image, again.image);
        let bigger = cached(&cache, &src, 400, "foto.png").expect("new size");
        assert_ne!(first.width(), bigger.width());
        assert_eq!(std::fs::read_dir(&cache).unwrap().count(), 2);
        std::fs::remove_dir_all(&dir).ok();
    }
}

/// A contact sheet: every picture in a folder as a polaroid on one board, the
/// way peepin lays its own sheet out — a near-square grid, at most six columns,
/// with a gap between the prints and the board showing round the edge.
pub(crate) fn compose_sheet(
    sources: &[PathBuf],
    picture_px: u32,
    names: &[String],
) -> Option<RgbaImage> {
    if sources.is_empty() {
        return None;
    }
    let count = sources.len();
    let cols = (count as f64).sqrt().ceil() as u32;
    let cols = cols.clamp(1, 6);
    let rows = (count as u32).div_ceil(cols);

    let scale = f64::from(picture_px.max(32)) / f64::from(PICTURE_W);
    let margin = ((f64::from(MARGIN) * scale).round() as u32).max(2);
    let chin = ((f64::from(CHIN) * scale).round() as u32).max(6);
    let picture_w = picture_px.max(32);
    let picture_h =
        ((picture_w as f64) * f64::from(PICTURE_H) / f64::from(PICTURE_W)).round() as u32;
    let cell_w = picture_w + margin * 2;
    let cell_h = picture_h + margin + chin;
    let gap = ((f64::from(18.0) * scale).round() as u32).max(4);

    let width = cols * cell_w + gap * (cols + 1);
    let height = rows * cell_h + gap * (rows + 1);
    let mut sheet = RgbaImage::from_pixel(width, height, PAPER);

    for (i, source) in sources.iter().enumerate() {
        let col = i as u32 % cols;
        let row = i as u32 / cols;
        let x0 = gap + col * (cell_w + gap);
        let y0 = gap + row * (cell_h + gap);
        let name = names.get(i).map_or("", String::as_str);
        let Some(print) = compose(source, picture_px, name) else {
            continue;
        };
        imageops::overlay(&mut sheet, &print.image, i64::from(x0), i64::from(y0));
    }
    Some(sheet)
}

/// Where the sheet for a folder lives: the folder, the files it holds at their
/// current sizes and times, and the print size, all in the key — so a new
/// picture, a new file or a wider sheet is a new entry rather than a stale one.
pub(crate) fn sheet_cache_path(cache_dir: &Path, sources: &[PathBuf], picture_px: u32) -> PathBuf {
    let mut key = format!("{}\u{1f}{picture_px}", sources.len());
    for source in sources {
        let meta = std::fs::metadata(source).ok();
        let modified = meta
            .as_ref()
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_nanos());
        let len = meta.as_ref().map_or(0, std::fs::Metadata::len);
        key.push('\u{1e}');
        key.push_str(&format!("{}\u{1f}{modified}\u{1f}{len}", source.display()));
    }
    let digest = blake3::hash(key.as_bytes());
    cache_dir.join(format!("sheet-{}.png", &digest.to_hex()[..32]))
}

/// The cached sheet for `sources`, composing and storing it on first use. The
/// composed file's size and time come back with its path, ready to be presented
/// by the same overlay pipeline that presents one picture.
pub(crate) fn cached_sheet(
    cache_dir: &Path,
    sources: &[PathBuf],
    picture_px: u32,
    names: &[String],
) -> Option<PathBuf> {
    let path = sheet_cache_path(cache_dir, sources, picture_px);
    if path.is_file() {
        return Some(path);
    }
    let sheet = compose_sheet(sources, picture_px, names)?;
    std::fs::create_dir_all(cache_dir).ok()?;
    sheet.save(&path).ok()?;
    Some(path)
}

#[cfg(test)]
mod sheet_tests {
    use super::*;

    fn picture(dir: &Path, name: &str) -> PathBuf {
        let path = dir.join(name);
        RgbaImage::from_pixel(320, 240, Rgba([90, 90, 200, 255]))
            .save(&path)
            .expect("fixture");
        path
    }

    fn temp(label: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("filesquirrel-sheet-{label}-{nanos}"));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_sheet_is_a_square_grid_of_prints_on_one_board() {
        let dir = temp("grid");
        let sources: Vec<PathBuf> = (0..5).map(|i| picture(&dir, &format!("{i}.png"))).collect();
        let names: Vec<String> = (0..5).map(|i| format!("{i}.png")).collect();
        let sheet = compose_sheet(&sources, 132, &names).expect("sheet");
        // Five prints are a 3 x 2 grid, each cell 132 + 2 * 8 wide and
        // 99 + 8 + 22 high, with the board's gap round and between.
        let cell_w = 132 + 16;
        let cell_h = 99 + 8 + 22;
        let gap = 9;
        assert_eq!(sheet.width(), 3 * cell_w + gap * 4);
        assert_eq!(sheet.height(), 2 * cell_h + gap * 3);
        assert_eq!(*sheet.get_pixel(0, 0), PAPER);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn the_sheet_is_cached_and_a_new_picture_makes_a_new_one() {
        let dir = temp("cache");
        let cache = dir.join("cache");
        let first = picture(&dir, "a.png");
        let names = vec!["a.png".to_string()];
        let a = cached_sheet(&cache, &[first.clone()], 132, &names).expect("sheet");
        let again = cached_sheet(&cache, &[first.clone()], 132, &names).expect("cached");
        assert_eq!(a, again);
        let second = picture(&dir, "b.png");
        let names = vec!["a.png".to_string(), "b.png".to_string()];
        let with_b = cached_sheet(&cache, &[first, second], 132, &names).expect("new sheet");
        assert_ne!(a, with_b);
        std::fs::remove_dir_all(&dir).ok();
    }
}
