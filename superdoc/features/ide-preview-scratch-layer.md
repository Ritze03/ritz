# IDE preview — the interactive scratch layer (S5a)

How the IDE preview accepts edits into a scratch layer that never reaches disk, with inheritance shading and the tests that guard it. Part of the [settings GUI](settings-gui.md); the column itself is on [ide-mode.md](ide-mode.md).

## Interactive, into a scratch layer that never reaches disk (S5a)

The column is **fully editable**, and every write it makes lands in
`GuiApp::preview_config` — an ordinary `GameConfig` (`"__preview__"` / `"None"`) handed to
the resolver as the game layer, exactly the way `preset_as_fake_game` does for profiles.
Nothing persists it: no code path hands it to `save_game`, and `persist()` has no arm that
can reach it.

The routing flag is `GuiApp::write_target: WriteTarget { Scope, Preview }`. **It is a
second, orthogonal axis and not a `NavSel` arm, deliberately.** Even before S4b deleted
`NavSel::ModuleEditor`, `nav_sel` in IDE mode was the *same* value whether the manifest
editor column or the preview column was rendering — so `nav_sel` structurally could not
tell "editor writing config" from "preview writing scratch". Since S4b, IDE mode does not
touch `nav_sel` at all (see "Two modes" in [settings-window.md](settings-window.md#two-modes-modeconfig-and-modeide)), so it has even less to say about which
column is rendering. `set_scoped`, `unset_scoped` and
`current_scope_value` therefore branch on `write_target` **before** their `nav_sel` match.
(Same reasoning that made `Mode` a separate axis from `NavSel`.)

Three guards keep a preview toggle off the user's disk, and all three are load-bearing:

1. **`GuiApp::with_preview_writes`** wraps the body call and restores
   `WriteTarget::Scope` after it. *Why a closure rather than an assignment after the
   call:* the restore lives inside the wrapper, so no `return` in the caller's closure
   body can skip it — and both `render_module_settings_body` and the `push_id` block
   around it contain early returns. A `write_target` stuck on `Preview` would be the
   worst failure mode: the *next* Config-mode edit would silently vanish into scratch.
2. **The `changed` bool from the preview call is explicitly discarded.** Outside IDE mode
   that bool feeds `ui()`'s `changed`, which calls `persist()`. `persist()` is itself a
   no-op under `Mode::Ide` (S4b), but letting `changed` escape this closure would still be
   wrong to rely on — nothing outside the scratch layer changed, so there is nothing to
   report upward regardless.
3. **A snapshot assertion.** `serde_json::to_value` over **all three** config stores —
   `game_config`, `global_config` and `editing_preset_buf` — is taken before the body call
   and `debug_assert_eq!`d after. This replaces the old `debug_assert!(!changed)` (which
   could not survive an interactive preview) with an assertion of the property that
   actually matters — it checks the *destination*, not the messenger, so it stays
   meaningful however the write path is later refactored.

   *Why all three and not `game_config` alone* (2026-07-19, issue #39): it started as
   `game_config.config.modules`, then widened to the whole `GameConfig`, but `game_config`
   is only the store a field write lands in when `nav_sel` is `NavSel::Game(_)`. The whole
   premise of S4b is that IDE mode leaves `nav_sel` wherever the user last had it, so this
   preview legitimately renders with `GlobalSettings` or `Profile(_)` selected — and a leak
   would then land in `global_config` or `editing_preset_buf` and sail straight past a
   game-only snapshot. It would not even stay in memory: the next unrelated edit anywhere
   calls `persist()`, which writes `global.json`. Snapshotting every reachable store means
   the guard no longer silently depends on which scope happens to be selected.

`poll_detect` is the one writer outside that wrapped region: it runs at the frame tail,
after the restore, so `Detect` captures the `write_target` in force when the detection
started and `poll_detect` re-establishes it for the write. It also returns `changed` only
for `WriteTarget::Scope`, for guard #2's reason. Without this, the `window_class`
**Detect** button — which becomes live along with the rest of the preview — would land its
result in the real game config, bypassing all three guards.

### Inheritance shading in the preview (2026-07-19, issue #8)

`write_target` is also what picks the **parent-preset chain** that inheritance depth
badges shade against. `crate::gui::GuiApp::field_chain` — extracted from the inline
`match` that used to sit in `render_module_settings_body` — returns
`preview_preset_chain` under `WriteTarget::Preview` and dispatches on `nav_sel`
otherwise.

*Why `Preview` needs its own arm at all:* S4b stopped forcing `nav_sel` away from
`Game`/`Profile` while the preview renders, so without the arm a preview opened from a
Profile screen would shade against **that screen's** chain — a layer the preview is not
resolving through.

*Why the arm returns a real chain and not `Vec::new()`:* empty was the conservative
first cut and it was wrong in one reachable case. `set_preview_game` points the preview
at a game whose profile may have parents, and `resolve_specs_for_preview` genuinely
resolves fields to `Provenance::Preset` through that chain — so hard-empty dropped the
depth badge for exactly the values Config mode's Game view badges. Same value, two
screens, two answers. With **no** preview game selected the chain is empty and the depth
stays `None`, which remains correct: there is nothing to point at.

*Why `preview_preset_chain` is a second copy of what `preview_preset` already holds:*
`preview_preset` is pre-**merged** (one `Preset` with the parent chain folded in), which
is what the resolver wants and what the badge cannot use — merging is precisely what
destroys the "which link set this" information the badge exists to show. Both are cached
by `set_preview_game` rather than rebuilt in the render path, because rebuilding costs
one `load_preset` per link and rendering happens every frame.

Pinned by `ide_preview_shades_against_its_own_preset_chain_not_nav_sels`, which asserts
all three: a real deepest-first chain for a preview game with a parented profile, an
empty one for no preview game, and that neither is `nav_sel`'s.

### Test coverage of the guards (2026-07-19, issue #16)

`set_scoped`/`unset_scoped`'s routing has been pinned since `ec4422b`
(`preview_write_target_routes_to_preview_config_not_game_config` and its `Scope`
counterpart). Issue #16 closed the remaining three holes — the tripwire in guard #3 is a
`debug_assert_eq!`, which **compiles out in release**, so a regression in an untested guard
would panic for a developer and silently corrupt config for a release user:

- `buffer_scope_tag_namespaces_preview_away_from_every_real_scope` — the preview tag
  differs from every real scope's, the *composed* key (not just the tag) differs, no two
  real scopes collide with each other, and the `Preview` early return wins over every
  `nav_sel` arm below it.
- `with_preview_writes_restores_the_previous_target_even_on_early_return` — restore holds
  for a straight-line closure, for a closure that returns **early** (the case the wrapper
  exists for), when entered from `Preview` already (the case that distinguishes
  save-and-restore from a hardcoded `= Scope`), and two calls deep.
- `poll_detect_restores_the_captured_target_and_reports_changed_only_for_scope` — a
  `Preview` detection lands in the scratch layer under the `"preview"` buffer key, leaves
  `game_config` untouched, restores `write_target`, and reports `changed = false`; the
  `Scope` case is asserted in the mirror image.

Each was proved non-vacuous by breaking the guard, watching the test fail, and restoring
it — including the subtle variants (hardcoding the restore to `Scope`, dropping
`poll_detect`'s re-establish, returning `changed` unconditionally). *Why that mattered
here specifically:* these guards are all save/restore pairs, and a test that only ever
enters from the default state passes with and without the restore — implying coverage that
does not exist.
