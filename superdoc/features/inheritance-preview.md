# Inheritance preview — `GuiApp::render_inheritance_preview`

The per-layer table that shows how a module's values stack across scopes and the launch command each layer yields. Part of the [settings GUI](settings-gui.md).

## Inheritance preview (`GuiApp::render_inheritance_preview`, 2026-09-29)

The footer's **"Launch command preview"** header is itself a link (`egui::Link` over
`theme::header_label` — stays `FAINT`, underlines on hover). Clicking it opens the
inheritance preview as an in-window **modal** (same backdrop + centred `egui::Window`
pattern as the confirm dialog; the backdrop swallows clicks; Close or Esc dismisses it).
The modal's **Pop Out** button moves it into its own OS window
(`ctx.show_viewport_immediate`, id `inheritance_preview`), which carries the same
right-aligned toolbar with **Pop In** (back to the modal) and **Close**; closing the OS
window also closes the preview. State: `GuiApp::inheritance_preview`
(`InheritancePreview::{Closed, Modal, Window}`). Sizing is content-driven
(`preview_content_size` is only the first-frame estimate; from then on the body
measures its own natural height into egui temp memory (`("inh_natural_h", seq)`) and
the modal sizes from that): the modal clamps to content up to 85% of the window; the
pop-out's initial size comes from the column count (label column + 150px per layer,
clamped). *Why measured, not estimated:* the explanation line and the command boxes wrap
by width, so a fixed height guess clipped the last command box in narrow modals. Each fresh open (Closed → Modal) bumps `GuiApp::inheritance_open_seq`, which
salts the scroll-area ids, so the table always opens at the top; Pop Out / Pop In keep
the counter.

What it shows (`GuiApp::inheritance_stages` → `inheritance_preview_body`):

- **Columns = layers, lowest priority on the left:** Global Profile → profile chain
  (root … direct profile) → game. On a Profile screen the edited profile is the top
  layer and there is no game column — the same layers the launch preview resolves
  through. Colours: `COL_GLOBAL`, **every profile plain `COL_PROFILE`**, `COL_GAME`.
  *Why no depth colours* (user request, 2026-09-29: "dont use the colored inheritance
  style. Just keep the profiles green"): left-to-right position already encodes depth;
  `profile_depth_color` stays in the module tree only.
- **A real table** (user, 2026-09-29: "it's basically floating cells, since there are no
  separating lines… they would need some kind of spacing in between the columns"):
  hand-laid in `inheritance_preview_body` — fixed column widths, `BORDER` hairlines
  between every row and column, an 8px-rounded `FIELD` frame around it, 10px cell
  padding (`INH_PAD`). The header row (`PANEL2`) sits outside the body's vertical
  `ScrollArea`, so it stays **pinned**. Columns are sized to fit the available width:
  the label column shrinks first (190 → 130px), then the value columns (down to
  `INH_COL_MIN`), and only when even that does not fit does the table **scroll
  sideways**. *How the header stays aligned:* the body is one `ScrollArea::both`; the
  header rect is reserved above it but painted *after* it, shifted by the horizontal
  offset the body used that frame (`show_viewport`'s `viewport.min.x`), so the two can
  never drift apart. Scrollbars are the solid style (own gutter, budgeted into the
  column width up front) so they sit inside the border instead of on the last column /
  border line; `INH_BOT_PAD` keeps the viewport's square corners clear of the frame's
  rounded ones. A value too long for its cell is clipped and shown in full on hover. Module names are full-width `PANEL` group-header rows (`theme::section_label`).
  *Why hand-laid:* `egui::Grid` has no borders, pinned header or per-cell interaction
  (and `Ui::add_space` asserts inside one); `egui_extras` is not a dependency.
- **Empty values read "—", not "OFF"** (`display_resolved(rf, toggle)`): only a `Toggle`
  can be OFF. An unset / `null` / empty-string / empty-list *non-toggle* (Scaler,
  Profile, Window Class, Command, FPS Limit…) shows an em dash — "no value". Unset and
  explicit `null` deliberately look the same there, so flipping between them is not a
  "change" in the diff.
- **Duplicate row labels** (`inh_field_labels`): a field `Name` is only unique per UI
  section, so e.g. Scripts has two "Command" rows. When a name repeats among a module's
  rows it is prefixed with its section ("Post-Launch · Command"); hovering any label
  shows section · variable.
- **Rows = every field some layer stores a value for** (`inheritance_rows`), grouped by
  module. Each cell is the field's *effective* value after that layer is stacked on
  everything below it. *Why not "only fields that change somewhere":* a stored value
  equal to the one it inherits changes nothing, but hiding its row would hide a setting
  the user really has on disk — it shows, unhighlighted.
- **Highlight = changed from the column to its left** (`inheritance_row_cells`): scope
  colour text on a `tint(scope, 24)` cell fill. The first column (Global Profile) is
  diffed against the extension defaults (`GuiApp::inheritance_base`, i.e.
  `resolve(specs, None, None, None)`). Unchanged cells are `TEXT`. A value behind a
  closed `Requires` gate at that stage is `FAINT` — or, if it also changed there, `FAINT` blended a
  little towards the scope colour on a weak (`tint(scope, 12)`) fill, so it is clearly
  dimmer than an active change yet still not "unchanged"; hover says "Hidden by Requires
  at this layer". (`tint(scope, 170)` was tried first and barely dimmed anything.) *Why a diff, not "set at this layer"* (user, 2026-09-29): "This view is to tell
  the user not what is being inherited, but rather what changes on each step of his
  inheritance chain." A layer re-stating its inherited value is no step; a `null` that
  flips ON→OFF is.
- **Click to navigate.** Every value cell is clickable (pointer cursor, hover fill).
  The body returns a `PreviewNav { target: NavTarget, field }` instead of mutating the
  app (it renders inside the viewport closure); `GuiApp::apply_preview_nav` applies it
  through `GuiApp::apply_nav_target` — the **same** function the nav tree's
  Global/Profile/Game clicks now call — then stores `GuiApp::pending_field_focus =
  (ext id, variable)`. Next frame, after `cur_specs` is rebuilt for the new screen,
  `GuiApp::ui` points `selected_ext` at that module; `render_module_settings_body`
  scrolls the field's row to the centre (`ui.scroll_to_rect`) and clears the target (a
  module not on the new screen drops it immediately). **A field hidden by `Requires` on
  that page** falls back to the field that gates it (`gating_field`: first same-module
  variable of its `Requires` whose field is shown, looking through hidden gates a couple
  of levels, skipping `global:` refs, cycle-guarded), and a one-line `DIM` note with an
  info glyph appears above the module settings ("Scaler is hidden until Gamescope Enabled
  is enabled." — `GuiApp::focus_note`, cleared by the next navigation or module change).
  With no shown gate at all the page scrolls to the top with a generic note. *Why:* most
  Gamescope / LSFG-VK values in real profiles sit behind an `enabled` toggle, so a
  plain jump landed on a page that showed nothing of the clicked field. A **modal auto-closes** on click — it would
  cover the page it just opened; a **popped-out window stays open** (user request) and
  re-resolves from the new page. Clicking a **column header** switches to that layer's
  page without a field. The **field-name column is not a nav target**: it spans every
  layer, so there is no single page it would mean. While any draft has unsaved edits the click is ignored
  (and the modal stays open), mirroring the nav tree's `nav_live` lock — navigating
  away drops the draft.
- **Launch command per layer** below the table (`assemble_launch` per stage), labelled
  in the column's colour, in its own scroll area (solid scrollbar, so it sits in a gutter and not on the boxes' border).

*Why it exists:* the module-tree badges only say *that* a layer contributes, not
*what* survives — an overridden profile value (see "Shadowed layers get no badge" in [module-tree.md](module-tree.md)) was confusing to reason about. The preview makes the stacking explicit (user
request, 2026-09-29, from a drawio mockup: one column per layer). *Why re-resolve per
stage instead of reading provenance:* provenance only names the layer that *won*; the
preview has to show intermediate states, including values a later layer overrides.
*Why only behind the header link for now:* the user asked for it to stay low-key until
the feature settles. Config mode only — IDE mode's launch band resolves a scratch
layer, not a real inheritance chain.
