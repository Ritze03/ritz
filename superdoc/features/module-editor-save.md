# Manifest editor — Save, Rename independence and save gating

The independence of Save and Rename, how explicit Save is gated, and the status-line wording around unsaved state. Part of [module-editor.md](module-editor.md) and the [settings GUI](settings-gui.md).

- **Save and Rename are independent operations** (2026-07-19) — **Save writes the body
  and only the body; Rename writes the identity and only the identity.** Either can be
  pressed with the other's work still pending, in either order, with no coupling gate
  and nothing discarded. Save additionally *notifies* about a staged rename before
  writing — an advisory prompt, not a coupling; see "the advisory rename notice" below.

  *Why (the user's reasoning, verbatim):* "Pressing the Rename button currently also
  saves the whole config, which is wrong. Those two should be independent, like rename
  should actually only do the renaming, and saving should actually only do the saving."
  Offered "fully separate" against two merging alternatives, the user chose fully
  separate.

  What each half does with the other's pending work:
  - **Save** (`GuiApp::save_module`) writes `snapshot()` and leaves `identity`
    untouched — not committed, not cleared, not discarded. With an identity staged it
    also **does not drop the draft and does not close the editor**: the draft *is*
    where the staged rename lives, so closing would destroy it. Instead the draft is
    re-based in place (`baseline` / `baseline_vars` ← what was just written), leaving
    `dirty() == false`, `has_pending_identity() == true`, `has_unsaved_work() == true`.
    With nothing staged, Save keeps its historical outcome (drop draft, reload, close).
  - **Rename** (`GuiApp::perform_rename`) — see the next bullet.
  - The Save button and Ctrl+S share one entry point,
    **`GuiApp::request_save_module`**, which carries both the "not while a modal is up"
    guard (the dialog backdrop eats pointer input but not key presses, so a held Ctrl+S
    would otherwise write under an open confirmation) and the rename notice below. *Why
    one funnel:* the button and the shortcut diverging was a real bug once — whatever
    Save has to say, it must say from both.
  - Config mode is unaffected: `focused_module` is only ever set under `Mode::Ide`, so
    `draft()` is `None` and `save_module` returns immediately.
  - Regressions: `save_with_a_staged_rename_writes_the_body_and_leaves_the_identity_staged`,
    `save_with_a_valid_staged_rename_prompts_instead_of_writing`,
    `confirming_the_rename_prompt_applies_the_rename_and_not_the_body`,
    `cancelling_the_rename_prompt_leaves_both_edits_pending`,
    `save_with_an_invalid_staged_rename_still_writes_only_the_body`,
    `save_without_a_staged_rename_does_not_prompt`,
    `rename_writes_the_new_identity_and_leaves_the_body_edit_pending`,
    `rename_succeeds_with_an_invalid_body_in_progress`,
    `rename_with_an_invalid_identity_does_nothing_and_keeps_the_editor_open` (all but
    the last two use real files in a scratch base dir — the point of the split is what
    lands on disk, so a mocked writer would only re-assert the mock).

  **The advisory rename notice** (`ConfirmAction::SaveWithPendingRename`, 2026-07-19) —
  pressing Save while `ModuleDraft::identity` holds a staged Author/Name/`Variable` edit
  raises a modal instead of writing:

  - **Committable staged rename** → non-destructive **"Apply Rename"**, which runs
    `GuiApp::perform_rename` and **stops there**. The body edits stay pending and the
    user presses Save themselves. *Why not a rename-then-save combo:* that combo
    (`GuiApp::rename_and_save`, deleted) is exactly the coupling the user rejected. The
    user's acceptance criterion, verbatim: "you got to first save your rename and then
    you can save your changes".
  - **Uncommittable staged rename** (`identity_error.is_some()` — empty Author/Name, an
    Author+Name collision, a bad var rename) → the affirmative becomes **"Save
    Changes"**, a body-only `save_module`, and the dialog names the blocking reason.
    *Why the affirmative flips rather than being disabled:* `perform_rename` filters on
    `identity_error.is_none()`, so an "Apply Rename" button here would appear to work
    and silently do nothing — worse than no button. Flipping it also keeps the
    **body-only escape reachable**: a user with an unresolved name collision staged must
    never be locked out of saving legitimate body work. It is not destructive — the
    staged rename survives the save, ready to fix.
  - **Cancel** → nothing happens; the staged rename and the body edits both stay exactly
    as they were.
  - **No staged identity** → no dialog at all; Save writes immediately. The notice is
    about one specific situation, not a new confirmation on the editor's commonest
    gesture.
  - **No `blocked` payload.** The variant is a unit variant; `identity_error` is read
    **live** off the draft at render *and* at confirm time (`GuiApp::apply_save_with_pending_rename`,
    shared by the renderer and the tests so the two cannot drift). *Why:* the ancestor
    variant captured it as `SaveWithPendingRename { blocked }`, and captured values going
    stale is a known hazard here — `DiscardEdits` reads its module names live for the same
    reason. The modal backdrop means nothing can move between render and confirm anyway,
    so a copy buys nothing and can only be wrong.

  *Why the prompt exists at all now that it guards nothing (2026-07-19):* it is
  **advisory, not protective**. Its ancestor prevented real data loss — Save wrote the
  body under the **old** identity and then `drafts.shift_remove(&manifest)` deleted the
  draft, taking the staged rename with it, *silently* (`PendingIdentity` sits outside
  `snapshot()`, so the Save gate is opened purely by *body* edits and never sees it).
  That hazard is gone: `save_module` now keeps the draft. The prompt was briefly deleted
  along with it, and the user asked for it back — verbatim: "It should still behave the
  same way when I press save and there is a rename open, it should notify me, you got to
  first save your rename and then you can save your changes, just like before. The only
  part that I didn't like was when I press rename it also automatically saved, and
  that's gone now." So only the *auto-save coupling* was unwanted; the *notification*
  was wanted. The reason it still earns its place: because the identity edit lives
  outside `snapshot()`, a Save that silently ignores it looks — to someone who just
  typed a new name — like the rename went out with it. The modal keeps the user oriented
  about which of their two pending edits this button commits.

  The `confirm_label` / `destructive` overrides in `render_confirm_dialog` exist for this
  arm and for the migrate offer ([module-editor-rename.md](module-editor-rename.md)): they are the variants whose button is neither
  "Confirm" nor red.

  **Its affirmative hands off, it does not rename** (2026-07-19, issue #19) — the
  committable arm calls `GuiApp::request_rename`, which raises
  `ConfirmAction::RenameMigrate` ([module-editor-rename.md](module-editor-rename.md)). *Why:* the migrate decision is one-shot, so a
  path that reached `perform_rename` directly would spend the user's only chance to answer
  it without asking. The full sequence is **Save → "Rename Pending" → Apply Rename →
  "Migrate Stored Settings?" → Migrate / Rename Only / Cancel**, and the two modals
  **replace** each other rather than stacking: `render_confirm_dialog` clears
  `self.confirm` *before* dispatching the confirmed arm, precisely so an arm may raise a
  successor (clearing afterwards would wipe it the instant it was set). At most one modal
  is ever live. Regression: `confirming_the_rename_prompt_applies_the_rename_and_not_the_body`.

- **Invalid-save reason** — when Save is greyed for a schema problem the editor shows the
  reason: duplicate section names (checked via `ModuleDraft::sections_unique`, since they
  collapse in the `IndexMap` before `validate` runs) or the `extension::validate` error
  text (duplicate `Variable`, empty variable, …).

- **Explicit Save** (`GuiApp::save_module`) is gated by `ModuleDraft::save_enabled`
  (`save_gate`: `dirty && valid && all Requires parse && !name_error`, and `editable`).
  It serializes `snapshot()` and writes via `config::write_atomic`, then reloads
  extensions so the draft resets clean **and calls `GuiApp::close_focused_draft`** so the
  reopen invariant puts the user back in the normal view showing the saved module. **No
  manifest autosave.** Saving one module removes only its own draft entry; every other open
  draft survives.
- **No config-autosave interlock (S4b, 2026-07-19).** Earlier revisions of this doc
  described a "config-autosave interlock" (`config_autosave_held` / `pending_config_write` /
  `flush_config_writes_if_clean`) that withheld the normal end-of-frame config write to disk
  while any module draft was dirty. That machinery was deleted — it only ever guarded
  against IDE mode's field writes reaching a real config scope, and they never do: the
  manifest editor mutates the open `ModuleDraft` directly, and the interactive preview column
  runs exclusively inside `with_preview_writes` (`WriteTarget::Preview`, see [ide-preview-scratch-layer.md](ide-preview-scratch-layer.md)). In its
  place, `GuiApp::persist` is now a **no-op under `Mode::Ide`** outright — strictly stronger
  than holding-and-flushing, and it also closes a path the interlock never covered: confirming
  a destructive dialog (`DeleteModule`/`DiscardEdits`) makes `render_confirm_dialog` return
  `true` unconditionally, which used to fall through to a harmless re-save of an unmodified
  `game_config` — now it's a genuine no-op.
- **Status-line wording caught up (2026-07-19).** Both unsaved arms of `editor_status_lines`
  used to read "…config autosave paused until you Save/Rename or Discard.", describing the
  interlock removed above. They now read "Unsaved changes — Save or Discard to apply." and
  "Unsaved rename — Rename or Discard to apply." — the mechanism is gone and autosave is not
  planned to come back, so the clause was deleted rather than the interlock restored.
