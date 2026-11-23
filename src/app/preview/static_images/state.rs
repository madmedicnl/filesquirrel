use super::{
    StaticImageKey, StaticImageOverlayMode, StaticImageOverlayRequest, image_target_height_px,
    image_target_width_px, static_image_detail_label,
};
use crate::app::App;
use crate::filesystem::Entry;
use crate::preview::images::{
    STATIC_IMAGE_SOURCE_PASSTHROUGH_MAX_BYTES, StaticImageFormat, static_image_can_prepare_inline,
    static_image_format_for_cached_path, static_image_format_for_path,
};
use crate::preview::{self, PreviewLoadState};
use crate::terminal_images::{ImageProtocol, command_exists};
use ratatui::layout::Rect;
use std::time::{Duration, Instant};

impl App {
    fn current_page_preview_visual_active(&self) -> bool {
        self.preview
            .state
            .content
            .preview_visual
            .as_ref()
            .is_some_and(|visual| visual.kind == preview::PreviewVisualKind::PageImage)
    }

    pub(crate) fn process_image_preview_timers(&mut self) -> bool {
        let Some(ready_at) = self.preview.image.activation_ready_at else {
            return false;
        };
        if Instant::now() < ready_at {
            return false;
        }
        self.preview.image.activation_ready_at = None;
        self.active_static_image_overlay_request().is_some()
            || self.active_preview_visual_overlay_request().is_some()
    }

    pub(crate) fn pending_image_preview_timer(&self) -> Option<Duration> {
        self.preview
            .image
            .activation_ready_at
            .map(|ready_at| ready_at.saturating_duration_since(Instant::now()))
    }

    pub(crate) fn preview_prefers_static_image_surface(&self) -> bool {
        let Some(request) = self.active_static_image_overlay_request() else {
            return false;
        };
        !self
            .preview
            .image
            .failed_images
            .contains(&StaticImageKey::from_request(&request))
    }

    pub(crate) fn preview_surface_visible_for_images(&self) -> bool {
        self.preview.visible || self.duplicate_preview_rendered()
    }

    pub(crate) fn preview_will_use_static_image_surface_after_layout(&self) -> bool {
        self.preview_surface_visible_for_images()
            && self.terminal_image_overlay_available()
            && self
                .active_preview_entry()
                .is_some_and(|entry| static_image_detail_label(&entry).is_some())
    }

    pub(crate) fn static_image_preview_header_detail(&self) -> Option<String> {
        let request = self.active_static_image_overlay_request()?;
        let dimensions = self
            .preview
            .image
            .dimensions
            .get(&StaticImageKey::from_request(&request))
            .copied()?;
        Some(format!("{}x{}", dimensions.width_px, dimensions.height_px))
    }

    pub(crate) fn should_defer_static_image_preview(&self, entry: &Entry) -> bool {
        static_image_detail_label(entry).is_some() && self.preview_prefers_static_image_surface()
    }

    pub(crate) fn sixel_static_image_preview_for_entry(&self, entry: &Entry) -> bool {
        self.preview.terminal_images.protocol == ImageProtocol::Sixel
            && static_image_detail_label(entry).is_some()
    }

    pub(crate) fn static_image_preview_detail(&self, entry: &Entry) -> Option<&'static str> {
        static_image_detail_label(entry)
    }

    pub(crate) fn static_image_overlay_placeholder_message(&self) -> Option<String> {
        if !self.preview_prefers_static_image_surface() || self.preview_uses_image_overlay() {
            return None;
        }

        let request = self.active_static_image_overlay_request()?;
        let key = StaticImageKey::from_request(&request);
        if self.preview.image.failed_images.contains(&key) {
            return Some("Image preview unavailable".to_string());
        }
        if !self.image_selection_activation_ready() {
            return None;
        }
        if self.static_image_can_display_directly_now(&request) {
            return None;
        }
        None
    }

    pub(crate) fn active_static_image_overlay_request(&self) -> Option<StaticImageOverlayRequest> {
        // The contact sheet is one picture of many: it goes to the pane like any
        // other still image, at the pane's own size.
        if let Some(sheet) = &self.contact_sheet
            && let Some(area) = self.input.screen_regions.preview_content_area
            && area.width > 0
            && area.height > 0
            && let Ok(meta) = std::fs::metadata(sheet)
        {
            let window = self.cached_terminal_window();
            return Some(StaticImageOverlayRequest {
                path: sheet.clone(),
                size: meta.len(),
                modified: meta.modified().ok(),
                area,
                target_width_px: image_target_width_px(area, window),
                target_height_px: image_target_height_px(area, window),
                mode: StaticImageOverlayMode::FullPane,
                force_render_to_cache: false,
                prepare_inline_payload: self.preview.terminal_images.protocol
                    == ImageProtocol::ItermInline,
            });
        }
        // In the gallery the picture belongs *in its tile*, not in the pane to
        // the right: the tile is the frame, and the print carries its own chin.
        let entry = self.active_preview_entry()?;
        self.static_image_overlay_request_for_entry(&entry)
    }

    /// Every print the gallery can show this frame: one per **visible** tile
    /// holding a static image, composed at that tile's own size and cached on
    /// disk. The wall is this list; the presenter still takes the first of it,
    /// and grows a loop when its bookkeeping grows a map.
    ///
    /// Nothing here talks to the terminal: it answers "which prints, where", so
    /// the composition and the cache can be right before anything is drawn.
    pub(crate) fn gallery_print_requests(&self) -> Vec<StaticImageOverlayRequest> {
        if self.file_browser.view_mode != crate::file_browser::ViewMode::Grid
            || !self.terminal_image_overlay_available()
        {
            return Vec::new();
        }
        let Some(cache) = dirs::cache_dir().map(|dir| dir.join("filesquirrel").join("thumbnails"))
        else {
            return Vec::new();
        };
        let window = self.cached_terminal_window();
        let mut prints = Vec::new();
        for hit in &self.input.screen_regions.entry_hits {
            let Some(entry) = self.file_browser.entries.get(hit.index) else {
                continue;
            };
            let tile = hit.rect;
            if tile.width < 6 || tile.height < 4 {
                continue;
            }
            let iterm = self.preview.terminal_images.protocol == ImageProtocol::ItermInline;

            if crate::app::preview::static_images::static_image_detail_label(entry).is_some() {
                let px = image_target_width_px(tile, window).max(64);
                if crate::thumbnails::cached(&cache, &entry.path, px, &entry.name).is_none() {
                    continue;
                }
                let path = crate::thumbnails::cache_path(&cache, &entry.path, px);
                let Ok(meta) = std::fs::metadata(&path) else {
                    continue;
                };
                prints.push(StaticImageOverlayRequest {
                    path,
                    size: meta.len(),
                    modified: meta.modified().ok(),
                    area: tile,
                    target_width_px: image_target_width_px(tile, window),
                    target_height_px: image_target_height_px(tile, window),
                    mode: StaticImageOverlayMode::FullPane,
                    force_render_to_cache: false,
                    prepare_inline_payload: iterm,
                });
                continue;
            }

            // **Not a picture: an icon, at the size of the picture area.** The
            // theme's own glyph, rasterised from a Nerd Font and cached — the
            // tile still draws its cell glyph underneath as the fallback for a
            // machine (or a terminal) with no images at all.
            let area = crate::app::preview::static_images::grid_picture_area(tile);
            if area.width < 2 || area.height < 1 {
                continue;
            }
            let width = image_target_width_px(area, window).max(8);
            let height = image_target_height_px(area, window).max(8);
            let appearance = crate::theme::resolve_browser_entry(entry);
            let rgb = crate::theme::color_rgb(appearance.color);
            let Some(path) = crate::thumbnails::icons::cached_icon(
                &cache.join("icons"),
                appearance.icon,
                rgb,
                width,
                height,
            ) else {
                continue;
            };
            let Ok(meta) = std::fs::metadata(&path) else {
                continue;
            };
            prints.push(StaticImageOverlayRequest {
                path,
                size: meta.len(),
                modified: meta.modified().ok(),
                area,
                target_width_px: width,
                target_height_px: height,
                mode: StaticImageOverlayMode::FullPane,
                force_render_to_cache: false,
                prepare_inline_payload: iterm,
            });
        }
        prints
    }

    pub(crate) fn clear_failed_static_image_state_if_needed(&mut self) {
        if let Some(entry) = self.active_preview_entry()
            && static_image_detail_label(&entry).is_none()
        {
            self.preview.image.failed_images.clear();
        }
    }

    /// A sheet is a picture *of this selection*: move the selection and it is a
    /// picture of something else, so it closes — the pane goes back to showing
    /// the file under the cursor.
    pub(crate) fn close_contact_sheet_if_selection_moved(&mut self) {
        if self.contact_sheet.is_none() {
            return;
        }
        if self.contact_sheet_at != Some(self.file_browser.selected) {
            self.contact_sheet = None;
            self.contact_sheet_at = None;
        }
    }

    pub(crate) fn sync_image_preview_selection_activation(&mut self) {
        self.preview.image.activation_ready_at = self
            .active_static_image_overlay_request()
            .or_else(|| self.active_preview_visual_overlay_request())
            .and_then(|_| {
                let ready_at = self.input.last_selection_change_at
                    + self.preview.image.selection_activation_delay;
                (Instant::now() < ready_at).then_some(ready_at)
            });
    }

    pub(crate) fn clear_image_preview_selection_activation(&mut self) {
        self.preview.image.activation_ready_at = None;
    }

    pub(crate) fn mark_static_image_failed(&mut self, request: &StaticImageOverlayRequest) {
        self.preview
            .image
            .failed_images
            .insert(StaticImageKey::from_request(request));
    }

    pub(super) fn static_image_can_display_directly_now(
        &self,
        request: &StaticImageOverlayRequest,
    ) -> bool {
        matches!(
            self.preview.terminal_images.protocol,
            ImageProtocol::KittyGraphics | ImageProtocol::KittyDirectGraphics
        ) && request.size <= STATIC_IMAGE_SOURCE_PASSTHROUGH_MAX_BYTES
            && !request.force_render_to_cache
            && static_image_format_for_cached_path(&request.path, request.size, request.modified)
                == Some(StaticImageFormat::Png)
    }

    pub(super) fn static_image_requires_prepare(
        &self,
        request: &StaticImageOverlayRequest,
    ) -> bool {
        request.prepare_inline_payload || !self.static_image_can_display_directly_now(request)
    }

    pub(super) fn magick_available(&mut self) -> bool {
        *self
            .preview
            .image
            .magick_available
            .get_or_insert_with(|| command_exists("magick"))
    }

    pub(super) fn resvg_available(&mut self) -> bool {
        *self
            .preview
            .image
            .resvg_available
            .get_or_insert_with(|| command_exists("resvg"))
    }

    pub(super) fn ffmpeg_available(&mut self) -> bool {
        *self
            .preview
            .image
            .ffmpeg_available
            .get_or_insert_with(|| command_exists("ffmpeg"))
    }

    #[cfg(test)]
    pub(crate) fn set_ffmpeg_available_for_tests(&mut self, available: bool) {
        self.preview.image.ffmpeg_available = Some(available);
    }

    pub(crate) fn image_selection_activation_ready(&self) -> bool {
        self.preview.image.activation_ready_at.is_none()
    }

    pub(crate) fn static_image_overlay_displayed(&self) -> bool {
        self.preview.image.displayed.is_some()
    }

    pub(crate) fn displayed_static_image_clear_area(&self) -> Option<Rect> {
        self.preview
            .image
            .displayed
            .as_ref()
            .map(|displayed| displayed.clear_area)
    }

    pub(crate) fn displayed_static_image_mode(&self) -> Option<StaticImageOverlayMode> {
        self.preview
            .image
            .displayed
            .as_ref()
            .map(|displayed| displayed.mode)
    }

    pub(crate) fn clear_displayed_static_image(&mut self) {
        self.preview.image.displayed = None;
        self.preview.image.displayed_excluded.clear();
    }

    pub(crate) fn preview_visual_force_render_to_cache(
        &self,
        visual: &preview::PreviewVisual,
    ) -> bool {
        if visual.kind != preview::PreviewVisualKind::PageImage {
            return false;
        }

        let Some(format) = static_image_format_for_path(&visual.path) else {
            return true;
        };
        let ffmpeg_available = self
            .preview
            .image
            .ffmpeg_available
            .unwrap_or_else(|| command_exists("ffmpeg"));
        !static_image_can_prepare_inline(visual.size, format, ffmpeg_available)
            || self.static_image_force_render_to_cache(visual.size)
    }

    pub(crate) fn displayed_static_image_matches_active(&self) -> bool {
        self.active_static_image_display_target()
            .as_ref()
            .zip(self.preview.image.displayed.as_ref())
            .is_some_and(|(active, displayed)| active == displayed)
    }

    pub(crate) fn keep_displayed_static_image_overlay_while_pending(&self) -> bool {
        let Some(displayed) = self.preview.image.displayed.as_ref() else {
            return false;
        };
        match displayed.mode {
            StaticImageOverlayMode::Inline => {
                let loading_current_page_preview = self.current_page_preview_loading_active();
                if !self.current_page_preview_visual_active() && !loading_current_page_preview {
                    return false;
                }

                if loading_current_page_preview {
                    // Keep the stale overlay only when the displayed page
                    // belongs to the same comic (i.e. page-stepping within one
                    // file).  For cross-file navigation, clear the old image
                    // immediately so the new entry's loading state is shown.
                    return self.displayed_comic_page_belongs_to_current_session();
                }

                let Some(request) = self.active_preview_visual_overlay_request_unchecked() else {
                    return false;
                };
                // Same guard for the image-prepare stage: once stage-1 has
                // completed but the page image is still being prepared, do not
                // keep a stale page from a different comic.
                if !self.displayed_comic_page_belongs_to_current_session() {
                    return false;
                }
                self.keep_displayed_static_image_request_while_pending(&request)
            }
            StaticImageOverlayMode::FullPane => self
                .active_static_image_overlay_request()
                .is_some_and(|request| {
                    self.keep_displayed_static_image_request_while_pending(&request)
                }),
        }
    }

    pub(crate) fn displayed_static_image_replaces_preview(&self) -> bool {
        self.preview
            .image
            .displayed
            .as_ref()
            .is_some_and(|displayed| displayed.mode == StaticImageOverlayMode::FullPane)
            && self.displayed_static_image_matches_active()
    }

    pub(super) fn static_image_overlay_request_for_entry(
        &self,
        entry: &Entry,
    ) -> Option<StaticImageOverlayRequest> {
        if !self.preview_surface_visible_for_images() || !self.terminal_image_overlay_available() {
            return None;
        }
        static_image_detail_label(entry)?;

        let area = self.input.screen_regions.preview_content_area?;
        if area.width == 0 || area.height == 0 {
            return None;
        }

        Some(StaticImageOverlayRequest {
            path: entry.path.clone(),
            size: entry.size,
            modified: entry.modified,
            area,
            target_width_px: image_target_width_px(area, self.cached_terminal_window()),
            target_height_px: image_target_height_px(area, self.cached_terminal_window()),
            mode: StaticImageOverlayMode::FullPane,
            force_render_to_cache: self.static_image_force_render_to_cache(entry.size),
            prepare_inline_payload: self.preview.terminal_images.protocol
                == ImageProtocol::ItermInline,
        })
    }

    /// Large PNGs must be fitted before sending them through Kitty Graphics.
    /// Unlike the iTerm path, the Kitty backends otherwise pass the original
    /// file straight to the terminal, where Konsole and Warp can block while
    /// parsing and decoding a multi-megabyte payload.
    fn static_image_force_render_to_cache(&self, size: u64) -> bool {
        self.uses_iterm_inline_protocol_inside_tmux()
            || (matches!(
                self.preview.terminal_images.protocol,
                ImageProtocol::KittyGraphics | ImageProtocol::KittyDirectGraphics
            ) && size > STATIC_IMAGE_SOURCE_PASSTHROUGH_MAX_BYTES)
    }

    fn current_page_preview_loading_active(&self) -> bool {
        self.preview
            .state
            .load_state
            .as_ref()
            .is_some_and(|load_state| {
                let loading_path = match load_state {
                    PreviewLoadState::Placeholder(path) | PreviewLoadState::Refreshing(path) => {
                        path
                    }
                };
                self.selected_entry()
                    .is_some_and(|entry| entry.path == *loading_path)
                    && (self.comic_preview_wheel_capture_active()
                        || self.epub_preview_wheel_capture_active())
            })
    }

    fn keep_displayed_static_image_request_while_pending(
        &self,
        request: &StaticImageOverlayRequest,
    ) -> bool {
        let key = StaticImageKey::from_request(request);
        if self.preview.image.failed_images.contains(&key) {
            return false;
        }
        if !self.image_selection_activation_ready() {
            return true;
        }

        self.preview.image.pending_prepares.contains(&key)
            || (self.static_image_requires_prepare(request)
                && !self.preview.image.dimensions.contains_key(&key))
    }
}
