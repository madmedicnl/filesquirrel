use super::{
    DirectoryCountViewport, DirectoryHistory, DirectoryItemCountKey, DirectoryRuntime,
    DirectoryViewMemory, LocalFilter, SelectedPaths, ViewMode, git_status::GitStatusState,
    item_dragging::ItemDragState,
};
use crate::filesystem::{Entry, SortMode};
use std::{
    collections::{HashMap, HashSet, VecDeque},
    path::PathBuf,
    time::Instant,
};

pub(crate) struct FileBrowserState {
    pub(crate) folder_sizes: super::folder_sizes::FolderSizes,
    pub(crate) cwd: PathBuf,
    pub(crate) entries: Vec<Entry>,
    pub(crate) unfiltered_entries: Vec<Entry>,
    pub(crate) local_filter: LocalFilter,
    pub(crate) selected: usize,
    pub(crate) scroll_row: usize,
    pub(crate) view_mode: ViewMode,
    pub(crate) zoom_level: u8,
    pub(crate) sort_mode: SortMode,
    pub(crate) show_hidden: bool,
    /// True when the loaded directory is the trash folder.
    /// Set when the directory snapshot completes.
    pub(crate) in_trash: bool,
    pub(crate) directory_history: DirectoryHistory,
    pub(crate) selected_paths: SelectedPaths,
    pub(crate) directory_item_count_cache: HashMap<DirectoryItemCountKey, Option<usize>>,
    pub(crate) directory_item_count_order: VecDeque<DirectoryItemCountKey>,
    pub(crate) directory_count_viewport: Option<DirectoryCountViewport>,
    pub(crate) directory_item_count_ready_at: Option<Instant>,
    pub(crate) directory_view_memory: HashMap<PathBuf, DirectoryViewMemory>,
    pub(crate) directory_runtime: DirectoryRuntime,
    pub(super) git_status: GitStatusState,
    pub(super) item_drag: ItemDragState,
    /// Tree mode: `entries` is the flattened tree and these give indentation.
    pub(crate) tree_view: bool,
    pub(crate) tree_expanded: HashSet<PathBuf>,
    pub(crate) tree_depths: Vec<usize>,
    pub(crate) tree_root_entries: Vec<Entry>,
}

impl FileBrowserState {
    pub(crate) fn new(
        cwd: PathBuf,
        start_in_grid: bool,
        zoom_level: u8,
        show_hidden: bool,
    ) -> Self {
        Self {
            folder_sizes: super::folder_sizes::FolderSizes::default(),
            cwd,
            entries: Vec::new(),
            unfiltered_entries: Vec::new(),
            local_filter: LocalFilter::default(),
            selected: 0,
            scroll_row: 0,
            view_mode: ViewMode::from_start_in_grid(start_in_grid),
            zoom_level,
            sort_mode: SortMode::Name,
            show_hidden,
            in_trash: false,
            directory_history: DirectoryHistory::default(),
            selected_paths: SelectedPaths::default(),
            directory_item_count_cache: HashMap::new(),
            directory_item_count_order: VecDeque::new(),
            directory_count_viewport: None,
            directory_item_count_ready_at: None,
            directory_view_memory: HashMap::new(),
            directory_runtime: DirectoryRuntime::new(),
            git_status: GitStatusState::new(),
            item_drag: ItemDragState::default(),
            tree_view: false,
            tree_expanded: HashSet::new(),
            tree_depths: Vec::new(),
            tree_root_entries: Vec::new(),
        }
    }

    /// A second pane starts as a copy of the current listing: both panes show
    /// the directory the operator was in, and either can navigate independently
    /// afterwards. Runtime state (watcher, pending loads, counters) belongs to
    /// the active pane and is deliberately not copied.
    pub(crate) fn fork_for_commander(&self) -> Self {
        let mut fork = Self::new(
            self.cwd.clone(),
            self.view_mode == ViewMode::Grid,
            self.zoom_level,
            self.show_hidden,
        );
        fork.entries = self.entries.clone();
        fork.unfiltered_entries = self.unfiltered_entries.clone();
        fork.local_filter = self.local_filter.clone();
        fork.selected = self.selected;
        fork.scroll_row = self.scroll_row;
        fork.sort_mode = self.sort_mode;
        fork.in_trash = self.in_trash;
        fork.selected_paths = self.selected_paths.clone();
        fork.tree_view = self.tree_view;
        fork.tree_expanded = self.tree_expanded.clone();
        fork.tree_depths = self.tree_depths.clone();
        fork.tree_root_entries = self.tree_root_entries.clone();
        fork
    }

    pub(crate) fn selected_entry(&self) -> Option<&Entry> {
        self.entries.get(self.selected)
    }
}
