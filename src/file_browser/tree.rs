//! The file-column tree mode. The browser's flat directory listing is the
//! root; expanded directories are inserted beneath their parent as additional
//! rows. `entries` therefore remains the one list every existing action reads,
//! while `tree_depths` carries the indentation the renderer needs.

use std::path::PathBuf;

use crate::filesystem::{Entry, load_directory_snapshot};

use super::{FileBrowserState, ViewMode};

impl FileBrowserState {
    pub(crate) fn toggle_tree_view(&mut self) {
        if self.tree_view {
            self.leave_tree_view();
        } else {
            self.enter_tree_view();
        }
    }

    fn enter_tree_view(&mut self) {
        self.tree_root_entries = if self.unfiltered_entries.is_empty() {
            self.entries.clone()
        } else {
            self.unfiltered_entries.clone()
        };
        self.tree_expanded.clear();
        self.tree_view = true;
        self.view_mode = ViewMode::List;
        self.rebuild_tree_rows();
    }

    fn leave_tree_view(&mut self) {
        let selected = self.selected_entry().map(|entry| entry.path.clone());
        self.tree_view = false;
        self.entries = self.tree_root_entries.clone();
        self.unfiltered_entries = self.tree_root_entries.clone();
        self.tree_depths.clear();
        self.tree_expanded.clear();
        self.restore_selected_path(selected);
    }

    pub(crate) fn rebuild_tree_rows(&mut self) {
        let selected = self.selected_entry().map(|entry| entry.path.clone());
        let mut rows = Vec::new();
        let mut depths = Vec::new();
        self.collect_tree_rows(&self.tree_root_entries, 0, &mut rows, &mut depths);
        self.entries = rows;
        self.tree_depths = depths;
        self.restore_selected_path(selected);
    }

    fn collect_tree_rows(
        &self,
        entries: &[Entry],
        depth: usize,
        rows: &mut Vec<Entry>,
        depths: &mut Vec<usize>,
    ) {
        for entry in entries {
            rows.push(entry.clone());
            depths.push(depth);
            if entry.is_dir() && self.tree_expanded.contains(&entry.path) {
                let Ok(snapshot) = load_directory_snapshot(
                    &entry.path,
                    self.show_hidden,
                    self.sort_mode,
                    crate::config::ui().folders_first,
                ) else {
                    continue;
                };
                self.collect_tree_rows(&snapshot.entries, depth + 1, rows, depths);
            }
        }
    }

    fn restore_selected_path(&mut self, selected: Option<PathBuf>) {
        self.selected = selected
            .and_then(|path| self.entries.iter().position(|entry| entry.path == path))
            .unwrap_or(0)
            .min(self.entries.len().saturating_sub(1));
        self.scroll_row = self
            .scroll_row
            .min(self.entries.len().saturating_sub(1));
    }

    /// Enter/Right on a directory expands it; Enter again collapses it.
    pub(crate) fn activate_tree_entry(&mut self) -> bool {
        let Some(entry) = self.selected_entry().cloned() else {
            return false;
        };
        if !entry.is_dir() {
            return false;
        }
        if !self.tree_expanded.remove(&entry.path) {
            self.tree_expanded.insert(entry.path.clone());
        }
        self.rebuild_tree_rows();
        self.select_tree_path(&entry.path);
        true
    }

    /// Right on a directory only opens it; on an open directory it is a no-op.
    pub(crate) fn expand_tree_entry(&mut self) -> bool {
        let Some(entry) = self.selected_entry().cloned() else {
            return false;
        };
        if !entry.is_dir() || !self.tree_expanded.insert(entry.path.clone()) {
            return false;
        }
        self.rebuild_tree_rows();
        self.select_tree_path(&entry.path);
        true
    }

    /// Left closes an open directory, otherwise selects its parent row.
    pub(crate) fn collapse_or_parent_tree_entry(&mut self) -> bool {
        let Some(entry) = self.selected_entry().cloned() else {
            return false;
        };
        if entry.is_dir() && self.tree_expanded.remove(&entry.path) {
            self.rebuild_tree_rows();
            self.select_tree_path(&entry.path);
            return true;
        }
        let Some(parent) = entry.path.parent() else {
            return false;
        };
        if let Some(index) = self.entries.iter().position(|row| row.path == parent) {
            self.selected = index;
            self.scroll_to_selection();
            return true;
        }
        false
    }

    fn select_tree_path(&mut self, path: &std::path::Path) {
        if let Some(index) = self.entries.iter().position(|entry| entry.path == path) {
            self.selected = index;
            self.scroll_to_selection();
        }
    }

    fn scroll_to_selection(&mut self) {
        // Keep the selected row inside the view; the renderer owns the exact
        // page size, so this only prevents an index far below the view.
        if self.selected < self.scroll_row {
            self.scroll_row = self.selected;
        }
    }
}
