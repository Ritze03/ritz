# Settings window — modes, title bar, Config layout and window-level panels

How the settings window is put together: the two modes, the title bar, the `Mode::Config` panel layout, the General Settings panel and the confirmation dialog. Part of the [settings GUI](settings-gui.md); the IDE-mode layout is on [ide-layout.md](ide-layout.md).

## How it works

- **Entry points** — `crates/ritz-app/src/gui.rs:run_manager` opens the editor on the
  first saved game (or a scratch config); `crates/ritz-app/src/gui.rs:run` opens it
  focused on a specific game and, in *launch mode* (`launch_mode: true`, set when opened
  from the splash screen), shows Launch/Cancel actions in the title bar instead of just
  closing. The live-session UI (Logs tab) is shown in every entry point, see
  [session-logs.md](session-logs.md). Both build a `crates/ritz-app/src/gui.rs:GuiApp` via
  `crates/ritz-app/src/gui.rs:GuiApp::new` and hand it to `eframe::run_native`.
- **Window size** — opens at 1280x800 with a minimum of 940x650 (`gui.rs:run`'s
  `ViewportBuilder`). *Why 940 wide:* the user asked for the window to fit split screen (half of
  a 1920 px screen) on 1080p; it was 1200 before. Fixed-width panels (`NAV_W` = 280 each for the
  nav and, in IDE mode, the module list) eat into it.
- **State** — `GuiApp` (`crates/ritz-app/src/gui.rs:GuiApp`, struct at line ~101) holds:
  loaded extension specs (`all_specs` = every extension, `cur_specs` = the modules the
  **current screen** lists — see [Which modules a screen lists](module-tree.md#which-modules-a-screen-lists-cur_specs)), the current
  `NavSel` (which panel is being edited), the loaded `GameConfig`/`Preset`/global
  `Preset`, in-progress text-edit buffers, and a `Detect` handle for the async
  window-class detector. It is built once per window open and mutated in place every
  frame — there's no separate view-model, the render functions read and write `self`
  directly.
- **Frame loop** — `crates/ritz-app/src/gui.rs:GuiApp::ui` (the `eframe::App::update`
  body) runs once per frame: handles Ctrl+R hot-reload, resolves the config twice (see
  below), lays out the panels for the current `Mode` (see Layout below), then persists if
  anything changed. It doesn't diff
  state — `changed` is a `bool` threaded through every render call, and `true` at the
  end triggers `crate::gui::GuiApp::persist` unconditionally. *Why:* egui is
  immediate-mode with no widget change events outside the frame, so "did anything
  change" has to be collected explicitly from every widget's `.changed()`/`.clicked()`.
- **Two resolutions per frame** — `crate::gui::GuiApp::resolve_for_editing` resolves
  against whichever scope `NavSel` currently points at (so field values in the editor
  reflect that scope); the second, built in `GuiApp::ui` as
  `resolve_specs_for_game(&game_specs())`, always resolves the *actual* game's module set
  (so the launch-command preview reflects what would really launch, even while editing an
  unrelated profile or global settings). Editing a profile that's also
  the game's *active* profile makes that resolution read the live in-memory
  `editing_preset_buf` instead of the on-disk copy, so the preview reflects unsaved
  edits. See [scoped-config.md](scoped-config.md) for what `Provenance`/`Resolution`
  mean and how the four scopes (default/global/profile/game) stack.

### Two modes: `Mode::Config` and `Mode::Ide`

`crates/ritz-app/src/gui.rs:Mode` selects which *shape* the window takes. It is
**orthogonal to `NavSel`**, held in memory only, and never written to any config file
(reopening the settings window always lands in `Config`).

*Why a separate axis and not another `NavSel` variant:* `NavSel` answers "which config
scope am I editing"; `Mode` answers "which shape is the window in". Folding the two
together would force every exhaustive `match self.nav_sel` in `gui.rs` to grow an arm
with nothing to say about scopes. As of S4b (2026-07-19) the two are fully orthogonal:
entering or leaving IDE Mode never touches `nav_sel` at all — "which module has focus" is
carried by `GuiApp::focused_module: Option<String>` instead, a plain field nothing else
aliases. IDE mode maintains the invariant `GuiApp::focused_module().is_some()` at all
times (re-established at the top of `GuiApp::ui` if anything clears it, which is what
makes the editor's Close button read as "discard and reload" there). *Pre-S4b* `Mode::Ide`
ran with the now-deleted `nav_sel == NavSel::ModuleEditor(_)` as its own "which module is
open" carrier, which is what made the two axes collide in the first place — see the
`## Applied` entry at the bottom of `../brainstorm/ide-mode.md` for what changed and why.

### Title bar (`render_title_bar`) — the mode-aware chip

The title bar's rounded chip (`breadcrumb_chip`, right of the "Ritz" wordmark) shows
different text depending on which of the three category-box destinations is active,
computed once per frame by `GuiApp::title_chip_text` (2026-07-19; the chip used to
always show `self.game_config.game.name`, regardless of `mode`/`nav_sel` — reported as
"the current game display doesn't update when I go into IDE or settings mode"):

| Destination | Chip text |
| --- | --- |
| Profiles / Games (`Mode::Config`, `nav_sel != GeneralSettings`) | the ambient game's name — unchanged from before |
| Settings (`Mode::Config`, `nav_sel == GeneralSettings`) | the literal `"Settings"` |
| IDE Mode (`Mode::Ide`) | the open module's declared `Name` (`EditorHeaderInfo::name`, the same string the editor header row shows) |

`GlobalSettings` and `Profile(_)` both fall under the first row (they live under the
Profiles tab, see the [tab table](nav-category-tab-bar.md)) and keep showing the ambient game's
name, not `"Settings"`.

*Why IDE Mode can safely read `editor_header_info(id)` without a load-order race:*
`GuiApp::update` sets `focused_module` and calls `ensure_draft(&id)` several
lines before `render_title_bar` runs later the same frame, so the draft is already synced
to `id` on every ordinary frame by the time the chip is computed. The `"IDE Mode"`
fallback text only shows when `all_specs` is empty (no modules loaded — there is nothing
to be "the current module"); it is a fixed string, not a re-derivation of the previous
value, so it can't flicker between two names on a module switch.

*Sizing* (2026-07-19): the chip has always sized itself to its text plus fixed padding,
with no cap — fine while the only text it ever showed was a game name, but a
user-authored module `Name` has no length guarantee. `breadcrumb_chip` now wraps its text
in a `LayoutJob` capped at `BREADCRUMB_MAX_TEXT_W` (260px) with an ellipsis overflow
character (the same idiom `render_editor_header_description` uses for the editor header's
description line), so an unusually long name elides instead of growing the chip enough to
crowd the title bar's right-aligned Launch/Cancel cluster. The full text is available as a
hover tooltip when elided. The chip has never been clickable (`Sense::hover` only) in any
mode, so this didn't need a click-behavior decision.

*Middle and right-hand controls* (2026-11-28): the middle of the bar holds the **category tab
bar** (Profiles / Logs / IDE Mode / Settings), centred on the window, with the chip shrinking
first when space is short — placement, widths and the 940px fit arithmetic are in
[nav-category-tab-bar.md](nav-category-tab-bar.md). In launch mode the right side holds Launch
Game / Cancel Launch; otherwise it is empty. The "Monitor Running Sessions (N)" button that
used to sit there is gone: the **Logs** tab replaces it ([session-logs.md](session-logs.md)).
While the log view is open `GuiApp::ui` renders only the title bar and the view below it (no
panels of the layout below).

### Layout: `Mode::Config` — four panels per frame

```
┌───────────── titlebar (render_title_bar) ─────────────────┐
├──────────┬───────────┬──────────────────────────────────┤
│   nav    │  ext_list │        central panel               │
│  panel   │  (module  │   (render_field per visible field, │
│(render_  │   tree,   │    or the custom-env/custom-args   │
│nav_panel)│ render_   │    backend, or General Settings)   │
│          │ ext_tree) │                                    │
├──────────┴───────────┴──────────────────────────────────┤
│         preview footer (launch command / About box)       │
└─────────────────────────────────────────────────────────┘
```

Built in `crate::gui::GuiApp::ui`: `egui::SidePanel::left("nav")` (`NAV_W`, always
shown), `egui::SidePanel::left("ext_list")` (also `NAV_W`, hidden while
`NavSel::GeneralSettings` is selected — General Settings has no modules to browse), a
bottom
`egui::TopBottomPanel::bottom("preview")`, and an `egui::CentralPanel` for the field
editor. *Why hide the module list for General Settings:* that screen edits app-wide
preferences, not extension variables, so a module tree would have nothing to select.

Both left panels size themselves from the one `NAV_W` constant (280.0) rather than
their own literals (2026-07-19, issue #15). They are the same affordance — the left
column of their respective modes — and are meant to stay the same width; `ext_list`
previously carried a duplicate `280.0`, which would have let a tweak to `NAV_W`
silently desync the Config-mode column from the IDE-mode one. `NAV_W` also feeds IDE
Mode's 50/50 split, which sizes itself from "everything right of the nav", so three
call sites now share the single constant.

## General Settings panel

Selecting `NavSel::GeneralSettings` swaps the whole central+preview area:
`crate::gui::GuiApp::render_general_settings_panel` lists app-wide preferences (splash
timeout, default profile, editor-close action, monospace UI font, touch mode, full-width
layout, dynamic preview size, inheritance display mode, games sorting, log retention, show-field-inheritance, enable IDE Mode) via two
helper row layouts, `crates/ritz-app/src/gui.rs:settings_value_row` and
`crates/ritz-app/src/gui.rs:settings_toggle_row`, plus two destructive maintenance
actions (Clean Up Configs → `crate::gui::GuiApp::config_cleanup`; Re-Export Modules and
Plugins → `crate::resources::reexport`) that route through the shared confirmation
dialog rather than firing immediately.

**Games Sorting** (`crates/ritz-core/src/config.rs:GamesSorting`, stored in `general.json`
as `GeneralConfig.games_sorting`, key `GamesSorting`, default `LastPlayed`; a missing key
loads as the default) is a combo row like Inheritance Display Mode. Changing it calls
`GuiApp::refresh_games` so the nav reorders at once. The ordering itself is
`crates/ritz-core/src/config.rs:sort_games`; see [settings-navigation.md](settings-navigation.md).

**Log Retention** (`crates/ritz-core/src/config.rs:LogRetention`, `general.json` key
`LogRetention`, default 10; a missing key loads as the default) is the next combo row
(10 / 20 / 50 / 100 / No limit): how many dated session logs are kept per game. It only
takes effect at the next session start; see [session-logs.md](session-logs.md).

**Enable IDE Mode** (`GeneralConfig.enable_ide_mode`, `general.json` key `EnableIdeMode`,
default **off**; a missing key loads as off) is a checkbox row (`settings_toggle_row`) after
Show Field Inheritance. It shows or hides the IDE Mode tab; see [ide-mode.md](ide-mode.md).
Turning it off is refused while any module draft has unsaved edits (a note under the row says
so).

## Confirmation dialog

Any destructive action (delete game/profile, clear settings, re-export resources,
config cleanup, discarding unsaved module edits) is staged into `GuiApp::confirm: Option<ConfirmAction>`
(`crates/ritz-app/src/gui.rs:ConfirmAction`) instead of executing inline, and carried
out by `crate::gui::GuiApp::render_confirm_dialog` only after the user clicks Confirm in
a modal `egui::Window` (a full-screen `egui::Area` backdrop swallows clicks so only the
dialog is interactive). *Why route everything through one enum instead of five ad-hoc
confirm flags:* one dialog renderer handles the modal chrome/backdrop once; each variant
just supplies its title/message and its own commit logic.

Not every variant need be destructive: the renderer lets an arm override two things —
`confirm_label` (default `"Confirm"`) and `destructive` (default `true`, selecting
`theme::danger_button` over `theme::primary_button`). *Why an override and not a second
dialog renderer:* the modal chrome, backdrop and Cancel wiring are byte-identical — such
an arm differs in one word on one button and in whether that button should read as red.
The one arm that uses it is `ConfirmAction::SaveWithPendingRename`, whose "Apply
Rename" / "Save Changes" affirmatives destroy nothing (see "Save and Rename are independent operations" in [module-editor-save.md](module-editor-save.md)); every other variant takes the destructive defaults.

## Using it

1. Open from the splash (launch mode, Launch/Cancel bar visible) or on its own via
   `run_manager` (Continue always wins on close).
2. Pick a target in the **left nav panel** — a game, a profile, Global Profile, or
   General Settings.
3. Pick a module in the **module tree** (second column) — grouped by author or by
   folder, toggle via **Group by Author** / **Show Inheritance** in the tree's footer.
4. Toggle/edit fields in the **central panel**; left-click a field's checkbox to
   enable/disable it at the current scope, right-click to reset to inherited. The
   colored left bar and checkbox tint show which scope the effective value is coming
   from.
5. Watch the **bottom preview** update live with the resulting launch command.
6. Use **Ctrl+R** to hot-reload both extensions and configs from disk without
   restarting the window (`crate::gui::GuiApp::reload_extensions` +
   `crate::gui::GuiApp::reload_configs`).
7. With *Enable IDE Mode* on (General Settings), switch to the **IDE Mode** tab to open a
   module's manifest editor; inside it,
   **Ctrl+S** saves (when the Save gate holds) and **✕ Close** leaves.
