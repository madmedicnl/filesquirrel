use super::super::{App, SearchScope};
use crate::background_jobs::job_requests::SearchRequest;
use crate::file_browser::{DirectoryHistoryMode, DirectoryLoadCompletion};
use crate::fuzzy_finder::SearchRow;
use anyhow::Result;
use std::{ffi::OsStr, path::PathBuf, sync::Arc};

impl App {
    pub fn search_is_open(&self) -> bool {
        self.fuzzy_finder.search.is_some()
    }

    pub fn search_query(&self) -> &str {
        self.fuzzy_finder
            .search
            .as_ref()
            .map(|search| search.query.as_str())
            .unwrap_or("")
    }

    pub fn search_match_count(&self) -> usize {
        self.fuzzy_finder
            .search
            .as_ref()
            .map_or(0, crate::fuzzy_finder::SearchState::match_count)
    }

    pub fn search_displayed_match_count(&self) -> usize {
        self.fuzzy_finder
            .search
            .as_ref()
            .map_or(0, |search| search.matches.len())
    }

    #[cfg(test)]
    pub fn search_candidate_count(&self) -> usize {
        self.fuzzy_finder
            .search
            .as_ref()
            .map_or(0, crate::fuzzy_finder::SearchState::candidate_count)
    }

    pub fn search_scanned_count(&self) -> usize {
        self.fuzzy_finder
            .search
            .as_ref()
            .map_or(0, crate::fuzzy_finder::SearchState::scanned_count)
    }

    pub fn search_index_is_limited(&self) -> bool {
        self.fuzzy_finder
            .search
            .as_ref()
            .is_some_and(|search| search.stats.is_limited())
    }

    pub fn search_scope(&self) -> Option<SearchScope> {
        self.fuzzy_finder.search.as_ref().map(|search| search.scope)
    }

    pub fn search_is_loading(&self) -> bool {
        self.fuzzy_finder
            .search
            .as_ref()
            .is_some_and(|search| search.loading)
    }

    pub fn search_error(&self) -> Option<&str> {
        self.fuzzy_finder
            .search
            .as_ref()
            .and_then(|search| search.error.as_deref())
    }

    pub fn search_rows(&self, max_rows: usize) -> Vec<SearchRow> {
        self.fuzzy_finder
            .search
            .as_ref()
            .map(|search| search.rows(max_rows))
            .unwrap_or_default()
    }

    pub fn search_scroll_top(&self) -> usize {
        self.fuzzy_finder
            .search
            .as_ref()
            .map_or(0, |search| search.scroll)
    }

    pub fn search_query_cursor(&self) -> usize {
        self.fuzzy_finder
            .search
            .as_ref()
            .map_or(0, crate::fuzzy_finder::SearchState::query_cursor)
    }

    /// Where a search walks from: the pane it was opened over, or — for the
    /// anywhere scope — the operator's home, which is what makes a project nine
    /// levels down a name away instead of a path away.
    pub(crate) fn search_scan_root(&self, scope: SearchScope) -> PathBuf {
        match scope {
            SearchScope::FoldersAnywhere => {
                dirs::home_dir().unwrap_or_else(|| self.file_browser.cwd.clone())
            }
            SearchScope::Files | SearchScope::Folders => self.file_browser.cwd.clone(),
        }
    }

    pub(crate) fn open_fuzzy_finder(&mut self, scope: SearchScope) -> Result<()> {
        self.close_search_overlay();
        self.overlays.help = false;
        let show_hidden = self.effective_show_hidden();
        let scan_root = self.search_scan_root(scope);
        let cached = self
            .fuzzy_finder
            .caches
            .get(&scope)
            .filter(|cache| {
                cache.cwd == scan_root
                    && cache.show_hidden == show_hidden
                    && cache.fingerprint == self.file_browser.directory_runtime.fingerprint
            })
            .map(|cache| (cache.candidates.clone(), cache.stats));
        let (candidates, stats) = cached.clone().unwrap_or_else(|| {
            (
                Arc::new(Vec::new()),
                crate::fuzzy_finder::SearchIndexStats::default(),
            )
        });
        let loading = cached.is_none();
        self.fuzzy_finder.search = Some(crate::fuzzy_finder::SearchState::new(
            scope, candidates, stats, loading,
        ));
        if loading {
            self.prewarm_search_index(scope);
        }
        self.status.clear();
        Ok(())
    }

    pub(crate) fn prewarm_search_index(&mut self, scope: SearchScope) {
        self.fuzzy_finder.token = self.fuzzy_finder.token.wrapping_add(1);
        self.fuzzy_finder.loading = true;
        self.fuzzy_finder.caches.remove(&scope);
        let request = SearchRequest {
            token: self.fuzzy_finder.token,
            cwd: self.search_scan_root(scope),
            scope,
            show_hidden: self.effective_show_hidden(),
            fingerprint: self.file_browser.directory_runtime.fingerprint,
        };
        if !self.job_scheduler.submit_search(request) {
            self.fuzzy_finder.loading = false;
            if let Some(search) = &mut self.fuzzy_finder.search {
                search.loading = false;
                search.error = Some("Search worker unavailable".to_string());
            }
        }
    }

    /// Write the sheet into the folder it was made from, under a timestamped
    /// name, so the operator has the file rather than a picture in a pane.
    pub(crate) fn save_contact_sheet(&mut self) {
        let Some(sheet) = self.contact_sheet.clone() else {
            self.status = "No contact sheet to save — press V first".to_string();
            return;
        };
        let stamp: String = {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs();
            // Local time without pulling in a timezone crate: the system's own
            // `date` is not available, so count from the epoch in UTC and name
            // the file by the operator's clock as the folder listing shows it.
            let (days, secs) = (now / 86_400, now % 86_400);
            let (h, m, s) = (secs / 3600, (secs % 3600) / 60, secs % 60);
            let (y, mo, d) = Self::civil_from_days(days as i64);
            format!("{y:04}{mo:02}{d:02}-{h:02}{m:02}{s:02}")
        };
        let target = self
            .file_browser
            .cwd
            .join(format!("contact-sheet-{stamp}.png"));
        match std::fs::copy(&sheet, &target) {
            Ok(_) => {
                self.status = format!("Contact sheet saved: {}", target.display());
            }
            Err(error) => self.status = format!("Could not save the contact sheet: {error}"),
        }
    }

    /// Days since the epoch to a civil date — the usual Howard Hinnant
    /// days-to-date, so a filename does not need a time crate.
    fn civil_from_days(z: i64) -> (i64, u32, u32) {
        let z = z + 719_468;
        let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
        let doe = (z - era * 146_097) as u64;
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let y = yoe as i64 + era * 400;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
        let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
        (if m <= 2 { y + 1 } else { y }, m, d)
    }

    /// Every picture in this folder on one sheet, as one picture — peepin's
    /// contact sheet: a near-square grid of polaroids with their names on the
    /// chins. A second press closes it.
    ///
    /// It is presented like any other still image, because that is what it is:
    /// one composed file in the cache, handed to the pane. The sheet is keyed on
    /// the folder's listing, so adding a picture makes a new one.
    pub(crate) fn toggle_contact_sheet(&mut self) {
        if self.contact_sheet.take().is_some() {
            self.status = "Contact sheet closed".to_string();
            return;
        }
        let Some(cache) = dirs::cache_dir().map(|dir| dir.join("filesquirrel").join("sheets"))
        else {
            return;
        };
        let mut sources = Vec::new();
        let mut names = Vec::new();
        for entry in &self.file_browser.entries {
            if entry.is_dir()
                || crate::app::preview::static_images::static_image_detail_label(entry).is_none()
            {
                continue;
            }
            sources.push(entry.path.clone());
            names.push(entry.name.clone());
            if sources.len() >= 96 {
                break;
            }
        }
        if sources.is_empty() {
            self.status = "No pictures in this folder".to_string();
            return;
        }
        match crate::thumbnails::cached_sheet(&cache, &sources, 220, &names) {
            Some(path) => {
                self.status = format!("Contact sheet of {} pictures", sources.len());
                self.contact_sheet = Some(path);
            }
            None => self.status = "Contact sheet could not be built".to_string(),
        }
    }

    pub(crate) fn close_search_overlay(&mut self) {
        self.fuzzy_finder.search = None;
        self.fuzzy_finder.loading = false;
        self.fuzzy_finder.token = self.fuzzy_finder.token.wrapping_add(1);
        self.job_scheduler.cancel_search();
        self.clear_wheel_scroll();
    }

    pub(crate) fn toggle_search_scope(&mut self) -> Result<()> {
        let Some(search) = &self.fuzzy_finder.search else {
            return Ok(());
        };
        // Tab switches files and folders, as the help says. The anywhere scope
        // has its own key (`F`) rather than a third stop on this cycle: a Tab
        // that walks into a home-wide scan is a Tab nobody pressed twice.
        let scope = match search.scope {
            SearchScope::Files => SearchScope::Folders,
            SearchScope::Folders => SearchScope::Files,
            SearchScope::FoldersAnywhere => SearchScope::Folders,
        };
        let query = search.query.clone();
        let cursor = search.query_cursor;
        self.open_fuzzy_finder(scope)?;
        if let Some(search) = &mut self.fuzzy_finder.search {
            search.query = query;
            search.query_cursor = cursor;
        }
        self.refresh_search_matches("");
        Ok(())
    }

    pub(crate) fn move_search_selection(&mut self, delta: isize) {
        if let Some(search) = &mut self.fuzzy_finder.search {
            search.move_selection(delta);
        }
        self.sync_search_scroll();
    }

    pub(crate) fn refresh_search_matches(&mut self, previous_query: &str) {
        if let Some(search) = &mut self.fuzzy_finder.search {
            search.refresh_matches(previous_query);
        }
        self.sync_search_scroll();
    }

    pub(crate) fn select_search_index(&mut self, index: usize) {
        if let Some(search) = &mut self.fuzzy_finder.search {
            search.select_index(index);
        }
        self.sync_search_scroll();
    }

    pub(crate) fn set_search_scrollbar_position(
        &mut self,
        index: usize,
        scroll_top: usize,
        visible_rows: usize,
    ) {
        if let Some(search) = &mut self.fuzzy_finder.search {
            search.select_index(index);
            search.scroll =
                scroll_top.min(search.matches.len().saturating_sub(visible_rows.max(1)));
        }
    }

    pub(crate) fn confirm_search_selection(&mut self) -> Result<()> {
        let Some(path) = self
            .fuzzy_finder
            .search
            .as_ref()
            .and_then(crate::fuzzy_finder::SearchState::selected_path)
        else {
            return Ok(());
        };
        self.reveal_path(path)?;
        self.close_search_overlay();
        Ok(())
    }

    pub(crate) fn sync_search_scroll(&mut self) -> bool {
        let rows_visible = self.input.screen_regions.search_rows_visible;
        self.fuzzy_finder
            .search
            .as_mut()
            .is_some_and(|search| search.sync_scroll(rows_visible))
    }

    pub(crate) fn reveal_path(&mut self, path: PathBuf) -> Result<()> {
        if path.is_dir() {
            return self.set_dir_transition(
                path,
                DirectoryHistoryMode::PushCurrent,
                None,
                DirectoryLoadCompletion::Status("Opened folder from search".to_string()),
            );
        }
        let Some(parent) = path.parent() else {
            return Ok(());
        };
        let file_name = path
            .file_name()
            .and_then(OsStr::to_str)
            .map(str::to_string)
            .unwrap_or_default();
        self.set_dir_transition(
            parent.to_path_buf(),
            DirectoryHistoryMode::PushCurrent,
            Some(path),
            DirectoryLoadCompletion::Status(format!("Located {file_name}")),
        )
    }
}
