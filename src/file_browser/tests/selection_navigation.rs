use super::super::FileBrowserState;
use super::super::ViewMode;
use crate::filesystem::Entry;
use std::path::PathBuf;

#[test]
fn startup_view_mode_defaults_to_list() {
    assert_eq!(ViewMode::from_start_in_grid(false), ViewMode::List);
}

#[test]
fn startup_view_mode_can_start_in_grid() {
    assert_eq!(ViewMode::from_start_in_grid(true), ViewMode::Grid);
}
