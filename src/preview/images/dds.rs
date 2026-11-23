//! DirectDraw Surface textures — what game mods ship their artwork in.
//!
//! `image`'s DDS decoder reads DXT1/3/5 and nothing else, which on the
//! operator's own collection of 23,300 Fallout textures covered 62% of them: the
//! rest are **BC5 normal maps** (`FourCC` `BC5U` / `ATI2`) and **BC7** (a DX10
//! header naming format 98/99). So the container is parsed here (`ddsfile`) and
//! the blocks decoded here (`bcdec_rs`), which between them cover every BC
//! format these files use.
//!
//! Two things this deliberately does not do:
//!
//! - **No mip chain.** Only the top level is read: a preview at 400 points does
//!   not want mip 7, and decoding the chain would cost memory for nothing.
//! - **No BC6H.** It is HDR, the tone mapping would be a choice of ours rather
//!   than the file's, and no texture in the collection uses it.
//!
//! A normal map is drawn as it is stored: X in red, Y in green, and Z
//! reconstructed so it reads as the familiar pale blue rather than a black
//! square with two odd channels.

use std::io::Cursor;
use std::path::Path;

use image::{DynamicImage, Rgba, RgbaImage};

/// The block formats `bcdec_rs` decodes for us.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Blocks {
    Bc1,
    Bc2,
    Bc3,
    Bc4,
    Bc5,
    Bc7,
}

impl Blocks {
    /// Bytes of compressed data one 4×4 block takes.
    fn block_bytes(self) -> usize {
        match self {
            Blocks::Bc1 | Blocks::Bc4 => 8,
            Blocks::Bc2 | Blocks::Bc3 | Blocks::Bc5 | Blocks::Bc7 => 16,
        }
    }
}

/// Whether `path` is a DDS by its magic, not by its name.
pub(crate) fn looks_like_dds(path: &Path) -> bool {
    let Ok(bytes) = std::fs::read(path) else {
        return false;
    };
    bytes.starts_with(b"DDS ")
}

/// The decoded top level as an RGBA image, or `None` for a format this does not
/// read (and for a file that will not parse).
pub(crate) fn decode(path: &Path) -> Option<DynamicImage> {
    let bytes = std::fs::read(path).ok()?;
    let dds = ddsfile::Dds::read(Cursor::new(&bytes)).ok()?;
    let (width, height) = (dds.get_width(), dds.get_height());
    if width == 0 || height == 0 {
        return None;
    }
    // The pixel data starts after the fixed header and, for a DX10 file, after
    // its twenty-byte extension. Read straight out of the file rather than
    // through `ddsfile::get_data`, which refuses a FourCC it does not know —
    // and BC5 is one it does not.
    let header_len = 4 + 124 + if dds.header10.is_some() { 20 } else { 0 };
    let data = bytes.get(header_len..)?;
    let image = match block_kind(&dds) {
        Some(kind) => decode_blocks(kind, width, height, data)?,
        None => decode_uncompressed(&dds, width, height, data)?,
    };
    Some(DynamicImage::ImageRgba8(image))
}

/// The size in pixels, straight out of the header — a preview asks for this
/// before it decodes anything.
pub(crate) fn dimensions(path: &Path) -> Option<(u32, u32)> {
    let bytes = std::fs::read(path).ok()?;
    let dds = ddsfile::Dds::read(Cursor::new(&bytes)).ok()?;
    let (width, height) = (dds.get_width(), dds.get_height());
    (width > 0 && height > 0).then_some((width, height))
}

fn block_kind(dds: &ddsfile::Dds) -> Option<Blocks> {
    use ddsfile::DxgiFormat as D;
    if let Some(h) = &dds.header10 {
        return match h.dxgi_format {
            D::BC1_Typeless | D::BC1_UNorm | D::BC1_UNorm_sRGB => Some(Blocks::Bc1),
            D::BC2_Typeless | D::BC2_UNorm | D::BC2_UNorm_sRGB => Some(Blocks::Bc2),
            D::BC3_Typeless | D::BC3_UNorm | D::BC3_UNorm_sRGB => Some(Blocks::Bc3),
            D::BC4_Typeless | D::BC4_UNorm => Some(Blocks::Bc4),
            D::BC5_Typeless | D::BC5_UNorm => Some(Blocks::Bc5),
            D::BC7_UNorm | D::BC7_UNorm_sRGB => Some(Blocks::Bc7),
            _ => None,
        };
    }
    match dds.header.spf.fourcc.as_ref()?.0 {
        ddsfile::FourCC::DXT1 => Some(Blocks::Bc1),
        ddsfile::FourCC::DXT2 | ddsfile::FourCC::DXT3 => Some(Blocks::Bc2),
        ddsfile::FourCC::DXT4 | ddsfile::FourCC::DXT5 => Some(Blocks::Bc3),
        ddsfile::FourCC::ATI1 => Some(Blocks::Bc4),
        ddsfile::FourCC::ATI2 => Some(Blocks::Bc5),
        // "BC5U", which ddsfile has no constant for.
        // "BC5U", little-endian in the file like ddsfile's own constants.
        0x5535_4342 => Some(Blocks::Bc5),
        _ => None,
    }
}

fn decode_blocks(kind: Blocks, width: u32, height: u32, data: &[u8]) -> Option<RgbaImage> {
    let block_bytes = kind.block_bytes();
    let blocks_x = width.div_ceil(4) as usize;
    let blocks_y = height.div_ceil(4) as usize;
    let needed = blocks_x * blocks_y * block_bytes;
    if data.len() < needed {
        return None;
    }
    let mut out = RgbaImage::new(width, height);
    // One decoded block, always RGBA8.
    let mut block = [0u8; 4 * 4 * 4];
    // BC5 gives two channels; the third is reconstructed for the picture.
    let mut two_channel = [0u8; 4 * 4 * 2];
    for by in 0..blocks_y {
        for bx in 0..blocks_x {
            let at = (by * blocks_x + bx) * block_bytes;
            let src = &data[at..at + block_bytes];
            let pixels: &[u8] = match kind {
                Blocks::Bc1 => {
                    bcdec_rs::bc1(src, &mut block, 4 * 4);
                    &block
                }
                Blocks::Bc2 => {
                    bcdec_rs::bc2(src, &mut block, 4 * 4);
                    &block
                }
                Blocks::Bc3 => {
                    bcdec_rs::bc3(src, &mut block, 4 * 4);
                    &block
                }
                Blocks::Bc7 => {
                    bcdec_rs::bc7(src, &mut block, 4 * 4);
                    &block
                }
                Blocks::Bc4 => {
                    bcdec_rs::bc4(src, &mut two_channel, 4, false);
                    for i in 0..16 {
                        let l = two_channel[i];
                        block[i * 4..i * 4 + 4].copy_from_slice(&[l, l, l, 255]);
                    }
                    &block
                }
                Blocks::Bc5 => {
                    bcdec_rs::bc5(src, &mut two_channel, 4 * 2, false);
                    for i in 0..16 {
                        let (x, y) = (two_channel[i * 2], two_channel[i * 2 + 1]);
                        block[i * 4..i * 4 + 4].copy_from_slice(&[x, y, normal_z(x, y), 255]);
                    }
                    &block
                }
            };
            blit_block(&mut out, bx as u32, by as u32, pixels);
        }
    }
    Some(out)
}

/// The blue channel of a two-channel normal map, from its X and Y.
///
/// Stored as unsigned bytes, so the signed value is `b/127.5 - 1`. Clamped at
/// zero: a shader does the same, and the alternative is a NaN ring where the
/// vector points along the surface.
fn normal_z(x: u8, y: u8) -> u8 {
    let fx = f32::from(x) / 127.5 - 1.0;
    let fy = f32::from(y) / 127.5 - 1.0;
    let z = (1.0 - fx * fx - fy * fy).max(0.0).sqrt();
    ((z * 127.5 + 127.5).clamp(0.0, 255.0)) as u8
}

fn blit_block(out: &mut RgbaImage, bx: u32, by: u32, pixels: &[u8]) {
    for row in 0..4u32 {
        for col in 0..4u32 {
            let (x, y) = (bx * 4 + col, by * 4 + row);
            if x >= out.width() || y >= out.height() {
                continue;
            }
            let i = ((row * 4 + col) * 4) as usize;
            out.put_pixel(x, y, Rgba([pixels[i], pixels[i + 1], pixels[i + 2], pixels[i + 3]]));
        }
    }
}

/// Uncompressed DDS: a bit count and four channel masks, which is how the
/// "plain RGBA" textures are stored.
fn decode_uncompressed(
    dds: &ddsfile::Dds,
    width: u32,
    height: u32,
    data: &[u8],
) -> Option<RgbaImage> {
    let pf = &dds.header.spf;
    let bits = pf.rgb_bit_count?;
    let mut out = RgbaImage::new(width, height);
    match bits {
        24 | 32 => {}
        _ => return None,
    }
    let bytes_per_pixel = (bits / 8) as usize;
    let (rm, gm, bm) = (pf.r_bit_mask?, pf.g_bit_mask?, pf.b_bit_mask?);
    let am = pf.a_bit_mask.unwrap_or(0);
    let channel = |value: u32, mask: u32| -> u8 {
        if mask == 0 {
            return 255;
        }
        let shift = mask.trailing_zeros();
        let max = mask >> shift;
        let v = (value & mask) >> shift;
        ((u64::from(v) * 255 + u64::from(max) / 2) / u64::from(max)) as u8
    };
    for y in 0..height {
        for x in 0..width {
            let at = (y as usize * width as usize + x as usize) * bytes_per_pixel;
            if at + bytes_per_pixel > data.len() {
                return Some(out);
            }
            let value = match bytes_per_pixel {
                4 => u32::from_le_bytes([data[at], data[at + 1], data[at + 2], data[at + 3]]),
                _ => {
                    u32::from_le_bytes([data[at], data[at + 1], data[at + 2], 0]) & 0x00ff_ffff
                }
            };
            out.put_pixel(
                x,
                y,
                Rgba([
                    channel(value, rm),
                    channel(value, gm),
                    channel(value, bm),
                    if am == 0 { 255 } else { channel(value, am) },
                ]),
            );
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A DDS header for a 4×4 texture in `fourcc`, with one block of data.
    fn dds(fourcc: [u8; 4], data: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(b"DDS ");
        out.extend_from_slice(&124u32.to_le_bytes());
        out.extend_from_slice(&0x0008_1007u32.to_le_bytes());
        out.extend_from_slice(&4u32.to_le_bytes());
        out.extend_from_slice(&4u32.to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&[0u8; 44]);
        out.extend_from_slice(&32u32.to_le_bytes());
        out.extend_from_slice(&0x4u32.to_le_bytes());
        out.extend_from_slice(&fourcc);
        out.extend_from_slice(&[0u8; 20]);
        out.extend_from_slice(&0x1000u32.to_le_bytes());
        out.extend_from_slice(&[0u8; 16]);
        out.extend_from_slice(data);
        out
    }

    fn write_tmp(name: &str, bytes: &[u8]) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join("filesquirrel-dds-tests");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(name);
        std::fs::write(&path, bytes).unwrap();
        path
    }

    #[test]
    fn a_dxt1_block_decodes_to_its_colour() {
        // Both endpoints white, every index 0.
        let mut block = Vec::new();
        block.extend_from_slice(&0xffffu16.to_le_bytes());
        block.extend_from_slice(&0x0000u16.to_le_bytes());
        block.extend_from_slice(&0u32.to_le_bytes());
        let path = write_tmp("white-dxt1.dds", &dds(*b"DXT1", &block));
        let image = decode(&path).expect("DXT1 decodes");
        assert_eq!((image.width(), image.height()), (4, 4));
        assert_eq!(image.to_rgba8().get_pixel(0, 0), &Rgba([255, 255, 255, 255]));
        assert_eq!(dimensions(&path), Some((4, 4)));
    }

    #[test]
    fn a_bc5_normal_map_gets_its_third_channel_back() {
        // Both blocks: endpoints 128/129 with all indices 0 -> a flat mid-grey
        // pair, which reconstructs to a pale blue.
        let mut block = Vec::new();
        for _ in 0..2 {
            block.push(128);
            block.push(129);
            block.extend_from_slice(&[0u8; 6]);
        }
        let path = write_tmp("flat-bc5.dds", &dds(*b"BC5U", &block));
        let image = decode(&path).expect("BC5U decodes");
        let px = image.to_rgba8().get_pixel(1, 1).0;
        assert!(px[0].abs_diff(px[1]) <= 2, "the two stored channels should match: {px:?}");
        assert!(px[2] > 200, "the reconstructed Z should be near full: {px:?}");
        assert_eq!(px[3], 255);
    }

    #[test]
    fn the_magic_is_what_decides_and_a_non_dds_is_refused() {
        let path = write_tmp("not-a-texture.dds", b"not a dds at all");
        assert!(!looks_like_dds(&path));
        assert!(decode(&path).is_none());
    }

    #[test]
    fn a_dimensions_read_does_not_decode_the_blocks() {
        // A header whose data is too short to decode still answers its size.
        let mut bytes = dds(*b"DXT1", &[]);
        bytes.truncate(128);
        let path = write_tmp("header-only.dds", &bytes);
        assert_eq!(dimensions(&path), Some((4, 4)));
        assert!(decode(&path).is_none(), "no block data, so no picture");
    }
}
