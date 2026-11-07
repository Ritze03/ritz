# Config field rendering — `render_field`

How the config-values editor renders one module's UI fields (the historical "Module editor (central panel)" heading below is this editor, not the manifest editor, which is [module-editor.md](module-editor.md)). The per-type value editors are on [field-value-editors.md](field-value-editors.md). Part of the [settings GUI](settings-gui.md).

## Module editor (central panel)

For the selected extension, `GuiApp::ui`'s central-panel closure renders a header
(name, version, author, description, and an "Editing Game/Profile/Global: X" label
tinted by `GuiApp::editing_scope_color`), then iterates `spec.ui` (an
`IndexMap<section, Vec<UiField>>`, order-preserving so section/field order matches the
manifest), skips sections with no currently-visible field, and calls
`crate::gui::GuiApp::render_field` per visible field — including for the `custom-env`,
`custom-game-env`, and `custom-args` backends, which are plain manifests with a single
`multi_string` field (`env`, `game_env`, `args` respectively; see
[bundled-modules.md](bundled-modules.md#notes-per-module)) rather than a special-cased
dispatch. `render_field` special-cases `FieldType::MultiString`, and within that
special-cases the two env backends' field once more for its two-column widget:

- **`custom-env` / `custom-game-env`'s `env`/`game_env` field** →
  `crate::gui::GuiApp::render_env_pair_field`, a growing list of **Name | Value** row
  pairs. Each stored entry (a `"NAME=VALUE"` string) is split on its first `=`
  (`crate::gui::parse_env_row`) into the two boxes and reassembled as `"{name}={value}"`
  on write. The Name box is live-validated against the POSIX env-var charset
  (`crate::gui::is_valid_env_name`, `^[A-Za-z_][A-Za-z0-9_]*$`): an invalid name gets a
  red outline, and a row with an empty/invalid name is dropped when the list is
  persisted, so a bad pair can never reach a stored env var. The Value box is
  unrestricted (may itself contain `=`).
- **`custom-args`'s `args` field** (and every other `multi_string` field) →
  `crate::gui::GuiApp::render_multi_string_field`, a single-column growing list of text
  rows (one literal argument per row, no NAME=value split), each with a delete icon
  plus a `+ Add` button that appends an empty row.
- **Everything else** → the normal one-row-per-field layout described below.

Both list widgets store their working copy in `entries`/`multi_edit`, persist the
non-empty, trimmed entries as a JSON array at the current scope on any change, and drop
the field entirely when the list empties out.

At launch-command build time, `crates/ritz-core/src/builder.rs`'s backend pre-pass
expands each of these single `multi_string` values (`entries.join("\n")`) into N
outputs: `custom-env` splits each non-empty line on its first `=` into one chain-wide
`ENV_VARS` entry, `custom-game-env` does the same into `GAME_ENV_VARS`, and
`custom-args` appends each non-empty line verbatim (no shell word-splitting) as one
`GAME_LAUNCH_ARGS` entry.

*Why list-backed replaced the old fixed numbered-slot renderers* (deleted
`render_custom_env_backend`/`render_custom_args_backend`, `MAX_SLOTS`): those slots
existed only because the schema had no variable-length list UI primitive, capping
free-form args/env at 16. `multi_string` is that primitive now — no cap, and no new
manifest concept was needed: the backend pre-pass just expands one `multi_string` list
into N vars/args at build time instead of the GUI faking the list with numbered fields.

*Header top/left symmetry* (2026-07-19): `render_module_detail_header` sits inside
`CentralPanel::default()`'s frame, which gives an 8px margin on every side; the header
then adds its own `add_space(6.0)` above the heading, putting its top inset at 14px
against an unrelated 8px left inset — the header read closer to the left edge than the
top, i.e. not square in its corner. Fixed with a local `egui::Frame` (6px left-only
inner margin) wrapped around just the header + settings-body call in `GuiApp::ui`,
bringing the left inset to 14px too — without touching the shared `CentralPanel` frame
the General Settings and Config-mode module-editor branches render through, which were
never part of the complaint. `IDE_HEADER_H` ([ide-module-header.md](ide-module-header.md)) originally imported this same
left = top = 14 spacing to give IDE mode's header band the same breathing room the fix
gave Config mode's, and the *left* margin still is 14 today. Its *top* margin is not,
though: a same-day-later fix (2026-07-19, see the `exact_height(IDE_HEADER_H)` bullet in [ide-module-header.md](ide-module-header.md)) found the band's real content laid out four points taller than `exact_height`
assumed, painting a black bar of framebuffer clear colour under the panel's separator
line. Correcting that dropped the band's top margin to 8 (and raised its bottom to 11) —
deliberately unequal to the 14/10 pair this paragraph describes, because matching
*measured ink-to-edge distance* across the band's edges needs different margin numbers
than matching Config mode's did.

### Field rendering — `render_field`

`crate::gui::GuiApp::render_field` draws one row per field inside a scope-tinted
"card" (`Frame` with 8px rounding, a 3px left color bar matching the field's resolved
scope color from [scoped-config.md](scoped-config.md#provenance-display)):

1. Compute `Tri` state (`crates/ritz-app/src/gui.rs:tri_state`: `Unset` when
   provenance isn't the scope being edited, else `Enabled`/`Disabled`) and the row's
   scope color — normally the resolved `Provenance`'s color, except a value set *at the
   currently-edited layer* always resolves as `Provenance::Game` internally (the layer
   is loaded as a "fake game", see `preset_as_fake_game`), so `render_field` re-maps
   that case to the real editing-scope color (Game blue / Profile green / Global red)
   via `editing_scope_color`.
2. A `MultiString` field is diverted immediately to
   `crate::gui::GuiApp::render_multi_string_field` — it renders as its own growing
   list-of-rows card rather than the shared one-row layout, since its value is a JSON
   array, not a scalar.
3. Otherwise: `scope_checkbox` draws the tri-state toggle (left-click cycles
   enabled/disabled, right-click resets to inherit — `Tri::Unset`), reserving a fixed
   260px label column so every field's value editor lines up at the same x regardless
   of label length. Non-`Toggle` fields also draw a value editor to their right, even
   when not editable at the current scope (greyed out, showing the *effective*
   inherited value read-only) — so the user always sees what would actually apply.
