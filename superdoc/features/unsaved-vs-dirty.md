# Unsaved work vs. dirty — what counts as unsaved

The distinction between a draft being dirty and the user having unsaved work, which the editor guards and the lock rules key on. Part of the [settings GUI](settings-gui.md); the draft model is [module-drafts.md](module-drafts.md).

## Unsaved work vs. dirty (2026-07-19, issue #34)

Two predicates on `ModuleDraft`, deliberately not the same thing:

| predicate | means | asked by |
| --- | --- | --- |
| `dirty()` | the **body** (`snapshot()`) differs from the on-disk manifest | `save_enabled()`, and only it |
| `has_unsaved_work()` | `dirty() \|\| has_pending_identity()` — anything at all would be lost by dropping the draft | every "will the user lose something?" gate |

*Why `PendingIdentity` stays outside `snapshot()`.* Staged Author/Name/`Variable` edits are
held on the draft but **not** folded into `snapshot()`, so `dirty()` cannot see them. That
asymmetry is load-bearing: it is what lets the editor tell "the body changed" (→ Save
writes it) apart from "a rename is staged" (→ only `perform_rename` may commit it, after
migrating stored config across every scope). Folding identity into the snapshot would
collapse the distinction and let a plain Save write a half-typed identity with no scope
migration. **So the fix for issue #34 is at the predicate layer, not the snapshot.**

*Why one predicate and not four patches.* An audit found four gates asking bare `dirty()`,
and with a clean body plus a staged rename **all four** failed at once, each in a way that
looked like a separate bug:

1. `dispatch_top_action`'s `TopAction::Close` — discarded with no prompt, and since Save is
   also `dirty()`-gated, Close was the only lit button in that state.
2. `nav_category_drops_draft`'s `any_unsaved` argument — clicking the Profiles tab
   `shift_remove`d the draft silently.
3. `unsaved_module_names` — the confirm dialog could never name a rename-only draft, in a
   prompt that then `clear()`s the whole map.
4. `editor_status_lines` — the state line, which read "All changes saved."

They are one question with one answer, so they route through one predicate.
`a_rename_only_draft_reports_unsaved_work_at_every_gate` asserts all four together, for
that reason.

*Why `GuiApp::unsaved_drafts` (the per-frame set) became unsaved-work-based rather than
leaving it `dirty()`-based with callers switching:* `apply_discard_edits` destroys **whole
drafts** (`shift_remove`, or `drafts.clear()` on the exit path), staged identity included.
Which drafts, per destination, is `GuiApp::discard_names`' job (issue #35). A dirty-based set
would let the confirm dialog name strictly fewer modules than confirming it destroys —
exactly the silent-loss shape the prompt exists to prevent. The set and the destruction now
describe the same thing. Everything else reading that set (nav lock, tree markers, preview
splice) wants the same answer anyway; the preview splice is unaffected either way, since a
rename-only draft's `snapshot()` is byte-identical to the spec it would replace.

*Why `save_enabled()` did **not** change.* Save writes `snapshot()`, and a rename-only
draft's snapshot equals disk — Save would rewrite the file with identical bytes under the
**old** identity, applying nothing. The rename's affordance is the **Rename** button,
which is gated on the identity being valid and does not look at the body at all (see "Save and Rename are independent operations" in [module-editor-save.md](module-editor-save.md)). Net effect: a rename-only draft reports
unsaved work everywhere the user is *asked about losing it*, while Save stays greyed and
Rename is the lit control.
