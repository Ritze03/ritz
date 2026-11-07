# Field value editors — `render_value_editor`

The per-type widgets behind `render_field` (toggle, selection, integer, float, string, multi_string and the env-pair field) and their write guards. Part of the [settings GUI](settings-gui.md); the caller is on [field-rendering.md](field-rendering.md).

## Value editors — `render_value_editor`

`crate::gui::GuiApp::render_value_editor` switches on `FieldType`:

| `FieldType` | Widget | Notes |
| --- | --- | --- |
| `Selection` | `egui::ComboBox` | Manually placed in an explicit `Rect` rather than laid out normally — *Why:* egui's `ComboBox` button draws a few px taller/lower than the space it reserves, so normal layout mis-centers it in the fixed-height row; `render_value_editor` computes the centered rect itself. |
| `Integer` / `Float` | `crates/ritz-app/src/gui.rs:scope_slider` | Custom-painted track + `DragValue` spinner, not `egui::Slider` — gives the scope-colored fill/handle and a fixed-width spinner that doesn't grow when the user starts typing a longer number. |
| `String` | `egui::TextEdit::singleline` | The `window_class` field additionally gets a **Detect** button (see below). Buffered per-field in `GuiApp::text_buffers`, re-synced from the resolved value only while the widget isn't focused — *Why:* without that guard, switching profiles mid-frame (nav action applied before `resolve_for_editing` reruns) would show a stale value that persists until the next click, per the inline comment in the `String` arm of `crate::gui::GuiApp::render_value_editor`. |
| `Toggle` | (none here) | Rendered entirely by the checkbox in `render_field`; no separate value widget. |
| `MultiString` | (none here) | Rendered entirely by `render_multi_string_field`. |

**Window-class detection**: clicking **Detect** on the `window_class` field
(`crate::gui::GuiApp::start_detect`) spawns a background thread that sleeps 3 seconds
then calls `crates/ritz-app/src/gui.rs:detect_active_window_class` (shells out to
`hyprctl activewindow -j`, preferring `initialClass` over `class`). The GUI thread polls
it every frame via `crate::gui::GuiApp::poll_detect`, requesting a repaint every 200ms
while waiting so the "Detecting… Ns" countdown updates without user input. *Why a
thread instead of blocking the UI:* the sleep gives the user time to alt-tab to the
game window before its class is queried; blocking `update()` for 3s would freeze the
whole app. The detected value is written through `crate::gui::GuiApp::set_scoped`, the
single `nav_sel`→config-store map shared with `set_current`. *Why routed rather than
written directly:* `poll_detect` previously wrote `game_config` unconditionally, so
detecting while editing a Profile or Global put the value in the wrong store — and
since `persist` saves *by scope*, the edited scope never received it while the text
buffer still displayed it (a silent wrong-scope write). Every new writer must go
through `set_scoped` for the same reason.

**Whose countdown is it** (2026-07-19, issue #2): the "Detecting… Ns" button that
replaces **Detect** is drawn from `crate::gui::GuiApp::detect_countdown_secs`, which
returns `Some(secs)` only when the in-flight `Detect` targets *this* module and field —
`Detect::ext_id`/`var` matched against the rendering module's, plus `target`/`mode`
matched against the live ones (`crate::gui::Detect::targets`). It used to ask nothing
but "is some detection waiting, and is this variable called `window_class`". *Why that
was worth fixing while still latent:* at the time only `hypr-monctl` declared
`window_class` among the shipped modules (it has since been removed, so **no shipped
module declares it now** — the Detect button only appears on user-authored modules),
so there was never a second field on screen to mis-render into — but a user's own
module under `~/.config/ritz/extensions/` can declare it too, and then the countdown
draws on one module's field while `poll_detect` writes the result to another. `target`/`mode` are in the comparison because Config mode and the IDE
preview draw the *same* module's fields and only those two axes tell them apart — see
"Preview write guards" ([ide-preview-scratch-layer.md](ide-preview-scratch-layer.md)) and `cancel_stale_detect`.

**A detection failure cannot take the window down** (2026-07-19, issue #3). Two
independent measures, deliberately belt-and-braces:

1. `start_detect`'s thread computes first and locks second — the guard is never held
   across `detect_active_window_class`, which spawns `hyprctl` and parses its JSON. It
   used to be one statement (`*handle.lock().unwrap() = DetectStatus::Done(detect…())`),
   so a panic in there unwound with the guard held and **poisoned** the mutex.
2. Both GUI-thread readers go through `crate::gui::Detect::status`, which resolves a
   poisoned lock to `DetectStatus::Done(None)` instead of `.unwrap()`-ing.

*Why tolerate poisoning rather than fail fast:* both readers are on the GUI thread —
`detect_countdown_secs` every frame a field renders, `poll_detect` every frame a
detection is live — so `.unwrap()` converts any panic in the detector thread into a
panic in the UI thread, i.e. a failed `hyprctl` costs the user the settings window and
every unsaved draft in it. The poisoning is also not evidence of half-written shared
state: the slot holds one enum and its only writer assigns it whole. *Why `Done(None)`
and not `Waiting`:* a poisoned slot still literally contains `Waiting` (the writer never
got to store), so propagating the contents would strand the countdown at "Detecting… 0"
with no route back to the Detect button; `Done(None)` is the existing "found nothing"
outcome and flows through `poll_detect`'s clear-and-write-nothing path.

**Cancel on navigate**: a pending detection is dropped if the user changes the
navigation selection before the 3 seconds elapse — `crate::gui::GuiApp::start_detect`
snapshots `nav_sel` into `Detect::nav`, and
`crate::gui::GuiApp::cancel_stale_detect` clears `detect` as soon as the live `nav_sel`
differs. It is called twice per frame: once right after the nav side panel renders (so
no frame draws a "Detecting… Ns" countdown for a scope the user has left) — this catches
game/profile create too, since those `nav_sel` assignments live inside
`crate::gui::GuiApp::render_nav_panel` — and again at the top of `poll_detect` —
*before* its `Waiting` early-return, or an in-flight detection would not be
re-examined until it completed — which catches the nav sites outside the nav panel
(module dialogs, editor entry/exit, game/profile delete).
*Why cancel rather than apply to the snapshotted scope:* that target may no longer
exist — `editing_preset_buf` is swapped on a profile switch and `game_config` is
replaced on a game switch — so "write it where it started" would recreate the very
wrong-scope bug `set_scoped` exists to prevent. Cancelling also matches user intent:
they navigated away from the field they were configuring. *Why a snapshot comparison
rather than `detect = None` at each nav site:* `nav_sel` is assigned in a dozen-odd
places, so a per-site clear is only as complete as the next author's memory; comparing
against the snapshot cannot be defeated by a new assignment. The spawned thread still
runs to completion and writes into its `Arc<Mutex<DetectStatus>>`; nothing reads that
handle once `detect` is cleared, and it is freed with the dropped `Detect`.

**Who a field write belongs to**: `crate::gui::GuiApp::set_current` /
`crate::gui::GuiApp::unset_current` (and the `crate::gui::GuiApp::apply_tri` dispatcher
that forwards to them) take the module as a `&Extension` parameter supplied by the call
site — `render_field` and the two list-field renderers all already hold the `spec` they
are drawing. *Why not look it up from `cur_specs[selected_ext]`:* that index is a single
*global* selection, so it is only ever right while exactly one module's fields exist on
screen; a frame drawing two modules would funnel every edit into whichever one the index
happened to point at. Taking identity from the caller makes the writer correct by
construction instead of by coincidence.

`set_scoped` / `unset_scoped` treat `NavSel::GeneralSettings` as an unreachable no-op
(`debug_assert`), not as the game scope. *Why a no-op:* General Settings' own controls
write `general_config`, never module values, so there is no honest scope to pick;
folding it into the game arm (as it used to be) would silently divert any future module
write there into `games/<appid>.json`. `persist` still maps `GeneralSettings` to
`save_game`; that is only a harmless re-save of an unchanged game config, not evidence
of a module write path.

**Why the arm is genuinely unreachable** — the proof needs *two* legs, and the render
one alone is not sufficient. `set_scoped`/`unset_scoped` have exactly three callers:
`set_current`, `unset_current`, and `poll_detect`.

1. *Render path.* `set_current`/`unset_current` are only ever called from `render_field`
   and the list-field renderers it dispatches to, and no module field renders on the
   General Settings screen — the central panel returns right after
   `render_general_settings_panel`, and the module list panel is skipped for that
   selection entirely.
2. *Async path.* `poll_detect` is a completion writer decoupled from rendering: it is
   called from `update()` **outside** both of those gates, so it runs unconditionally
   every frame for every `NavSel`. It is barred instead by `cancel_stale_detect` (see
   "Cancel on navigate" above), plus the fact that a detection can only be *started*
   from `render_field` and therefore never carries `GeneralSettings` as its snapshot.

*Why leg 2 matters:* before S4b deleted `NavSel::ModuleEditor`, that variant was equally
off the render path (its central panel also returns early) yet correctly stayed on the
game arm — precisely because it was a real edit scope reachable through this async path. A
render-only argument would have mis-classified it too. Post-S4b there is nothing left to
misclassify — every real `NavSel` variant now genuinely names a config scope.
