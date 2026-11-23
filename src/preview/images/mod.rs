mod dds;
mod heif;
mod image_cache;
mod image_inspection;
mod image_preparation;
mod image_preview;
mod image_rendering;

pub(crate) use self::image_inspection::{
    StaticImageFormat, read_raster_dimensions, static_image_detail_label,
    static_image_format_for_cached_path, static_image_format_for_path,
};
pub(crate) use self::image_preparation::{
    ImagePrepareRequest, PreparedStaticImageAsset, STATIC_IMAGE_SOURCE_PASSTHROUGH_MAX_BYTES,
    SixelDcsKey, SixelPrepareConfig, StaticImageKey, prepare_static_image_asset,
    static_image_can_prepare_inline, static_image_supports_iterm_source_passthrough,
};
pub(super) use self::image_preview::build_image_preview;
#[cfg(test)]
pub(crate) use self::image_rendering::ffmpeg_raster_render_args;

/// Decode a still picture: a DDS through its own reader, everything else the
/// way it always was.
///
/// The one place the two decoders meet, so the preview pane, the thumbnails and
/// the gallery's prints cannot disagree about which files they can draw.
pub(crate) fn decode_static_image(path: &std::path::Path) -> Option<image::DynamicImage> {
    if dds::looks_like_dds(path)
        && let Some(image) = dds::decode(path)
    {
        return Some(image);
    }
    image::open(path).ok()
}

/// A still picture's size in pixels, without decoding its pixels.
pub(crate) fn raster_dimensions(path: &std::path::Path) -> Option<(u32, u32)> {
    if dds::looks_like_dds(path) {
        return dds::dimensions(path);
    }
    image::ImageReader::open(path).ok()?.with_guessed_format().ok()?.into_dimensions().ok()
}
pub(crate) use self::image_rendering::{image_target_height_px, image_target_width_px};
