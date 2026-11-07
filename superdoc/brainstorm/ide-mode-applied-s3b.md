# IDE Mode applied log — S3b

Applied-log entry for 2026-07-19 (S3b, the IDE shell). Index: [ide-mode-applied-log.md](ide-mode-applied-log.md).

## 2026-07-19 — S3b shipped (the IDE shell)

`Mode { Config, Ide }`, the GENERAL category box, the mode-swapped nav body/footer, the
`ide_preview` right panel with its nested launch band, and the reserved
`ide_editor_band`. Behaviour and rationale are documented in
[settings-window.md](../features/settings-window.md) ("Two modes"), [ide-layout.md](../features/ide-layout.md) ("Layout: `Mode::Ide`"), [settings-navigation.md](../features/settings-navigation.md) ("Navigation panel") and [ide-mode.md](../features/ide-mode.md) ("IDE-mode preview column"); only the
corrections to *this* plan are recorded here.

**Corrections to the plan, found against the code:**

- **`resolve_for_editing` was hardwired to `cur_specs` in every arm** — the plan didn't
  list this among the confirmed findings, but it is a real defect the moment the tree
  renders `all_specs`: a spec outside `cur_specs` gets no `ExtResolution`, so its badges
  and its entire preview body silently come up empty. Fixed by adding
  `resolve_specs_for_editing(&self, specs)` and delegating; `render_ext_tree` now
  resolves against its own `specs` parameter.
- **`NavSel::ModuleEditor` is not merely tolerated in S3b, it is load-bearing.** The plan
  frames it as a lie to be deleted in S4. It is — but until then it is also the only
  carrier for "which module is open", and IDE mode leans on it deliberately: the invariant
  `mode == Ide ⟹ nav_sel == ModuleEditor(_)` is re-established at the top of `GuiApp::ui`
  every frame. That single line is what lets the whole existing draft lifecycle
  (`ensure_draft`, the nav-away guard, Ctrl+S, the autosave interlock) work in IDE mode
  with **zero** changes. S4 must replace the invariant, not just delete the variant.
- **The reserved band under the editor was an open item ("will look broken; leave it
  unallocated").** The user overrode this: it is declared, empty, at `exact_height(198.0)`
  so its bottom edge aligns with the nav footer band.
- **The `ext_list` header's `+` glyph button is the only create-module entry point**, so
  IDE mode's `+ New Module` had to re-raise `open_create_dialog` itself — there was no
  shared handler to call.
- **The launch band needs `cur_specs` + *append*, not just splice.** The plan's splice
  (`position(|s| s.id() == draft.id)`) no-ops when the edited module doesn't apply to the
  ambient game — which is routine once the tree browses `all_specs`. S3b appends in that
  case so the band always reflects what you're typing.
- **The module header had to leave the editor column (2026-07-19).** Not in the plan: with
  the header inside the editor's half, the `[Fork] [Delete] [✕] [Save]` cluster plus the
  name/version/author heading (~500pt of row) was what set the editor column's minimum
  usable width — under roughly a 1300pt window the cluster overflowed and drew over the
  module name. It is now a `TopBottomPanel::top("ide_module_header")` spanning everything
  right of the nav, declared between the nav and the preview panel. This forced the
  header/body split described in [module-editor-structure.md](../features/module-editor-structure.md) ("Header / status / body split"), because the header and body now render in different panel closures while the
  body still holds `&mut module_draft`. The status lines deliberately stayed with the
  body — they are conditional and would have resized a full-width band mid-keystroke.
  > **Amended 2026-07-19 (later that day):** the status lines no longer stay with the
  > body in IDE mode. 62eb53d (issue #26) moved them into the **diagnostics band** under
  > the editor column, alongside the launch preview's env-overwrite warnings, under a
  > shared `DiagSeverity` info/warning/error vocabulary. *Why that does not contradict
  > the reasoning above:* the objection was never "these messages belong to the body", it
  > was that a **conditional** message list cannot live in a full-width band that resizes
  > mid-keystroke. The diagnostics band is `exact_height` with a scroll area inside it,
  > so it absorbs any number of messages at zero height cost — which removes the
  > objection rather than overriding it. Config mode is unchanged and still renders them
  > inline under its header (`render_editor_status_lines`), which is why
  > `StatusLine` carries both a `config_color` and a `severity`. See
  > [diagnostics-band.md](../features/diagnostics-band.md), "IDE-mode diagnostics band".
  *Follow-ups from the click-through, same day:* the band took the columns' own
  `theme::PANEL` fill (the `PANEL2` toolbar look was tried and rejected — it read as
  bolted on), grew to two rows / 60pt to stop reading as a cramped strip next to Config
  mode's natural-sized module header, and picked up the module description as a
  fixed-height, elided second row. Full reasoning in [ide-module-header.md](../features/ide-module-header.md) ("IDE-mode header band").
  *Still open:* the S4 button cleanup (`[Fork] [Delete] [Discard] [Save]`, Rename moved
  inline beside the identity fields) was explicitly **not** bundled in; it is a separate
  design change, and it is now easier to do because the cluster lives in one small free
  function (`render_editor_header_row`).
- **Ctrl+E is gone (2026-07-19).** Staged in the [decisions table](ide-mode.md#decisions-and-rationale-condensed) as "removed for now, not
  ported" but missed at the time; removed along with `enter_editor_for_selection`, its
  only caller. It was keyed off `selected_ext`, an index that only exists because the
  Config-mode `ext_list` column exists — so it was never portable to IDE mode as written.

**Deliberately left for S4/S5 (not defects):**

- Single `Option<ModuleDraft>` — no multi-draft, no per-row dirty dots. Switching modules
  in the IDE tree discards the open draft (via the existing nav-away guard).
- Scope *colours* are still painted on the preview's controls even though the legend is
  suppressed — the plan's MEDIUM open item on neutralising them is untouched.
- The preview still resolves against the ambient game underneath; the empty scratch
  `preview_config` that makes "resolves against nothing" literally true is S5. Only the
  user-visible "Previewing against: {game}" line was dropped.
- `Mode::Config`'s nav tree still carries its own **General Settings** row, now duplicated
  by the GENERAL box above it. Left in place because removing it would change Config-mode
  rendering, which S3b was required not to do; it is a one-line cleanup for a later stage.
- Pre-existing and out of scope: the Config-mode module footer's **Open Folder** opens
  `paths.games_dir()`, not the extensions dir, despite sitting under the *module* tree.
  IDE mode mirrors it rather than silently diverging.
