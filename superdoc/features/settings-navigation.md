# Navigation panel — header, body and bottom band

The left-hand navigation panel (`render_nav_panel`): body, bottom band, `NavSel`, tree rows and the "Global Profile" label. The header's category tab bar is on [nav-category-tab-bar.md](nav-category-tab-bar.md); the module list is on [module-tree.md](module-tree.md). Part of the [settings GUI](settings-gui.md).

## Navigation panel

`crate::gui::GuiApp::render_nav_panel` splits into a header, a scrollable body, and a
fixed-height (198px) bottom band. The header is constant across both modes; the body and
the band swap on `Mode`.

The header's category tab bar (the first element of the panel) is documented in [nav-category-tab-bar.md](nav-category-tab-bar.md).

- **Body** — `Mode::Config`: `GuiApp::render_nav_tree`, wrapped in the `nav_live`
  disable-while-dirty gate — **unless** `nav_sel == GeneralSettings`, which renders
  nothing at all (see the [category table](nav-category-tab-bar.md)). `Mode::Ide`: `GuiApp::render_ide_module_tree` — the
  load-error banner (rehomed from `ext_list`, which IDE mode drops; losing it in an
  *authoring* mode would mean writing broken JSON and getting silence) over
  `render_ext_tree` across the unfiltered `all_specs`, with `show_inheritance = false`
  (IDE mode edits manifests, not scopes, so inheritance badges describe nothing).
  **The IDE tree is deliberately NOT gated by `add_enabled_ui`** — it is the primary
  navigation there, and locking it on a dirty draft would mean you can never leave the
  module you just typed into. Per-row dirty markers replace locking (S4).
  Selection lives in `ide_selected` (an index into `all_specs`, distinct from
  `selected_ext`, which indexes `cur_specs` — different lengths and orderings). `leaf`
  writes the index directly and never focuses the editor, so the click is turned into a
  `GuiApp::focus_module` call *after* the tree renders.

  **`ide_selected` is re-anchored by module id across every reload** (2026-07-19, issue
  #37), the same treatment `rebuild_cur_specs` has always given `selected_ext`.
  *Why:* `context::load_extensions` re-sorts alphabetically by `meta.name` on every call,
  so any reload that adds, removes or renames a module renumbers the rows under a raw
  index. `GuiApp::reload_extensions` therefore remembers `all_specs[ide_selected].id()`
  before the load and calls `GuiApp::anchor_ide_selection` after it; the three operations
  that move focus to a module which did **not** exist under that id a moment ago —
  `perform_fork`, `perform_create`, `perform_rename` — re-anchor a second time on the new
  id, because the id `reload_extensions` remembered is the pre-operation one. (Rename is in
  that list because it changes `meta.name`, the sort key itself: the module changes rows
  without its file moving.)

  *Why the fallback for a vanished id is "keep the index, clamped" rather than "snap to
  row 0":* the id disappears on **delete**, and there the row that shifted into the old
  index is exactly the deleted module's next neighbour — where a list selection should
  land. Row 0 would throw the user back to the top of the tree from wherever they were
  working. The clamp is what keeps the index in range so the `Mode::Ide` reopen invariant
  can still find a module to reopen after the last row is deleted.

  What this fixes, concretely: the tree highlighting a different row than the editor is
  editing after Fork/Create/Rename, and — because `save_module` clears focus and lets the
  reopen invariant re-focus `all_specs[ide_selected]` — **Save** landing the user on an
  arbitrary neighbour instead of the module they just saved.
- **Bottom band** — `Mode::Config`: `GuiApp::render_nav_settings`, context-specific
  controls for whatever's selected. `Mode::Ide`: `GuiApp::render_ide_nav_footer` —
  Group by Author, a full-width **+ New Module**, and Open Folder. It deliberately
  omits **Show Inheritance** (no scope in IDE mode) and **Clear Settings** (it clears
  stored *config*; IDE Mode edits manifests and must never touch config).

  *Why "+ New Module" now has only one place it lives* (2026-07-19): the Config-mode
  `ext_list` header used to carry its own glyph-only **+** button calling the same
  `GuiApp::open_create_dialog` handler. IDE Mode has taken over module creation and
  editing, so that second entry point was removed as dead weight — `open_create_dialog`
  itself is unchanged and still backs this IDE-mode button.

  **Open Folder here opens `Paths::user_extensions()`** (`~/.config/ritz/extensions/`),
  not `games_dir()` — IDE Mode edits module *manifests*, and that is where they live
  (2026-07-19). The Config-mode module footer (`GuiApp::render_modules_footer`) has an
  identical-looking Open Folder button; as of 2026-07-19 **it opens the same folder**,
  with the same "Open the user extensions folder" hover tooltip. It used to open
  `games_dir()`, which had nothing to do with the module tree it sits under — both
  buttons live beneath a module tree, so both mean the same thing.

- **`NavSel`** (`crates/ritz-app/src/gui.rs:NavSel`) is the four things the tree can
  select: `GeneralSettings`, `GlobalSettings`, `Profile(name)`, `Game(appid)`. Switching
  it clears `text_buffers`/`multi_edit` (in-progress edits) and reloads whichever config
  the new selection needs.
- **Tree rows** — Global Profile (label only; the `NavSel` variant, file, and scope are
  still `GlobalSettings`/`global.json`/global scope, see
  [TERMINOLOGY.md](../meta/TERMINOLOGY.md)) is the always-visible top row;
  below it, two `egui::CollapsingHeader`s list **Profiles** (pinned ones first, by
  slot 1–10, via `crate::gui::GuiApp::assign_pin`) and **Games**. `+ Add profile` /
  `+ Add game` switch the bottom band into a create-name form
  (`GuiApp::creating_profile` / `GuiApp::creating_game`).
- **Running rows** — while a game session is live (found by `GuiApp::refresh_live_sessions`),
  `GuiApp::render_nav_tree` adds a "Running" caption plus one accent-coloured row per
  session above the Global Profile row (Config mode only; IDE mode's nav is the module
  tree). Standalone only (never in the editor opened during a game launch). Clicking one
  opens the full-window session monitor on that session and leaves the nav selection alone.
  See [session-logs.md](session-logs.md). *Why the top of the tree:* a running game is the one
  thing that is time-sensitive, and the row is absent when nothing runs, so it costs no
  space the rest of the time.
- **Games order** follows the `GamesSorting` app setting (see
  [settings-window.md](settings-window.md)): *Last Played* (default) lists the most
  recently launched game first, then never-played games alphabetically; *Alphabetically*
  is case-insensitive by display name. `GuiApp::games` is kept in that order by
  `GuiApp::refresh_games` (via `crates/ritz-core/src/config.rs:Paths::list_games_sorted`),
  so the nav, the IDE preview-game selector and "first game" fallbacks all share it.
  *Why a launch timestamp in the game file:* ritz records nothing else per game, and the
  game file already holds the per-game identity (`GameMeta`), so
  `GameMeta.last_played` (`LastPlayed`, unix seconds, optional) lives there; see
  [process-supervisor.md](process-supervisor.md).
- **"Global Profile" is a pure UI label for the global scope, not a Profile.** Since
  2026-07-19 the nav tree row and the edit-context banner ("Editing Global Profile —
  applies to all games") show the global scope layer (see
  [scoped-config.md](scoped-config.md)) under "Global Profile" instead of the old
  "Global Settings". *Why:* decision 9 in
  [ide-mode.md](../brainstorm/ide-mode.md) — naming consistency with "Profiles" in the nav,
  since it is still the base layer under everything. Do **not** read it as the Profile
  term (a reusable named bundle, on disk `profiles/<name>.json`): the global scope has no
  `Parent` chain, is not assignable to a game, is not one of the bundles under
  `profiles/`, and is not stored at `profiles/global.json` — it stays at `global.json`
  (`crates/ritz-core/src/config.rs:Paths.global_config`; the same `Preset` struct is
  reused to read and write that file, which does not make it a Profile). The
  `NavSel::GlobalSettings` variant, its field name and the filename are unchanged by the
  rename; only the string rendered on screen changed.
  Selecting anything in the tree drops those half-finished states through the single
  `GuiApp::reset_nav_transients` helper (2026-07-19, issue #14), which clears
  `creating_profile`, `duplicating_preset`, `creating_game` and `text_buffers`. *Why one
  method:* the three `NavAction::Select*` arms each repeated those four lines, so a new
  nav-transient field had to be remembered in three places. The two `StartCreate*` arms
  deliberately do **not** call it — they *enter* a transient state rather than leave
  one, and `StartCreateProfile` must preserve `duplicating_preset`, which the "Duplicate
  profile" context-menu item sets just before raising the same `creating_profile` flag.
  There is **no General Settings row in the tree** — it is reachable only from the
  category tab bar. *Why removed:* with the bar present the row was a second, competing
  control for the same destination. Selecting it left the bar reading "Profiles"
  while the panel showed General Settings, and picking any profile or game afterwards
  silently flipped the bar's category. One destination, one control. This is a
  deliberate Config-mode rendering change (user-confirmed) and supersedes the earlier
  "Config mode stays pixel-identical" constraint for this row alone.
- **Inheritance indicators in the tree** — each profile/game row can carry an
  inheritance icon or number showing how deep in the profile parent chain it sits,
  driven by `GeneralConfig::inheritance_display`
  (`crates/ritz-app/src/gui.rs:profile_depth_color` computes the per-depth color shade).
  See [scoped-config.md](scoped-config.md#profile-chain-depth-indicators) for the
  chain-depth model this visualizes.
- **Bottom band per selection** (`crate::gui::GuiApp::render_nav_settings`):
  - *Profile* — rename (Enter commits, `crate::gui::GuiApp::rename_preset`), pin
    toggle/slot picker, **Parent** combo (any other profile; a selection that would
    introduce a cycle is shown disabled and red via
    `crate::context::chain_would_have_cycle` rather than rejected server-side), Delete
    and Duplicate buttons. Rename and Delete both re-point **every** stored reference to
    the profile — games' `Preset`, other profiles' `Parent`, the general-config
    `DefaultPreset` — via the shared `crate::gui::GuiApp::retarget_preset_references`; see
    [scoped-config.md](scoped-config.md#renaming-or-deleting-a-profile-sweeps-every-reference-to-it)
    for why a leftover reference resurrects when the name is reused (issue #36).
  - *Game* — editable AppID (Enter renames the on-disk file via
    `crate::gui::GuiApp::rename_game_appid`), editable Name, a **Profile** combo
    assigning which preset the game uses, an **Open Logs** button (opens the game's
    session-log folder) and Delete. See [session-logs.md](session-logs.md).
  - *General Settings/Global Profile* — empty; their controls live in the central panel
    instead.
