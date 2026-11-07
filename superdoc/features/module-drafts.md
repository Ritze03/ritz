# Multi-draft — `GuiApp::drafts` (S4a)

How the IDE keeps several module manifests open as drafts at once, and how they splice into the live preview. Part of the [settings GUI](settings-gui.md); see also [unsaved-vs-dirty.md](unsaved-vs-dirty.md).

## Multi-draft — `GuiApp::drafts` (S4a, 2026-07-19)

Unsaved manifest edits survive switching modules. `GuiApp::drafts` is an
`IndexMap<PathBuf, ModuleDraft>` — one entry per module the user has opened — replacing
the single `Option<ModuleDraft>` slot that every module switch used to overwrite.

- **Keyed by manifest path, not `Extension::id()`.** *Why:* `GuiApp::perform_rename`
  rewrites the manifest **in place** (the file is never renamed; `id()` is derived from the
  JSON meta), so the path is stable across a rename while the id is not. Keying on the path
  makes re-keying a non-event and removes the whole class of "a missed re-key silently
  orphans a draft" bugs the plan flagged as this stage's main risk. The id rides along as a
  plain `ModuleDraft::id` field.
- **Accessors.** `focused_module()` reads `GuiApp::focused_module: Option<String>`, a plain
  field independent of `nav_sel` (S4b, 2026-07-19 — pre-S4b this read `nav_sel`'s
  `NavSel::ModuleEditor(id)` variant); `draft_key(id)` maps an id to its
  manifest path (via `module_editability`, falling back to a scan of `drafts` so orphans
  stay reachable); `draft()` / `draft_mut()` resolve the focused entry.
- **`ensure_draft` is insert-if-absent and never clears another entry.** It also no longer
  drops a draft whose spec has left `all_specs` — with a map that would be a *silent* loss
  of unsaved work.
- **Orphaned drafts are retained and surfaced.** A draft whose module was deleted outside
  the app, or whose manifest stopped validating across a Ctrl+R, is kept (losing unsaved
  work is the worse failure) and listed by `GuiApp::orphan_draft_names` in a warning banner
  above the IDE module tree (`render_orphan_draft_banner`). *Why a banner:* the tree renders
  `all_specs`, which by definition can no longer give the orphan a row. Saving it recreates
  the manifest at its remembered path.

  This is also the answer to **issue #6** ("a Ctrl+R hot reload removes the open module")
  — which the multi-draft rework closed before the issue was reached (2026-07-19). Under
  the pre-S4a single `module_draft` slot, `ensure_draft` dropped the draft the moment its
  spec left `all_specs`, and both columns fell to "module not found" with nothing to click.
  With `drafts` keyed by manifest path, `draft_key`'s scan-by-id fallback keeps the entry
  reachable, so the editor goes on rendering the module, the banner names it, and **Save is
  the recovery path** (it writes the manifest back). No reopen-on-reload logic is wanted
  here: reopening would mean choosing some *other* module while the user's unsaved work sat
  invisible.
- **Per-frame unsaved set.** `ModuleDraft::dirty()` clones the draft, rebuilds an `IndexMap`
  and serializes it, so it is far too expensive to ask per query — it already ran ~4–6× per
  frame with one draft, and per-row dirty markers would make that N× per frame.
  `GuiApp::refresh_unsaved_drafts` computes `GuiApp::unsaved_drafts: HashSet<PathBuf>`
  **once** at the top of `ui()` (and again at the frame tail, so the tree's per-row markers
  and the exit-confirmation gate see edits the frame just made, not stale state from the top
  of the frame); the tree, the exit gate, the preview splice and `unsaved_module_names` all
  read the cached set.
- **Dirty markers in the tree.** `theme::ICON_DIRTY` (a filled dot, `theme::ACCENT`) is
  prepended into the existing `icon_lists` glyph column in `render_ext_tree`, which already
  lays coloured glyphs into the row's `LayoutJob` with correct gaps. *Never appended to the
  label string* — the label is the module's name, and a baked-in glyph would flow as
  ordinary text with no independent colour. `render_ext_tree` takes a `dirty_flags: &[bool]`
  index-aligned with `specs`; Config mode passes `&[]` (its tree renders `cur_specs`, which
  has no manifest alignment, and locks while any draft exists).
- **Cross-draft identity collisions.** `name_collides` compares against **disk** only, so
  two dirty drafts could both stage `(Author, Name)` and neither would see the other — the
  second Save would silently clobber the first module's config namespace.
  `GuiApp::draft_identity_collides(author, name, exclude)` scans the other drafts' *pending*
  identities (excluded by manifest path) and is OR-ed into all three gates:
  `refresh_draft_name_error`, `refresh_identity_state`, and the Fork/Create dialog (which
  passes no exclusion, since a new module excludes nothing).
- **`identity_error` is meaningful on the FOCUSED draft only** (2026-07-19, issue #32).
  `refresh_identity_state` writes through `draft_mut()`, so a background draft's marker is
  whatever it held when it last lost focus and can be arbitrarily stale — while
  `draft_identity_collides` *reads* every draft's staged identity. That asymmetry is real
  but **not** reachable: every read of `identity_error` goes through `draft()` (the
  confirm-dialog label and its blocked-reason branch, the `perform_rename` gate,
  `editor_header_info`), `ui()` refreshes it at the top of every frame against all drafts'
  current staged identities, and an unfocused draft's identity cannot change while unfocused
  because only the focused draft has an open editor. So a stale marker never reaches the
  screen and **cannot let `perform_rename` commit a colliding rename** — no on-disk
  consequence. Left as-is rather than refreshing every draft per frame (`dirty()`-adjacent
  work, N× per frame, for a value nothing reads).

  > The invariant is "**never read `identity_error` off a draft that is not focused**". A
  > future per-row error marker in the module tree would break it — such a caller must
  > refresh every draft or call `draft_identity_collides` live at the read. Pinned by
  > `identity_error_is_refreshed_on_refocus`.
- **`identity.var_edits` is seeded in UI declaration order** (2026-07-19, issue #31). Both
  seeding sites — `ensure_draft` and the in-place re-base at the tail of `perform_rename` —
  used to build this `IndexMap` by iterating the `HashSet<String>` of baseline vars, making
  the order of an *order-preserving* map nondeterministic across runs. Nothing read it in
  order yet (`changed_var_renames` walks `sections` and looks each key up), so the only
  symptom would have been a future UI list or diff report silently reordering itself between
  launches — close to unreproducible once shipped. Both sites now seed from an ordered walk
  of `spec.ui`; `baseline_vars` stays a `HashSet` because every consumer only asks
  `contains`. Regression: `ensure_draft_seeds_var_edits_in_declaration_order`.
- **Lifecycle.** `perform_fork` sources the **focused draft's** `snapshot()` when one is
  open, falling back to disk — pre-S4a it always read disk, so forking a module you had just
  edited silently produced a fork of the *saved* version. The original draft keeps its edits
  (multi-draft makes carrying them into the fork *and* keeping them free).
  `perform_create` no longer clears drafts. `delete_module` removes only that manifest's
  entry. `perform_rename` **re-bases its entry in place** after `reload_extensions` —
  the draft's `id`, `baseline`, `baseline_vars` and staged `identity` all describe the
  pre-rename manifest and are updated field by field. (It used to drop and re-seed from
  disk; once Rename stopped writing the body, re-seeding would have discarded the
  still-pending body edits — see "Rename / identity migration", step (6), in [module-editor-rename.md](module-editor-rename.md).)
- **Exit confirmation.** `nav_category_drops_draft` returns `false` for
  the **IDE** tab unconditionally (switching modules inside IDE mode costs nothing, so a
  prompt on the mode's primary gesture would be pure noise). At the time it returned
  `any_dirty` for the two config destinations, which cleared the whole map on confirm;
  **issue #35 later narrowed both** — General Settings to `false` and Profiles to the
  focused draft — see "The prompt names exactly what it destroys" in [module-editor-unsaved-guards.md](module-editor-unsaved-guards.md). The dialog
  wording, already plural, is unchanged throughout.

**Two pre-existing bugs fixed alongside** (2026-07-19):

- `perform_rename` was gated on `editable && has_pending_identity && identity_error.is_none()`
  but **not** on `save_enabled()`, while writing `snapshot()` — the whole in-memory body — to
  disk. Rename therefore committed unsaved body edits behind the user's back, including ones
  that fail `extension::validate` and so could never have gone out via Save. It was then
  also gated on `!dirty() || save_enabled()` (renaming a clean draft stays allowed).
  **Superseded later the same day:** Rename stopped writing the body at all, which
  removed the reason for the gate along with the bug — the gate is gone again. See "Save and Rename are independent operations" in [module-editor-save.md](module-editor-save.md).
- `perform_rename` never remapped `GuiApp::preview_config`, the IDE preview's in-memory
  scratch layer. `config::remap_all_scopes` walks *files*, so it could not reach it, and the
  scratch values silently orphaned under the old identity. `config::remap_one_scope` is now
  `pub` and is called on `preview_config` immediately after the disk sweep, so the in-memory
  and on-disk layers can never describe different identities.

The **live preview** ([ide-mode.md](ide-mode.md)) splices every *dirty* draft over its on-disk entry in
`ide_specs` before resolving, so the launch command reflects unsaved edits to any open
module. Only the **focused** draft may be *appended* when it is absent from that list
entirely: appending a non-focused draft would inject a module that could never run for the
game, and `push` puts it at the **end** of the fold order, silently changing
`lossy_env_overwrites` attribution and wrapper `Priority` ordering.
