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

## What landed

`src/app/preview/gallery_images.rs` is the one owner. It holds
`(image id → cell rectangle)`; `plan` is the pure difference against the frame's
wanted prints (delete first, then place or move); `reconcile` emits it;
`withdraw` deletes every id it placed, and only those.

The image id now comes from the **print** — path, size and modification time,
hashed (`terminal_images::wall_image_id`) — not from the slot, and not from the
process. That is what makes the three reported faults go away rather than move:

- a folder change is a set of new ids, so the old prints are deleted because
  their ids are no longer wanted;
- a print that is re-composed (same path, new bytes) is a new id, so the terminal
  does not keep showing the old one;
- leaving the gallery deletes by id (`d=I`), where the old clean-up was `d=A`,
  which took the preview pane's own picture with it.

A tile that only **moved** (a scroll) emits the placeholder and not the upload,
so a wheel step costs a positioning sequence per tile instead of a PNG per tile.

The burst is still the one place that clears the whole store: during a burst the
tiles move under the prints, so the wall's bookkeeping is dropped without
emitting anything and the reconcile places the wall again when it settles.

**A print belongs to a folder.** The frame after a directory change can still
answer with the folder that has gone — the reload lands a tick later — and a wall
that only compares ids reads that as "nothing changed". So `reconcile` takes the
current folder: a change of folder withdraws every id the wall placed, and a
print the old folder had already put up is not placed again from a list that
still names it. The tiles are empty paper for that one frame, which is the frame
where the previous folder's pictures would otherwise sit over this folder's
names. This is what the operator's "going back leaves the thumbs" turned out to
be; going *in* hid it, because the tile layout changes immediately.

Deleted, as planned: the `wall_drawn` flag and its three conditional clears, the
gallery branch inside `present_preview_overlay_inner`, and `set_dir`'s "the
prints belong to the folder being left" reset — the ids say that now.

**An icon is a picture too.** A tile that is not a print draws the theme's own
icon glyph rasterised from a Nerd Font at the size of its picture area
(`thumbnails::icons`), cached by glyph, colour and size, and placed by the same
wall — so a folder's icon scales with the zoom instead of being one cell tall in
a five-row area. The cell glyph the tile used to draw is the fallback: no image
protocol, or no Nerd Font on the machine, and the tile looks exactly as it did
before. The area is shared (`grid_picture_area`), because the renderer draws the
fallback in it and the request asks for the icon at its pixel size — two answers
would stretch the icon.

Still rough, and worth the next pass:

- **the burst** clears the whole image store (`d=A`), the pane's picture
  included, where the wall could delete its own ids and leave the pane's;
- **sixel and iTerm inline** have no id to delete per print, so any change
  redraws the whole wall — correct, but coarse;
- nothing dumps a composed print to a PNG, so the tiles' proportions can only be
  judged on a screen (`FSQ_DEBUG_PREVIEW=1` logs the wall's decisions).
