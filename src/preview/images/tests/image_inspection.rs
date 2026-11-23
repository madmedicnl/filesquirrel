use super::*;

#[test]
fn svg_dimensions_handle_unicode_attributes_and_invalid_utf8() {
    let root = temp_path("svg-xml-encoding");
    fs::create_dir_all(&root).unwrap();
    let path = root.join("sample.svg");
    fs::write(
        &path,
        "<!--日本語--><svg title=\"café &amp; 日本語\" width=\"&#54;40\" height=\"480\"/>",
    )
    .unwrap();
    let dimensions = read_svg_dimensions(&path).unwrap();
    assert_eq!((dimensions.width_px, dimensions.height_px), (640, 480));
    fs::write(&path, b"<!--\xff--><svg width=\"640\" height=\"480\"/>").unwrap();
    assert!(read_svg_dimensions(&path).is_none());
    fs::remove_dir_all(root).unwrap();
}

use std::{
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

fn temp_path(label: &str) -> PathBuf {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system time should be after unix epoch")
        .as_nanos();
    std::env::temp_dir().join(format!("filesquirrel-static-image-format-{label}-{unique}"))
}

#[test]
fn static_image_format_recognizes_heif_extensions() {
    for path in [Path::new("photo.heic"), Path::new("photo.heif")] {
        assert_eq!(
            static_image_format_for_path(path),
            Some(StaticImageFormat::Heif)
        );
    }
}

#[test]
fn static_image_format_sniffs_collision_suffixed_jpeg_path() {
    let root = temp_path("jpeg-collision-suffix");
    fs::create_dir_all(&root).expect("failed to create temp root");
    let path = root.join("photo.jpeg.2");
    fs::write(&path, [0xff, 0xd8, 0xff, 0xdb]).expect("failed to write jpeg signature");

    assert_eq!(
        static_image_format_for_path(&path),
        Some(StaticImageFormat::Jpeg)
    );

    fs::remove_dir_all(root).expect("failed to remove temp root");
}

/// **A DDS texture is an image here.** Game textures (DXT1/3/5, and plain RGBA)
/// are what `image`'s DDS decoder reads, and the preview, the thumbnail and the
/// gallery's print all key off this label — so the label is the whole of
/// "DDS works".
#[test]
fn a_dds_texture_is_recognised_and_decoded() {
    let root = temp_path("dds-texture");
    fs::create_dir_all(&root).unwrap();
    let path = root.join("wall.dds");
    fs::write(&path, tiny_dxt1_dds()).unwrap();

    let entry = crate::filesystem::Entry {
        path: path.clone(),
        name: "wall.dds".into(),
        name_key: "wall.dds".into(),
        kind: crate::filesystem::EntryKind::File,
        size: 148,
        modified: None,
        ..Default::default()
    };
    assert_eq!(static_image_detail_label(&entry), Some("DDS texture"));
    assert_eq!(static_image_format_for_entry(&entry), Some(StaticImageFormat::Dds));

    // The decoder itself: a 4×4 DXT1 block of one colour.
    let decoded = image::open(&path).expect("the DDS decoder read the file");
    assert_eq!((decoded.width(), decoded.height()), (4, 4));

    // And the print the gallery needs, composed from it.
    let cache = root.join("cache");
    assert!(crate::thumbnails::cached(&cache, &path, 64, "wall.dds").is_some());

    fs::remove_dir_all(root).unwrap();
}

/// A 4×4 DXT1 texture: the smallest legal DDS.
///
/// One 8-byte BC1 block with both endpoints white, so every pixel is white —
/// enough to prove the container, the header and the decoder agree.
fn tiny_dxt1_dds() -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(b"DDS ");
    out.extend_from_slice(&124u32.to_le_bytes()); // dwSize
    out.extend_from_slice(&0x0008_1007u32.to_le_bytes()); // caps|height|width|pixelformat|linearsize
    out.extend_from_slice(&4u32.to_le_bytes()); // height
    out.extend_from_slice(&4u32.to_le_bytes()); // width
    out.extend_from_slice(&8u32.to_le_bytes()); // pitch/linear size: one BC1 block
    out.extend_from_slice(&0u32.to_le_bytes()); // depth
    out.extend_from_slice(&0u32.to_le_bytes()); // mipmaps
    out.extend_from_slice(&[0u8; 44]); // reserved
    // DDS_PIXELFORMAT
    out.extend_from_slice(&32u32.to_le_bytes()); // dwSize
    out.extend_from_slice(&0x4u32.to_le_bytes()); // DDPF_FOURCC
    out.extend_from_slice(b"DXT1");
    out.extend_from_slice(&[0u8; 20]); // bit count and masks, unused for fourcc
    out.extend_from_slice(&0x1000u32.to_le_bytes()); // DDSCAPS_TEXTURE
    out.extend_from_slice(&[0u8; 16]); // caps2..4 and reserved2
    // The block: colour0 white, colour1 black, every index 0.
    out.extend_from_slice(&0xffffu16.to_le_bytes());
    out.extend_from_slice(&0x0000u16.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out
}
