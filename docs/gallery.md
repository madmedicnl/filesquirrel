# The gallery's wall — what it is, and what it needs to be

The gallery (`v`) shows the folder as polaroids: a picture, a paper border, and a
chin with the name, at peepin's proportions (`src/thumbnails`). Today the prints
are placed through elio's existing image pipeline, which is built for **one**
picture — the preview pane — and that is the source of every artefact the
operator has reported: prints left behind after leaving the gallery, a previous
folder's pictures over this folder's names, and stale pictures while the wheel
bursts.

## Why patching it does not converge

- `present_static_image_overlay` presents a **single active request** and keeps
  its bookkeeping in one `DisplayedStaticImagePreview`.
- Kitty placements here are **cell placeholders** with an id per slot, so every
  add, move and removal has to be announced; there is no "the screen is redrawn,
  therefore the images are gone".
- The clean-up paths ended up in three different places (leaving the view, a
  wheel burst, a folder with no pictures), and each was conditional on something
  else drawing first. That shape fails by construction.

## What it needs

One owner of "which images are on screen", for the gallery only:

1. **`GalleryImages`** — a small state of placements: `(slot rect, print path,
   image id, generation)`. It is the only thing that emits kitty sixel/etc.
   commands for the wall.
2. **A reconcile step per frame**: prints wanted (from `gallery_print_requests`)
   against prints placed. Place what is new, delete what is gone, and delete by
   id rather than by "all" so the pane's own picture is never touched.
3. **Its own ids, not the slot's**: an id derived from the *file and its
   modification time* means the same picture re-placed is a no-op, and a new
   picture at the same slot is a new id — the old one is then deleted by the
   reconcile, which is what stops pictures outliving their folder.
4. **No interaction with the pane's path**: in gallery view the pane's picture
   stays the pane's (`present_static_image_overlay`), and the wall is a second,
   independent presenter. The `excluded` rects keep the two apart.
5. **A burst policy of its own**: while the wheel bursts, the wall stops
   updating and the tiles are painted as empty paper — and the reconcile runs
   once when it settles, so no print is ever shown against a name it does not
   belong to.

## What already exists and is worth keeping

- `src/thumbnails`: the compositor (peepin's proportions, the name baked into the
  chin), the print cache, and the contact sheet.
- `gallery_print_requests`: which prints belong to which rectangles this frame —
  the reconcile step's input, already computed off the terminal.
- `terminal_images::place_wall_image` and the kitty encoder it uses.

## What to delete when it lands

- the `wall_drawn` flag and the three conditional clears that use it;
- the gallery branch inside `present_preview_overlay_inner`, once the wall has
  its own presenter and its own call site next to it;
- `keyboard.rs`'s special cases for the gallery, if any remain.
