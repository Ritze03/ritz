# IDE-mode preview column, preview game selector and resolution

The right-hand WYSIWYG preview column of `Mode::Ide`, the "Preview against" game selector, and how the column resolves its specs. Part of the [settings GUI](settings-gui.md); the scratch layer is on [ide-preview-scratch-layer.md](ide-preview-scratch-layer.md), buffer keys on [ide-preview-buffer-keys.md](ide-preview-buffer-keys.md), the design record in [brainstorm/ide-mode.md](../brainstorm/ide-mode.md).

## IDE Mode is opt-in (2026-11-28)

General setting **Enable IDE Mode** (`crates/ritz-core/src/config.rs:GeneralConfig::enable_ide_mode`,
`general.json` key `EnableIdeMode`, default **off**, serde default so old files load as off;
row in `GuiApp::render_general_settings_panel`). *Why:* the user wants IDE Mode hidden by
default so it does not confuse regular users.

- Off: `GuiApp::render_tab_bar` does not draw the **IDE Mode** tab (the title-bar group is
  three tabs wide, see [nav-category-tab-bar.md](nav-category-tab-bar.md)).
- **The only way into `Mode::Ide`** is `GuiApp::select_nav_category(NavCategory::Ide)`, reached
  from the tab (`handle_tab_click`) or a confirmed discard (`apply_discard_edits`). It returns
  early while the setting is off, so no other route can enter. Checked and found nothing else:
  no keyboard shortcut switches mode (Ctrl+R and Ctrl+S only act inside the current mode),
  `GuiApp::new` always starts in `Mode::Config`, `focus_module` and the fork/create/rename
  paths that set `focused_module` are reachable only from IDE-mode UI or from
  `select_nav_category(Ide)`, and there is no "edit module" button in Config mode.
- The setting lives under Settings, so the user is never in IDE mode while toggling it.
  *Switching it off with unsaved drafts is refused* (the toggle ignores the click and a note
  says to save or discard first): the cheapest safe option. Hiding the tab with work open
  would strand the draft, and the Config-mode nav tree stays locked while any draft is
  unsaved, so the user could not even leave the stuck state. The window-close guard is
  unchanged. An external edit of `general.json` reloaded with Ctrl+R while in IDE mode can
  still switch it off underneath; the Profiles / Settings tabs remain, so nothing is stuck.

## IDE-mode preview column (`GuiApp::render_ide_preview_panel`)

The right-hand `ide_preview` `SidePanel` in `Mode::Ide`: a WYSIWYG render of the module
under edit — `render_module_settings_body(.., full_width = true, read_only = false,
show_legend = preview_game.is_some())` — over a nested
`TopBottomPanel::bottom("ide_launch_band")`. The band is declared **before**
the inner `CentralPanel`; nested panels obey declaration order exactly like top-level
ones. *Why nest it here instead of a full-width footer:* the launch string belongs to the
preview, and the space under the editor column is the diagnostics band.

The launch band shows the assembled command and **nothing else**. The env-overwrite lint
used to render here too; it moved to `ide_editor_band` on 2026-07-19 so the same warning
isn't on screen twice, and so this panel stays about what the launch *is* rather than
what's wrong with it.

## Preview game selector (S5b)

A `ComboBox` in the **IDE nav footer** (`GuiApp::render_ide_nav_footer`), in the space
above Open Folder / New Module, labelled "Preview against". It lists **None** (first, and
the default) plus every configured game from `self.games`, refreshed by `refresh_games()`
on entry to IDE mode (`select_nav_category`'s `NavCategory::Ide` arm). Picks are collected
as a deferred `Option<Option<String>>` intent and applied after the panel closure, which
already holds `&mut self`.

- **Never remembered.** There is deliberately no `GeneralConfig` field behind it and
  nothing written to disk; every app start begins at None. (User requirement, stated
  twice.)
- `GuiApp::set_preview_game` **seeds from** the game — `preview_config` becomes a *clone*
  of `paths.load_game(appid)` (empty `GameConfig` if absent), so the preview opens showing
  that game's real settings and every edit mutates only the clone. It is never written
  back. The game's preset (`config.modules.preset`, else `default_preset`) is loaded and
  merged with its parent chain via `collect_parent_chain` + `merge_modules` and cached in
  `preview_preset` — presets are **not** re-read from disk inside the render path, which
  runs every frame. The **unmerged** chain is cached alongside it in
  `preview_preset_chain` (index 0 = the game's own profile, 1 = its parent, …) for the
  inheritance depth badge, which cannot use the merged form — see [Inheritance shading in the preview](ide-preview-scratch-layer.md#inheritance-shading-in-the-preview-2026-07-19-issue-8).
- **It does not call `switch_game`.** That overwrites `appid`, `game_config`, `preset` and
  rebuilds `cur_specs` — it would change what Config mode edits and what would actually
  launch, as a side effect of moving a preview dropdown. The two jobs share shape, not
  state.
- Either way it drops the `"preview"`-tagged `text_buffers` / `multi_edit` entries, since
  the resolution base changed underneath them.

## Resolution and the launch band

- **`GuiApp::resolve_specs_for_preview`** = `resolve::resolve(specs, Some(&preview_config),
  preview_preset.as_ref(), Some(&global_config))`. Both halves of the column — the form
  body and the launch band — resolve through it, so they can never disagree. The real
  `global_config` is included because it is a genuine layer of the launch being predicted;
  only the game/profile layers are scratch. `resolve_specs_for_editing` is left untouched
  (a `nav_sel` arm there could not have distinguished the two columns anyway).
- **One spec list for both halves.** `ide_specs` is `all_specs` filtered by
  `applies_to(preview_appid)` when a preview game is selected, and `game_specs()` (the
  ambient game's set) otherwise,
  with the draft snapshot spliced over its entry or **appended** when the module isn't in
  the list at all. *Why the preview-game filter:* with a game selected, filtering by the
  *ambient* `appid` would silently omit modules gated to the previewed game and include
  modules gated to the ambient one. *Why the append:* the IDE tree browses the unfiltered
  `all_specs`, so opening a module that doesn't apply would otherwise show a preview that
  silently ignores everything you type.
- **`resolve_specs_for_editing`** (S3b) is `resolve_for_editing` with the spec list as a
  parameter; `resolve_for_editing` delegates to it with `cur_specs`. *Why it was needed:*
  every arm previously said `&self.cur_specs` literally, ignoring any list the caller had
  in hand — inert while the only consumers used `cur_specs`, but it silently blanks badges
  and whole preview bodies for any module outside it. `render_ext_tree` now resolves
  against its own `specs` parameter for the same reason.
- **No "Previewing against: {game}" line** inside the band: the nav footer's selector both
  shows *and* chooses the binding, so a second, non-interactive statement of the same fact
  three columns away would only be a thing that can go stale. The Config-mode footer's copy
  of that line was deleted in S4a (2026-07-19) — it named the *ambient* game while the
  preview resolves against the scratch layer, so it contradicted a settled decision.
