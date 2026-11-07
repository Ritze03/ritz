# IDE Mode applied log — S4a, diagnostics band and S5

Applied-log entries for 2026-07-19 (S4a, the diagnostics band, S5), in log order. Index: [ide-mode-applied-log.md](ide-mode-applied-log.md).

## 2026-07-19 — S4a: multi-draft (`drafts: IndexMap<PathBuf, ModuleDraft>`)

Unsaved manifest edits now survive switching modules. Behaviour, symbols and full
rationale live in [module-drafts.md](../features/module-drafts.md); only what this changes about *the plan* is recorded here.

**Claims in the S4 entry (see [the staging](ide-mode-findings-and-staging.md)) that turned out to be wrong:**

- **"Re-keying drafts on rename/fork/delete … a missed re-key silently orphans a draft" —
  the correctness-critical risk that made S4 "the riskiest stage" — does not exist.** It was
  premised on keying the map by `Extension::id()`. Keying by **manifest `PathBuf`** removes
  it outright: `perform_rename` rewrites the manifest *in place* (the file is never renamed;
  `id()` comes from the JSON meta), so the key is stable across exactly the operation the
  risk was about. Re-keying is a non-event. What a rename *does* need is a **re-seed** from
  disk, because the entry's `id`/`baseline`/`baseline_vars`/`identity` go stale.
  > **Amended 2026-07-19 (later that day):** "re-seed from disk" held only while Rename
  > also wrote the body. Once Save and Rename were made independent, Rename writes the
  > on-disk body under the new identity and the draft's body edits stay pending — so a
  > re-seed would discard them. Those four fields are now updated **in place**. The
  > stale-field list above is still exactly right; only the mechanism changed. See
  > [module-editor-rename.md](../features/module-editor-rename.md), "Rename / identity migration", step (6).
- **The `icon_cache` label-poisoning trap does not exist.** The plan warns that a dirty
  glyph must never be appended to the label string because it would poison
  `IconCenterCache`. `IconCenterCache` keys on the *leading char of the icon string* plus
  font size and family — the label never reaches it. (Prepending into `icon_lists` is still
  the right call, for the unrelated reason that a baked-in glyph loses its independent
  colour and changes what the row's text *is*.)
- **The `ModuleEditor(_)` arm in `set_scoped`/`unset_scoped`/`persist` is inert**, so
  removing it is not part of the state-model work. In IDE mode the manifest editor mutates
  the draft directly via `render_editor_body` and never calls `set_scoped`; the only callers
  are `set_current`/`unset_current` (reached solely from `render_module_settings_body`, which
  in IDE mode runs exclusively inside `with_preview_writes` → `WriteTarget::Preview` and
  returns before the `nav_sel` match) and `poll_detect` (which restores `d.target`). Left in
  place.
- **The tree-lock interlock was already vacuous in IDE mode.** The plan's "dead end flagged
  and resolved" note treats "the tree never locks in IDE mode" as an S4 deliverable; the IDE
  tree never had an `add_enabled_ui` gate to begin with (see `render_ide_module_tree`'s doc
  comment). Only the *Config-mode* trees lock, and they are unreachable with a draft open.
- **The Config-mode editor path was already dead** before S4a started:
  `render_module_editor(.., header_inline = true)`, `editor_return` and `editor_exit_target`
  are unreachable because both Config-mode entry points (Ctrl+E and the detail-header Edit
  button) were removed earlier. `NavSel::ModuleEditor` is reachable **only** under
  `Mode::Ide`.

**Deliberately deferred to S4b (a separate, behaviour-free commit):**
`NavSel::ModuleEditor` itself, `editor_return` / `editor_exit_target` and the interlock
symbols stay — dead, but their removal is a mechanical deletion that should not share a
commit with a state-model rewrite. S4a added `GuiApp::focused_module()` as the single reader
of `nav_sel`'s editor variant, so S4b has one place to change rather than a dozen. The
header-button rearrangement is likewise still pending.

**Also landed here (pre-existing bugs, fixed in passing):** `perform_rename` was not gated
on `save_enabled()` despite writing `snapshot()` to disk, and never remapped
`preview_config`. `config::remap_one_scope` is now `pub` for the latter — note the plan
calls this symbol `remap_module_config` in one place, which is a *different* function.

> **Amended 2026-07-19 (later that day):** the first of those two fixes was superseded at
> the root. On the user's call — "rename should actually only do the renaming, and saving
> should actually only do the saving" — `perform_rename` stopped writing `snapshot()`
> altogether and now writes the *on-disk* body (`ModuleDraft::baseline`) under the new
> identity. With no body write there is nothing for a `save_enabled()` gate to protect, so
> the gate was removed again and renaming with a dirty or even invalid body now works by
> design. The `preview_config` remap fix is untouched and still correct.

## 2026-07-19 — diagnostics band opened (partial, ahead of the full panel)

`ide_editor_band` is no longer empty. The env-overwrite lint moved into it from
`ide_launch_band`, rendered by `render_ide_diagnostics_band` — a `DIAGNOSTICS` heading row
(title left, right-aligned tally opposite) over a framed scrolling list, with a quiet
`✔ No issues.` empty state. Behaviour and full rationale live in
[diagnostics-band.md](../features/diagnostics-band.md);
only what this changes about *the plan* is recorded here.

**Changes to the plan:**

- The plan's diagnostics panel (ok / warning / error counts plus a list) is **still the
  target** — this is a down payment on it, not a substitute. The shape was chosen so the
  panel grows into it: counts append to the existing heading row, additional lints append
  to the existing list, and neither moves anything else. Nothing here has to be torn out.
- **The band stays `exact_height(198.0)` permanently**, not just while it was empty. A
  variable-height band would reflow the editor column above it whenever the warning count
  changed — an editor that jumps while you type in it. Growth goes into the scroll area,
  never into the band's height.
- **Config mode does not get this.** `ide_editor_band` exists only under `Mode::Ide`, so
  Config mode keeps the lint in its own launch band. The detection fix applies to both;
  only the IDE surface relocated.
- The lint itself was **wrong, not just misplaced** — it counted every `Append` as a `Set`
  and warned on lossless module pairs (user-reported against `RADV_PERFTEST`), while
  missing real `Set`-then-`Unset` losses. `set_set_collisions` → `lossy_env_overwrites`,
  with an order-aware accumulator model and a loss table; see the feature doc. Worth
  noting for the eventual panel: **the assembled `LaunchCommand` cannot support most
  diagnostics.** `EnvAction` has only `Set`/`Unset`, so op kind, ordering and per-module
  attribution are all erased by the time the assembler returns. Any further lint of this
  family has to walk the specs itself, the way this one now does.

## 2026-07-19 — S5 shipped (interactive preview + preview game selector)

`WriteTarget { Scope, Preview }`, `preview_config` / `preview_preset` / `preview_game`,
`resolve_specs_for_preview`, `with_preview_writes`, `buffer_scope_tag`,
`set_preview_game`, the nav-footer "Preview against" `ComboBox`, and the IDE-mode
Close → **Discard** relabel. Behaviour and rationale live in
[ide-mode.md](../features/ide-mode.md) ("IDE-mode preview column") and [ide-module-header.md](../features/ide-module-header.md) ("IDE-mode header band"); only the corrections to *this* plan are recorded here.

**Corrections to the plan (see [ide-mode.md](ide-mode.md)):**

- **Seed-from-game, not overlay-on-game.** The "Scratch layer" section ([ide-mode.md](ide-mode.md#scratch-layer--how-the-preview-resolves)) describes
  `preview_config` as starting empty and only ever holding values the user sets *inside*
  the preview. With the S5b selector, picking a game makes `preview_config` a **clone of
  that game's stored config** — the preview opens showing the game's real settings, and
  edits mutate the clone. *Why:* the worked example ([ide-mode.md](ide-mode.md#the-radv_perftest-worked-example)) needs the *other* modules'
  existing values present to interact with; an overlay over an empty base would show the
  new module appending to nothing. `None` still gives the empty scratch layer the plan
  describes, and that is still the default.

- **S5 does NOT depend on S4.** The staging table says "**Depends on S1 and S4**". It
  does not. Nothing in the interactive preview or the selector touches the draft model:
  `write_target` is orthogonal to `nav_sel`, and the single `Option<ModuleDraft>` is
  spliced into `ide_specs` exactly as before. The only consequence of shipping S5 first
  is the pre-existing S4 limitation — unsaved *manifest* edits do not survive navigating
  to another module. Preview *values* are unaffected: they live in `preview_config` and
  persist across module navigation already, which is what the worked example needs.

- **The plan's `"ide"` match arm would have been wrong.** The staging entry says to add
  an `"ide"` arm to four `nav_sel` matches. `nav_sel` is `NavSel::ModuleEditor(_)` for
  **both** IDE columns, so such an arm cannot distinguish "editor writing config" from
  "preview writing scratch" — it would have routed them identically. The orthogonal
  `write_target` flag, checked *before* each `nav_sel` match, is what actually separates
  them.

- **The same-frame widget-id collision the plan warns about does not exist.** In IDE mode
  the editor column renders `render_module_editor` (the manifest editor), so
  `render_module_settings_body` runs **once per frame**, not twice. `push_id("ide_preview")`
  is still kept — it guards against Config-mode id reuse and future S4 layouts — but the
  collision it was introduced for was never live. The id that genuinely *did* need fixing
  is the absolute `egui::Id::new(("text_edit", key))`, which `push_id` cannot namespace at
  all; folding the scope tag into `key` handles it.

- **A leak path the plan does not mention:** making the preview editable also makes the
  `window_class` **Detect** button live, and `poll_detect` writes at the frame tail —
  after `with_preview_writes` has restored `WriteTarget::Scope`. `Detect` now captures the
  write target at start and `poll_detect` re-establishes it, and returns `changed` only
  for a real scope.

- **`show_legend` had to be split off `read_only`.** The legend and colour-hint footer
  were suppressed by `!read_only`, so flipping that flag would have resurrected them
  silently. They now ride a separate parameter, and the preview shows them only when a
  preview game is selected — with `None` the scope palette would be decorative.

- **Selector placement:** the IDE **nav footer**, above Open Folder / New Module — not
  below the tab bar. User-specified. Also never persisted, by explicit request.
