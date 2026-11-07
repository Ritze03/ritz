# Brainstorm: IDE Mode — code findings, open items and staging

The code-findings snapshot, the ranked open items and the staged plan (S1–S6) from the IDE Mode brainstorm. The goal, agreed design and decisions are in [ide-mode.md](ide-mode.md); what shipped, stage by stage, is in [ide-mode-applied-log.md](ide-mode-applied-log.md).

## Code findings

**STALE: pre-S1 snapshot.** These findings describe the code before S1-S5 (for example
`NavSel::ModuleEditor`, since deleted by S4b). Kept as the record of what motivated the stages; do
not read them as the current code. See [the applied log](ide-mode-applied-log.md) for what shipped.

### Confirmed (file:symbol)

- `set_current` and `unset_current` both open with
  `self.cur_specs.get(self.selected_ext)` and route `NavSel::ModuleEditor(_)` into the **Game**
  arm → `self.game_config.set_value`. **Additional finding:**
  `NavSel::GeneralSettings` sits in the same arm, so General Settings edits also write to
  `game_config` — a second latent bug, distinct from the ModuleEditor one.
- **`poll_detect` writes `self.game_config` directly, bypassing `set_current`
  entirely** — window-class detection performed while in IDE mode would persist straight to the
  real game config.
- `preset_as_fake_game` — exact precedent for the scratch-layer approach.
- `remap_one_scope` — private, pure over `&mut AuthorsMap`, trivially made
  `pub`.
- Draft→preview splice in `gui.rs` uses `position(|s| s.id() == draft.id)`.
- `render_field`'s fixed 260px label reserve (in `gui.rs`, with a twin elsewhere in the file).
- `text_buffers.clear()` fires on nav actions in `gui.rs`.
  `text_buffers` is keyed `spec.id()::var` with **no scope tag**, unlike
  `multi_edit`, which IS scope-tagged — the fix must **add the tag**, not just skip
  the clear.
- `ComboBox::from_id_salt(&field.variable)` is salted by variable ONLY; explicit
  `egui::Id::new(("text_edit", &key))` in `gui.rs`. **There is no `ui.push_id` anywhere in
  gui.rs** — nothing namespaces anything today.
- `name_collides` compares only against on-disk specs; all three call sites
  pass `self.all_specs`.
- `perform_fork` sources `self.all_specs` — disk, not draft.
- The 743px clamp is copy-pasted at exactly three sites in `gui.rs`.
- `editor_return`, `editor_exit_target`, nav-away draft drop,
  `flush_config_writes_if_clean`, `pending_config_write`,
  `config_autosave_held` all hang off `NavSel::ModuleEditor` and become dead when it's
  deleted — **plus four unit tests die with them**.

### Refuted — recorded so nobody re-derives them

- **`apply_tri` does NOT contain the `cur_specs[selected_ext]` lookup**; it's a
  pure dispatcher. But it forwards to both writers, so it needed a pass-through `spec`
  parameter of its own: the lookup **deletion** lands in two functions (`set_current`,
  `unset_current`), but the **signature change** touches three (those two plus `apply_tri`).
- **The splice does NOT silently no-op for a renamed draft.** `snapshot()`
  clones `ext` and folds in `sections`, while identity edits are deliberately held in
  `PendingIdentity` OUTSIDE the snapshot — so `snapshot().id() == draft.id`
  always holds today. **An `origin_id` field is NOT needed** unless identity handling changes
  later.
- **The "~1080px minimum window width" concern is moot.** `gui.rs` already enforces
  `.with_min_inner_size([1200.0, 650.0])`.
- **The launch-band-nested-in-preview-column option was mis-costed as expensive; it is not.**
  It's the pattern the codebase already uses twice —
  `TopBottomPanel::bottom(…).show_inside(…)` nested in a side panel (`group_toggle`
  inside `ext_list`; `nav_settings` inside `nav`). Cost is **low**. Readability
  mitigation instead: the preview column is resizable up to 900px, and `command_job` +
  `ScrollArea` already handle wrapping; recommend a horizontal-scroll
  fallback below ~450px rather than imposing a width floor.

---

## Open items (ranked, unresolved — do not invent answers)

**STALE: pre-S1 snapshot.** Most of these were resolved by S1-S5 (see [the applied log](ide-mode-applied-log.md)); the
"IDE settings" band item stays open because S6 was not built.

- **MEDIUM** — `name_collides` needs a concrete cross-draft rule: the check must union on-disk
  identities (minus each draft's own manifest) with every *other* open draft's pending identity.
  Two drafts staging the same Author/Name is a real corruption path (both pass validation
  individually; the second Save clobbers the first).
- **MEDIUM** — with editor and preview both rendering fields in the same frame,
  `from_id_salt(&field.variable)` collides whenever the same variable name appears in both
  columns. Must salt with module id **and** column.
- **MEDIUM** — the scope *colours* on controls must be neutralised in preview, not just the
  legend dropped, or the user sees scope-coloured widgets with nothing left to explain them.
- **MEDIUM** — the reserved-but-empty "IDE settings" band under the editor will look broken in
  the first version; leave it unallocated until there's content, or fill it with the read-only
  notice / validation errors instead of shipping visible dead space.
- **MEDIUM** — four unit tests must be deleted or rewritten when
  `NavSel::ModuleEditor` goes.
- **LOW** — [settings-window.md](../features/settings-window.md) "Layout: four panels per frame" (~:43-64) and the
  preview footer note (~:397) go stale the moment IDE mode lands and must be updated in the same
  commit, per project doc discipline.
- **LOW** — the "Previewing against: `{game}`" string contradicts round-1 answer 4
  ("resolves against nothing by default") and must be removed.
- **RESOLVED (S1).** The interlock-deletion argument (removing `config_autosave_held` etc.)
  holds only if **no** path in IDE mode writes a real scope — and `poll_detect` used to. This was
  first marked resolved citing two things: `poll_detect` routed through `set_scoped` (commit
  `95104df`), and S1 closing the `NavSel::GeneralSettings` arm with a `debug_assert!`-guarded
  no-op. **The second half of that reasoning was wrong** — a QC review found the `debug_assert!`
  arm was in fact *reachable*: `poll_detect` runs unconditionally from `update()` every frame for
  every `NavSel`, using identity snapshotted when the user clicked Detect, and nothing cleared
  `self.detect` on navigation — so navigating to General Settings mid-detection panicked debug
  builds (and in release silently dropped the write while still populating `text_buffers`). Note
  for future agents: the render-path-only proof (assume the writer is only reachable while its
  triggering UI is on screen) doesn't hold once an async completion writer is in play — polling
  runs regardless of what's rendered.

  That failure mode has since been **fixed**, and the item is genuinely resolved, but on
  different, stronger reasoning:
  - `poll_detect` routes through `set_scoped` (commit `95104df`).
  - `Detect` now snapshots the `NavSel` it started under (the `nav: NavSel` field, gui.rs);
    `cancel_stale_detect` clears a pending detection whenever live `nav_sel` no
    longer matches that snapshot. It is called right after the nav panel renders
    and again at the top of `poll_detect`, before its `Waiting` early-return.
  - `d.nav` is snapshotted inside `start_detect`, whose only caller is
    `render_value_editor`, which is itself only called from `render_field`
    — and the module-editor rendering path that calls `render_field` is gated off
    under `NavSel::GeneralSettings`. So a surviving detection can never carry
    `nav == GeneralSettings`.
  - Therefore every module write in `gui.rs` provably goes through `set_scoped`/`unset_scoped`,
    and the `GeneralSettings` no-op arm is genuinely unreachable rather than aspirationally so.

---

## Staging (S1–S6)

- **S1 — Writer identity fix.** Remove the `cur_specs[self.selected_ext]` lookup from
  `set_current`/`unset_current`; take the identity as a parameter from the call site, which
  already has `spec` in scope. Two more copies of the same lookup, unmentioned above, turned up
  in the `multi_string` renderers — `render_multi_string_field` and
  `render_env_pair_field` — and were removed the same way. Five functions touched
  in total: two lookups deleted from the named writers, two more from these renderers, and a
  pass-through `spec` parameter added to `apply_tri`, the dispatcher both writers
  sit behind. Fix the `GeneralSettings`-writes-to-`game_config` arm. Route `poll_detect` through
  the same writer. Ships alone, zero behaviour change, unblocks everything interactive that
  follows.
- **S2 — Cosmetic.** "Global Settings" → "Global Profile" (`GuiApp::render_nav_panel`'s nav
  tree row, and the edit-context banner in `GuiApp::ui`). Extract a
  `body_max_width` helper replacing the three 743px literals.
- **S3 — IDE shell, read-only preview.** Add `Mode { Config, Ide }` and the boxed three-button
  nav category. In IDE mode: drop `ext_list`, tree into the `nav` column, editor in Central,
  preview as `SidePanel::right` (resizable), launch band as a nested
  `TopBottomPanel::bottom` inside the preview panel reusing the same pattern.
  Preview renders WYSIWYG but **non-interactive**; legend dropped. Single draft still (no
  multi-draft yet).
- **S4 — Multi-draft.** `drafts: IndexMap`, per-row dirty dots via a separate glyph column
  (never appended to the label string — see state-model note on `icon_cache` poisoning), tree
  never locks. Delete `NavSel::ModuleEditor`, `editor_return`, `editor_exit_target`, the
  nav-away guard, the Close button, `pending_config_write`, `config_autosave_held`,
  `flush_config_writes_if_clean`, and the four dead tests. Combined exit-confirm listing dirty
  module names. Fix `perform_fork` to source the draft snapshot. Fix `name_collides` for the
  cross-draft substitution rule. Salt combo/text ids with module id. **The button cleanup lives
  here and nowhere earlier.**
- **S5 — Interactive preview.** `preview_config: GameConfig` seeded empty, resolved via
  `resolve(specs, Some(&preview_config), None, None)`. `WriteTarget { Scope, Preview }`. Add an
  `"ide"` arm to **four** sites, not two: the two `scope_tag` matches
  AND `set_scoped` and `unset_scoped` — S1 split the old inline
  unset-path match into `unset_scoped` as a twin of `set_scoped`, so both now need the arm. Also
  scope-tag the `text_buffers` keys. Make `remap_one_scope` `pub` and call it in
  `perform_rename`. Remove the "Previewing against:" string. **Depends on S1 and S4.**
- **S6 — Polish.** Game dropdown with "None" default+topmost. IDE settings pane below the
  editor. Read-only banner refinements.

**Riskiest stage: S4.** It is simultaneously (a) a state-model rewrite — single
`Option<ModuleDraft>` to a keyed map, touching every `self.module_draft` site — (b) a large
deletion — six symbols, four tests, an enum variant appearing in five match arms — and (c) a
correctness-critical addition — re-keying drafts on rename/fork/delete, where a missed re-key
silently orphans a draft with no visible symptom until the user loses work. It cannot be
meaningfully split further: leaving `NavSel::ModuleEditor` alive alongside a draft map would
produce two competing sources of truth for "which module is open" — exactly the bug class the
stage exists to prevent.

### Dead end flagged and resolved

Round 1 flagged that if IDE Mode auto-opens a draft on click while the existing Config-mode rule
("lock the tree whenever ANY draft exists") stays in force, the tree locks forever and you can
never switch modules once one draft exists. Resolved in round 2: the tree **never locks** in IDE
mode; per-row dirty dots replace locking. Locking is a config-scope concern; in IDE mode the
tree is a file browser, and file browsers don't lock.

### Considered and not adopted

One agent proposed the preview show the five assembly blocks
(`ENV_VARS`/`WRAPPERS`/`GAME_ENV_VARS`/`%command%`/`GAME_LAUNCH_ARGS`) as stacked cards with the
current module's contributions highlighted. Not adopted — the user chose the WYSIWYG
form-plus-launch-string design instead (decision 1) — but recorded here as a considered
alternative in case the block-card view is useful later (e.g. as an S6+ toggle).
