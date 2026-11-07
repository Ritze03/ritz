# IDE Mode applied log — issue #41 and S4b

Applied-log entries for 2026-07-31 (issue #41) and 2026-07-19 (S4b), in log order. Index: [ide-mode-applied-log.md](ide-mode-applied-log.md).

## 2026-07-31 — issue #41: Config-mode MODULES tree lock keys off `unsaved_drafts`, not `drafts`

**The bug:** enter IDE mode, focus (not even edit) more than one module, switch to
Profiles — the Config-mode MODULES tree (`ext_list`, `gui.rs`'s `tree_live`) locked and
**stayed locked permanently**, with no route back short of re-entering IDE mode and
manually closing every stray draft, or restarting the app.

**Why: the multi-draft model (S4a, see [ide-mode-applied-s4a-s5.md](ide-mode-applied-s4a-s5.md)) vs. the tree lock's original assumption.**
`drafts: IndexMap<PathBuf, ModuleDraft>` is deliberately **insert-if-absent, never
clear** (S4a, "Insert-if-absent, never clear" doc comment on `ensure_draft`) — merely
*focusing* a module in IDE mode inserts a clean draft for it via `sync_focused_draft`,
called every frame. That's by design: the whole point of multi-draft is "switch to
another module, copy something, go back and paste it" (the user's own words, see "Multi-draft editing" in [ide-mode.md](ide-mode.md#multi-draft-editing)), so a draft opened once must survive being looked away
from.

The Config-mode tree's lock (`let tree_live = self.drafts.is_empty()`) predates that
model. It was written when leaving IDE mode always meant "the one single draft is gone"
— true back when there was only ever one `Option<ModuleDraft>` slot, and still true for
`NavCategory::Ide` itself, whose own tree deliberately **never locks** (see "Multi-draft editing" in [ide-mode.md](ide-mode.md#multi-draft-editing) — "the tree never locks in IDE mode... a per-row dirty dot... shows
unsaved state instead of gating navigation"). But `self.drafts.is_empty()` checks the
*whole accumulated map*, and leaving IDE mode for Profiles or General Settings was never
designed to empty that map:

- `select_nav_category(GamesProfiles)` calls `close_focused_draft`, which drops
  **exactly the focused draft** and leaves every other open draft alone — deliberately,
  per `nav_category_drops_draft`'s doc comment (issue #35): "asking `any_unsaved` made a
  background draft... raise a prompt for a click that would never have touched it."
- `select_nav_category(GeneralSettings)` clears `focused_module` and leaves **every**
  draft in the map — also deliberately (S4a's "Coming back from IDE mode" comment).

So once more than one module was ever focused in a session, `self.drafts.is_empty()`
could never go back to `true` through either exit — the Config-mode tree was gated on a
set the rest of the multi-draft design explicitly keeps non-empty on purpose.

**The fix (direction (i) from the two the scout who diagnosed this offered — narrow the
gate, don't sweep the map):** `tree_live` now reads
`self.unsaved_drafts.is_empty()`, the same "genuinely at risk of being lost" predicate
`nav_category_drops_draft`/`close_needs_confirm`/the Config-mode **left nav**'s own lock
already use ([module-editor.md](../features/module-editor.md), "Locked trees while editing").
`unsaved_drafts` is refreshed on every relevant mutation (`refresh_unsaved_drafts`,
including inside `close_focused_draft`) and only ever contains a draft with real
unsaved work (`ModuleDraft::has_unsaved_work`) — a clean background draft, however many
of them accumulated, no longer holds the tree locked. A genuinely *dirty* background
draft still does — nothing is silently discarded — and stays resolvable exactly the way
it already was: re-enter IDE mode and Save/Discard it, or focus it and Close.

**Why not direction (ii) (sweep every clean background draft on exit instead):**
rejected — it would have meant `select_nav_category`'s `GamesProfiles`/`GeneralSettings`
arms start mutating `self.drafts` beyond the one entry each is documented to touch,
directly re-opening the exact two `nav_category_drops_draft` guarantees issue #35 (see
[module-editor-unsaved-guards.md](../features/module-editor-unsaved-guards.md)) went to some trouble to establish: `GeneralSettings` "keeps every
draft", and `GamesProfiles` "drops exactly one draft... and nothing else". Narrowing the
*gate* instead of widening the *sweep* leaves both of those invariants, and every test
that pins them, untouched.

Fix and tests: `crates/ritz-app/src/gui.rs` (`tree_live` at the `ext_list` panel);
`leaving_ide_for_profiles_reenables_the_config_tree_after_multiple_focuses` and
`a_dirty_background_draft_keeps_the_config_tree_locked_after_leaving_ide` in the same
file's test module.

## 2026-07-19 — S4b: delete `NavSel::ModuleEditor` and its machinery

Pure refactor, zero intended behaviour change. Deleted the enum variant S4a's "Deliberately
deferred to S4b" note called out, plus everything that existed only to serve it. Behaviour,
symbols and full rationale live in
the [settings GUI pages](../features/settings-gui.md) (search them for `S4b`);
only what this changes about *the plan/state model* and what turned out non-mechanical are
recorded here.

**Deleted:** `NavSel::ModuleEditor(String)` (and its match arms in `cur_specs_filter`,
`resolve_specs_for_editing`, `persist`, `set_scoped`/`unset_scoped`, `render_ext_tree` ×2,
`reselect_current`, `render_nav_settings`, `clear_current_settings`,
`render_module_detail_header`, `buffer_scope_tag`); `editor_return: Option<NavSel>`;
`editor_exit_target` (pure fn); `config_autosave_held` (pure fn); `pending_config_write:
bool`; `flush_config_writes_if_clean`. **Renamed:** `open_module_editor` →
`GuiApp::focus_module` (no longer touches `nav_sel` at all — see below);
`exit_module_editor` → `GuiApp::close_focused_draft` (drops the focused draft and clears
focus; no "prior view" to restore any more). **Added:** `GuiApp::focused_module:
Option<String>`, the field `GuiApp::focused_module()` (the accessor S4a introduced) now
reads instead of `nav_sel`.

**The state-model payoff, realized:** `nav_sel` and "which module has focus" are now
genuinely on separate axes. Entering IDE Mode (`select_nav_category(NavCategory::Ide)`),
switching focus within it (`focus_module`), Fork/Create/Rename, Save, and Discard all leave
`nav_sel` completely alone — it keeps naming whichever real config scope (General / Global /
Profile / Game) was last selected, for the entire duration of an IDE session. The one
deliberate exception is `delete_module`, which still resets `nav_sel` to the ambient game
(alongside clearing focus) — reproducing, on purpose, the same "give up and land on the
ambient game" outcome the pre-S4b code got as a side effect of overwriting `nav_sel`.

**Found during S4b, not anticipated by the plan or S4a's notes — two live correctness bugs
the refactor would otherwise have introduced**, both because code inside
`render_module_settings_body` (shared by Config mode's fields and the IDE preview column)
read `self.nav_sel` directly, relying on the old invariant that it was always
`ModuleEditor(_)` — and therefore always fell through to a `_` catch-all — while the IDE
preview rendered. Once IDE Mode stopped forcing `nav_sel` to a module-editor value, `nav_sel`
could be `GlobalSettings` or `Profile(_)` (whatever screen was active before entering IDE
Mode) **for the entire time the preview renders**, so any code path that switched on
`nav_sel` without first checking `write_target` would silently start behaving differently
depending on which screen the user came from:

- **`GuiApp::editing_scope_color`** (picks the scope-tint colour for a value set at the
  editing layer) fell to `_ => COL_GAME` under old `nav_sel`. Without a
  `write_target == Preview` guard, a value set in the preview after entering IDE Mode from
  Global Profile or a Profile screen would have painted **red or green instead of blue** —
  a real, user-visible colour regression with no code path exercising it before this stage
  (the invariant that prevented it literally becomes false the moment `NavSel::ModuleEditor`
  is deleted).
- **The `field_chain` computation inside `render_module_settings_body`** (drives the
  preset-inheritance depth badge on a field) matched on `nav_sel` with `Game(_)`/`Profile(_)`
  arms and a `_ => Vec::new()` fallback. Same failure shape: without the same
  `write_target == Preview` guard, the preview would start drawing preset-depth badges that
  describe a screen it isn't showing.

  *Superseded in part, 2026-07-19 (issue #8):* this computation now lives in
  `GuiApp::field_chain`, and its `Preview` arm returns the preview's **own**
  `preview_preset_chain` rather than `Vec::new()`. The guard above was right about
  *which* chain must not be used; returning empty also dropped the badge in the case
  where the preview does resolve through a real preset chain. See [Inheritance shading in the preview](../features/ide-preview-scratch-layer.md#inheritance-shading-in-the-preview-2026-07-19-issue-8).

Both are fixed by checking `self.write_target == WriteTarget::Preview` first (mirroring the
guard `buffer_scope_tag`/`set_scoped`/`unset_scoped`/`current_scope_value` already had) —
provably equivalent to the old always-`ModuleEditor(_)` behaviour, since the IDE preview's
only call to `render_module_settings_body` always runs inside `with_preview_writes`. *Lesson
for future stages:* "reads `nav_sel` directly" was not on the enumerated match-arm list
because these two sites don't mention `NavSel::ModuleEditor` at all — they rely on it being
unreachable by omission (a bare `_`/wildcard arm). Grepping for the variant name would have
missed both; only tracing every `self.nav_sel` read against "is this reachable while
`write_target == Preview`" found them.

**A third, subtler fix in the same family:** `Detect::mode` (added earlier specifically to
catch "started in IDE preview, user left IDE mode" since `nav_sel` alone didn't always
change on that transition) only compared `d.mode == Ide && self.mode != Ide` — one direction.
That was sufficient pre-S4b because entering IDE Mode *also* always changed `nav_sel` to
`ModuleEditor(_)`, so `cancel_stale_detect`'s `nav` comparison covered the *other* direction
(Config → IDE) for free. S4b removes that free coverage: a detection started in Config mode
while `nav_sel` was, say, `Game("42")`, left running while the user switches into IDE Mode
(which no longer touches `nav_sel`), would see `d.nav == self.nav_sel` **and** the
one-directional `mode` term both false — uncancelled — and write into `game_config` days
after the user moved on to an unrelated module's manifest. Widened to a full
`d.mode != self.mode` comparison, symmetric in both directions.

**Test changes** (46 → 45 app tests): `editor_exit_target_restores_prior_view_or_falls_back_to_game`
deleted outright (the function it tested no longer exists). The three
`config_autosave_held(draft.dirty())` assertions (across two tests) were rewritten as plain
`draft.dirty()` assertions — same fact, minus the wrapper — per this doc's own instruction
not to delete a test just because it stops compiling. Two multi-draft tests
(`confirming_a_tab_click_discards_and_completes_the_switch`,
`confirming_close_discards_and_clears_focus_leaving_nav_sel_untouched`) were rewritten:
their old assertions checked `nav_sel` being restored to a value stashed in `editor_return`,
a mechanism S4b deletes outright; the rewrites assert the property that actually holds now
— `nav_sel` is left **exactly** as it was, and `focused_module` is cleared. Every other
`NavSel::ModuleEditor(_)`-touching test needed only a mechanical field swap
(`app.nav_sel = NavSel::ModuleEditor(id)` → `app.focused_module = Some(id)`).

**Confirmed still holding, not re-litigated:** the "Config-mode editor path was already
dead" finding from S4a — `render_module_editor(.., header_inline = true)` is unreachable
because `focused_module()` (now reading the new field) is still only ever `Some` while
`Mode::Ide`, since nothing outside `focus_module`/`select_nav_category(Ide)`/
Fork/Create/Rename ever sets it, and all of those run only from inside an
already-`Mode::Ide` session.
