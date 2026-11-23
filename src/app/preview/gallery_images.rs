//! The gallery's wall: **one owner of which prints are on screen**.
//!
//! The gallery draws the folder as polaroids, one per tile. The preview pane's
//! image pipeline is built for exactly one picture with one `Displayed…` record,
//! and using it per tile is what produced every artefact the operator reported:
//! prints left behind after leaving the gallery (or the folder), the previous
//! folder's pictures over this folder's names, and stale prints while the wheel
//! bursts. Clearing those up from three call sites, each conditional on
//! something else drawing first, cannot converge — see `docs/gallery.md`.
//!
//! So the wall keeps its own bookkeeping, and nothing else emits wall images:
//!
//! - a placement is `(image id, cell rectangle)`, and the **id belongs to the
//!   print** (its path, size and mtime — see
//!   [`terminal_images::wall_image_id`]), not to the tile, so the same picture
//!   re-placed is a no-op and a different picture at the same tile is a
//!   different id;
//! - once a frame the wanted prints are reconciled against what is placed:
//!   place what is new, move what only moved (the upload is the expensive half),
//!   delete what is gone **by id** — never "all of it", which is what took the
//!   pane's own picture with it;
//! - the pane's picture stays the pane's (`present_static_image_overlay`), and
//!   the two are kept apart by the `excluded` rectangles.
//!
//! ## When the wheel bursts
//!
//! The tiles move under the prints, so the wall stops updating and the tiles are
//! painted as empty paper; the bookkeeping is dropped without emitting anything,
//! and one reconcile when the burst settles puts the pictures back. That is why
//! [`GalleryImages::forget`] is separate from [`GalleryImages::withdraw`]: the
//! first is "somebody else already cleared the screen", the second is "tell the
//! terminal to forget what we put there".

use ratatui::layout::Rect;
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

use crate::terminal_images::{self, ImageProtocol};

/// One print the gallery wants on screen this frame.
///
/// Built from [`crate::app::preview::static_images`]' `gallery_print_requests`,
/// which already answers "which prints, where" off the terminal; this adds the
/// identity the terminal needs to address one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct WallPrint {
    pub id: u32,
    pub path: PathBuf,
    pub len: u64,
    pub modified: Option<std::time::SystemTime>,
    pub area: Rect,
}

impl WallPrint {
    pub(crate) fn new(path: PathBuf, len: u64, modified: Option<std::time::SystemTime>, area: Rect) -> WallPrint {
        let id = terminal_images::wall_image_id(&path, len, modified);
        WallPrint { id, path, len, modified, area }
    }
}

/// What one reconcile has to do to the terminal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum WallOp {
    /// The terminal does not hold this print yet: send it and position it.
    Place(WallPrint),
    /// It holds it, but the tile moved: position it again, no bytes.
    Move { id: u32, path: PathBuf, area: Rect },
    /// It holds a print that is no longer wanted.
    Delete(u32),
}

/// What the wall has put on screen.
#[derive(Debug, Default)]
pub(crate) struct GalleryImages {
    /// By image id, and the cell rectangle it was last placed at.
    placed: BTreeMap<u32, Rect>,
    /// The folder the prints belong to. **A print placed for one folder is not
    /// this folder's**, whatever the tile list says for a frame: leaving a
    /// folder withdrew everything, because a directory change and the reload
    /// that follows it are not the same tick, and the frame in between still
    /// answers with the folder that has gone. This is the invariant the reported
    /// "the prints stay when going back" was missing.
    cwd: PathBuf,
}

impl GalleryImages {
    pub(crate) fn is_empty(&self) -> bool {
        self.placed.is_empty()
    }

    /// The difference between `wanted` and what is on screen.
    ///
    /// Deletes come first: a print that has changed identity at one tile must
    /// let its old id go before the new one takes the tile, or the reconcile
    /// alternates between two images at the same cells.
    pub(crate) fn plan(&self, wanted: &[WallPrint]) -> Vec<WallOp> {
        let mut ops = Vec::new();
        for id in self.placed.keys() {
            if !wanted.iter().any(|w| w.id == *id) {
                ops.push(WallOp::Delete(*id));
            }
        }
        // One placement per id, the first: two tiles cannot show the same cached
        // print at two sizes, and a duplicate would otherwise move it twice.
        let mut seen: Vec<u32> = Vec::with_capacity(wanted.len());
        for print in wanted {
            if seen.contains(&print.id) {
                continue;
            }
            seen.push(print.id);
            match self.placed.get(&print.id) {
                Some(area) if *area == print.area => {}
                Some(_) => ops.push(WallOp::Move {
                    id: print.id,
                    path: print.path.clone(),
                    area: print.area,
                }),
                None => ops.push(WallOp::Place(print.clone())),
            }
        }
        ops
    }

    /// Emit this frame's bytes and take the new placement map.
    ///
    /// `cwd` is the folder these prints belong to. **A print placed for one
    /// folder is not the next folder's**, and the frame right after a directory
    /// change can still answer with the folder that has gone (the reload lands a
    /// tick later). So a change of folder withdraws everything — by id — and
    /// anything still wanted that the old folder had already put on screen is
    /// dropped for this frame: the tiles are painted as empty paper until the
    /// real list arrives, which is the one frame the operator should see rather
    /// than the previous folder's pictures over this folder's names.
    pub(crate) fn reconcile(
        &mut self,
        protocol: ImageProtocol,
        cwd: &Path,
        wanted: &[WallPrint],
        excluded: &[Rect],
    ) -> Vec<u8> {
        let mut out = Vec::new();
        let mut wanted: Vec<WallPrint> = wanted.to_vec();
        if cwd != self.cwd {
            let from_the_old_folder: Vec<u32> = self.placed.keys().copied().collect();
            out.extend(self.withdraw(protocol));
            self.cwd = cwd.to_path_buf();
            wanted.retain(|w| !from_the_old_folder.contains(&w.id));
        }

        let ops = self.plan(&wanted);
        if !ops.is_empty() {
            // Only under `FSQ_DEBUG_PREVIEW`, and only when something moves:
            // the wall is the one thing about the gallery that cannot be seen
            // from a test, so when it misbehaves this is the trail to read.
            terminal_images::preview_log(format_args!(
                "wall: cwd={} wanted={} ops={} ({} place, {} move, {} delete)",
                cwd.display(),
                wanted.len(),
                ops.len(),
                ops.iter().filter(|o| matches!(o, WallOp::Place(_))).count(),
                ops.iter().filter(|o| matches!(o, WallOp::Move { .. })).count(),
                ops.iter().filter(|o| matches!(o, WallOp::Delete(_))).count(),
            ));
        }
        if !ops.is_empty() {
            if protocol == ImageProtocol::KittyGraphics {
                for op in &ops {
                    match op {
                        WallOp::Delete(id) => {
                            out.extend(terminal_images::clear_wall_image(protocol, *id));
                        }
                        WallOp::Place(p) => {
                            if let Ok(bytes) = terminal_images::place_wall_image(
                                protocol, &p.path, p.area, excluded, p.id,
                            ) {
                                out.extend(bytes);
                            }
                        }
                        WallOp::Move { id, area, .. } => {
                            out.extend(terminal_images::place_wall_placeholder(
                                protocol, *id, *area, excluded,
                            ));
                        }
                    }
                }
            } else {
                // The cell-drawing protocols have no id to delete: a placement
                // *is* its rectangle, and the next frame's cells paint over the
                // last. Redrawing the wall is therefore the whole of "change",
                // and it costs the same whether one tile moved or twenty.
                for print in &wanted {
                    if let Ok(bytes) = terminal_images::place_wall_image(
                        protocol,
                        &print.path,
                        print.area,
                        excluded,
                        print.id,
                    ) {
                        out.extend(bytes);
                    }
                }
            }
        }
        self.placed = wanted.iter().map(|w| (w.id, w.area)).collect();
        out
    }

    /// Forget everything the wall put on screen, by id, and say so.
    ///
    /// Kitty keeps an image until it is told; deleting by id is what leaves the
    /// preview pane's own picture alone (it has a different id), where the old
    /// "clear all" took both.
    pub(crate) fn withdraw(&mut self, protocol: ImageProtocol) -> Vec<u8> {
        let mut out = Vec::new();
        if protocol == ImageProtocol::KittyGraphics {
            for id in self.placed.keys() {
                out.extend(terminal_images::clear_wall_image(protocol, *id));
            }
        }
        self.placed.clear();
        out
    }

    /// Drop the bookkeeping without emitting anything: the terminal has already
    /// been cleared by whoever took the screen (a burst, a resize clear).
    pub(crate) fn forget(&mut self) {
        self.placed.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(x: u16, y: u16) -> Rect {
        Rect { x, y, width: 10, height: 5 }
    }

    fn print(name: &str, area: Rect) -> WallPrint {
        WallPrint::new(PathBuf::from(name), 100, None, area)
    }

    /// A wall already showing `placed` for the folder `cwd`.
    fn wall_at(cwd: &str, placed: &[WallPrint]) -> GalleryImages {
        GalleryImages {
            placed: placed.iter().map(|p| (p.id, p.area)).collect(),
            cwd: PathBuf::from(cwd),
        }
    }

    #[test]
    fn a_new_wall_is_placed() {
        let wall = GalleryImages::default();
        let wanted = vec![print("a.png", area(0, 0)), print("b.png", area(10, 0))];
        let ops = wall.plan(&wanted);
        assert_eq!(ops.iter().filter(|o| matches!(o, WallOp::Place(_))).count(), 2);
        assert!(!ops.iter().any(|o| matches!(o, WallOp::Delete(_))));
    }

    #[test]
    fn the_same_wall_costs_nothing() {
        let wanted = vec![print("a.png", area(0, 0))];
        let wall = wall_at("/here", &wanted);
        assert!(wall.plan(&wanted).is_empty(), "a settled wall must not re-send a byte");
    }

    #[test]
    fn a_tile_that_moved_is_moved_not_resent() {
        let first = print("a.png", area(0, 0));
        let wall = wall_at("/here", std::slice::from_ref(&first));
        let ops = wall.plan(&[print("a.png", area(0, 6))]);
        assert!(matches!(&ops[..], [WallOp::Move { id, .. }] if *id == first.id));
    }

    #[test]
    fn a_picture_that_left_takes_its_id_with_it() {
        let a = print("a.png", area(0, 0));
        let b = print("b.png", area(10, 0));
        let wall = wall_at("/here", &[a.clone(), b.clone()]);
        let ops = wall.plan(&[print("a.png", area(0, 0))]);
        assert_eq!(ops, vec![WallOp::Delete(b.id)]);
    }

    #[test]
    fn a_different_picture_at_one_tile_is_a_new_id_and_the_old_is_deleted() {
        let a = print("a.png", area(0, 0));
        let wall = wall_at("/here", std::slice::from_ref(&a));
        let ops = wall.plan(&[print("b.png", area(0, 0))]);
        // Delete first, so the tile never holds two images at once.
        assert_eq!(ops, vec![WallOp::Delete(a.id), WallOp::Place(print("b.png", area(0, 0)))]);
    }

    #[test]
    fn an_edited_picture_is_a_new_id() {
        // Same cache path, different bytes on disk: the terminal must not show
        // the one it already has.
        let a = WallPrint::new(PathBuf::from("a.png"), 100, None, area(0, 0));
        let b = WallPrint::new(PathBuf::from("a.png"), 200, None, area(0, 0));
        assert_ne!(a.id, b.id);
        let with_time = WallPrint::new(
            PathBuf::from("a.png"),
            100,
            Some(std::time::UNIX_EPOCH + std::time::Duration::from_secs(5)),
            area(0, 0),
        );
        assert_ne!(a.id, with_time.id);
    }

    #[test]
    fn ids_stay_clear_of_zero_and_of_the_panes_own_id() {
        for name in ["a.png", "b.png", "/deep/er/c.png"] {
            let id = print(name, area(0, 0)).id;
            assert_ne!(id, 0, "{name} got the protocol's no-id");
            assert_ne!(id, std::process::id() % (0xff_ffff + 1), "{name} collides with the pane");
        }
    }

    /// **The frame after a directory change can still answer with the folder
    /// that has gone.** The report: going *back* left the thumbs on screen,
    /// while going in was fine — the reload lands a tick later, so the wall is
    /// asked for the old tiles and reads that as "nothing changed". A change of
    /// folder withdraws what was placed there, and a print it had already put up
    /// is not placed again from that stale list.
    #[test]
    fn a_folder_change_withdraws_what_the_old_folder_had_on_screen() {
        let mut wall = GalleryImages::default();
        let old = print("old.png", area(0, 0));
        wall.reconcile(
            ImageProtocol::KittyGraphics,
            Path::new("/old"),
            std::slice::from_ref(&old),
            &[],
        );
        assert_eq!(wall.placed.len(), 1);

        // The stale frame: same list, already the new folder.
        let out = wall.reconcile(
            ImageProtocol::KittyGraphics,
            Path::new("/new"),
            std::slice::from_ref(&old),
            &[],
        );
        let text = String::from_utf8_lossy(&out).into_owned();
        assert!(text.contains(&format!("d=I,i={}", old.id)), "the old print was not deleted");
        assert!(wall.placed.is_empty(), "a print from the folder we left was placed again");

        // The real list arrives: the new folder's own print is placed at once.
        let new = print("new.png", area(0, 0));
        wall.reconcile(ImageProtocol::KittyGraphics, Path::new("/new"), std::slice::from_ref(&new), &[]);
        assert_eq!(wall.placed.len(), 1);
        assert!(wall.placed.contains_key(&new.id));
    }

    #[test]
    fn a_duplicate_print_is_placed_once() {
        let wall = GalleryImages::default();
        let one = print("a.png", area(0, 0));
        let ops = wall.plan(&[one.clone(), print("a.png", area(10, 0))]);
        assert_eq!(ops.iter().filter(|o| matches!(o, WallOp::Place(_))).count(), 1);
    }
}
