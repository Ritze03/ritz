# Manifest editor — widgets, write-backs and layout idioms

The editor's write-back rules (`Response::changed()` gating, Selection options) and the layout idioms its rows share (cards, shades, columns, icons, labels). Part of [module-editor.md](module-editor.md) and the [settings GUI](settings-gui.md).

- **Optional-text write-backs are gated on `Response::changed()`** (2026-07-19). Every
  `Option<String>` in the manifest — `Description`, `Backend`, a field's `Name`/`Requires`,
  an env builder step's `Value`/`Separator` — is edited through a scratch `String` that
  collapses `None` into `""` on the way in (`opt_text_edit`, `requires_edit`, and the
  inline `Name`/`Value`/`Separator` rows). The write-back back out of that scratch runs
  **only when egui reports the widget actually changed**.
  *Why:* writing it back unconditionally re-encoded `Some("")` as `None` on every frame,
  including the first — so simply *opening* a module dirtied its draft before the user
  touched anything. Three bundled manifests ship an empty-string value (`"Value": ""` in
  `amd.json` and `misc.json`, `"Requires": ""` in `dxvk.json`), so those three, and only
  those three, grew a spurious dirty marker in the IDE tree plus an "unsaved changes"
  prompt on the way out — on modules that are read-only and cannot be edited at all
  (`add_enabled_ui(false, ..)` greys a widget but does not stop the plain assignment after
  it). It is *not* a `changed()`-free normalisation because `""` and absent are genuinely
  different for `Separator`: `builder.rs` reads an absent separator as `","`. Regression:
  `rendering_a_draft_without_touching_it_leaves_it_clean` renders every bundled manifest
  headless with no input and asserts the draft stays clean.
- **Rendering a Selection field must not create its `Options` list** (2026-07-19, the
  structural sibling of the rule above). The Selection arm of the field editor reads its
  option rows through `selection_options(&mut field.options)`, which yields an **empty
  slice** when `Options` is absent or holds an `OptionsSpec::Range`. The mutating
  `ensure_list` — which installs `Some(Options: [])` — is now reachable **only** from
  `Deferred::FieldOptAdd`, i.e. a click on "Add option".
  *Why a shape change and not a `changed()` gate:* the text write-backs mutate *after*
  their widget, so there is a `Response` to gate on; `ensure_list` had to run *before* the
  option rows could be drawn, because it was what produced the `&mut Vec<String>` to draw
  from. There was nothing to gate. So the renderer stopped needing the list to exist.
  No bundled manifest reaches either trigger state (every shipped Selection field has an
  array `Options`), which is why this one stayed latent: only a user-authored module — a
  Selection driven by `DisplayOptions` alone, or one just switched over from Integer and
  still carrying a `Range` — would have opened dirty. Regression:
  `rendering_a_selection_field_never_materialises_its_options`.

- **Structural edits** are collected as path-addressed `Deferred` actions during render
  and applied by `apply_deferred` **after** the render loop, never mid-iteration. One
  reusable `row_actions` widget (`[↑][↓][🗑]`) returns a `RowAction` the caller turns into
  the container-correct op (`apply_row` = `Vec::swap`/`remove`).
- **Bordered cards with the title inside** —
  `editor_card(ui, cache, fill, title, actions, add) -> RowAction` draws a 1px `theme::BORDER`
  frame and renders `theme::section_label(title)` as the **first widget inside the frame's
  inner margin**, then 4px, then the body. *Why not a fieldset/legend notch:* the border
  stays a plain continuous stroke — the title is simply the first row inside it, which is
  cheaper and doesn't fight egui's layout. Every block header ("UI Sections", "ENV_VARS",
  "GAME_ENV_VARS", "WRAPPERS", "GAME_LAUNCH_ARGS") is the title of the card that *contains*
  its entries, rather than a label floating above the box. An empty `title` skips the
  header row. `actions: Option<(idx, len)>` puts the `[↑][↓][🗑]` cluster on the title row.
- **Nesting shades** — `editor_card`'s `fill` takes a per-level shade from the
  `theme::EDIT_L0..L3` ramp so the hierarchy reads at a glance: module card and the four
  output-block cards = `EDIT_L0`, section / ENV-var / wrapper / arg entry cards = `EDIT_L1`,
  field cards = `EDIT_L2`, builder-step cards = `EDIT_L3` (each one step lighter than base
  panel). *Why keep the shades on top of the borders:* ritz nests four levels deep
  (module → block → section/field → builder row); the border alone doesn't say *how deep*.
- **Fixed column layout** — editor rows reuse the fixed-column idiom `render_field` uses
  for normal module controls (pad the cursor out to a constant x, then let the control take
  the remainder). `editor_row_label(ui, label, reserve)` draws the label, pads to
  `EDITOR_LABEL_W` (96px — `render_field`'s 260px reserve at editor scale) and returns the
  control width from the pure `editor_control_width(remaining, reserve)`, so every textbox
  in a card starts and ends at the same x instead of each sizing to its leftover space.
  A label wider than the reserve does **not** clip — `(EDITOR_LABEL_W - used).max(0.0)`
  simply stops padding — it silently pushes that one row's control right and breaks the
  alignment. `every_editor_row_label_fits_the_label_column` measures every label in both
  UI fonts against the 96px reserve so that can't land unnoticed; widest today is
  "Description" at 73px (mono, the wider font). Add a row, add its label to the test's
  `EDITOR_ROW_LABELS`. *Naming (2026-07-19):* the env-var row says **"Var Name"**, not
  "Name" — three other editor rows already say "Name" for a module / section / field
  label — and the builder step says **"Operation"**, not "Op", which next to "Value" and
  "Separator" read as a third noun rather than the verb it is.
- **Row alignment** — `row_actions` pushes itself to the row's right edge and then
  allocates exactly `ACTION_COL_W`, so section, field and builder rows share one right edge
  and one vertical center. Cards nest, so a deeper card's edge is inset by its parents'
  margins — that inset is the hierarchy, not misalignment.
- **Icon centering** — all icon affordances go through `icon_button(ui, cache, icon, label,
  style, enabled)`, which reserves a fixed square cell and positions the glyph via
  `crate::icon_center::IconCenterCache` (measured `Galley::mesh_bounds` ink box, cached per
  glyph+size+family). *Why:* `Align2::CENTER_CENTER` centers a glyph's *layout* box —
  identical line height for every glyph, advance width including side bearings — so a gear
  and a trash can look centered by different amounts and a row of icons reads ragged.
  Every call site must anchor `Align2::LEFT_TOP`; the cache already returns a corrected
  top-left, and re-centering would double-correct.
- **Labels & placeholder color** — every editor box has a leading `field_label` ("Section",
  "Name", "Variable", "Description", "Requires", "Value", …) and its placeholder is a gray
  `gray_hint` (`theme::FAINT`) while entered text stays the normal foreground. `requires_edit`
  colors *entered* text `theme::TEXT` (red only on a parse error), not dim.
- **Requires** fields are live-validated via `condition::parse` (`requires_edit`): red
  text on a parse error, the wordy error shown only once the field loses focus. Any
  unparseable `Requires` blocks Save. The stored value is left untrimmed while it is being
  typed and canonicalised at the `snapshot()` boundary instead — see "Module identity is always trimmed" in [module-editor-identity.md](module-editor-identity.md), `Requires` expressions (issue #29).
