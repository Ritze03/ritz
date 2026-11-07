# Manifest editor — Rename and identity migration (`perform_rename`)

How renaming a module (identity change) works, including the one-shot offer to migrate stored config. The config-migration mechanics are on [module-config-migration.md](module-config-migration.md). Part of [module-editor.md](module-editor.md) and the [settings GUI](settings-gui.md).

- **The one-shot migrate offer** (`ConfirmAction::RenameMigrate`, 2026-07-19, issue #19) —
  pressing **Rename** with a committable identity change staged no longer renames on the
  spot. It raises a three-way modal: **Migrate Settings** (the affirmative, and the
  historical behaviour), **Rename Only**, **Cancel**. `GuiApp::request_rename` is the only
  entry point, and it is gated on `GuiApp::rename_applicable` so a press that
  `perform_rename` would refuse raises no dialog at all rather than one whose every answer
  does nothing.

  The user's acceptance criterion, verbatim: *"As soon as i rename something, you can offer
  to migrate my configs now and tell me, that this cant be done later (dialog box, like we
  have for discard)"*.

  ***Why the decision genuinely cannot be deferred* — the load-bearing rationale.** Stored
  config keys on **Author + Name + variable** and on nothing else (`name_collides`:
  "compares Author+Name only, since config keys on those two"; `migrate_renamed_module`
  takes the identity pair *and* the var map). The moment the manifest is rewritten, the old
  Author / Name / variable strings exist **nowhere** — not in the manifest, not in a lineage
  field, not in a sidecar. The `old → new` mapping lives only in the staged
  `PendingIdentity`, which the rename consumes. So there is no later point at which a
  "migrate now?" command could even be *expressed*, let alone executed. That is why the
  dialog states it, and why the offer is attached to the rename rather than being a menu
  item somewhere.

  **It fires for either kind of change, and says which.** The issue was filed about
  variable renames, but an Author/Name edit relocates stored settings just as completely.
  `GuiApp::rename_migrate_prompt` builds the lead sentence live off the draft in three
  shapes — identity pair only (`You are renaming "Ritze::Old" to "Ritze::New".`), variables
  only (`You are renaming these variables: enabled → on.`), or both — rather than one vague
  sentence that fits all three and describes none. The body then states that the values are
  filed under the old names across the global config, every profile and every game, that
  this is the only moment they can be moved, and that the choice **cannot be revisited**.

  **What "Rename Only" leaves behind, stated honestly.** The stored values stay exactly
  where they are, under the old keys, unreachable from the renamed module. They are
  **inert — nothing on the rename path deletes them** — and renaming back exactly reaches
  them again, because the keys are plain strings and `remap_all_scopes` is symmetric.
  **But `GuiApp::config_cleanup` (the Config Cleanup button) does reap them:** it removes
  every stored `(author, name, variable)` no loaded module declares, and after the rename
  no module declares those. The dialog text says both halves, deliberately — promising
  recoverability without the caveat would be a promise the code cannot keep. Both claims
  are asserted end-to-end in
  `renaming_without_migrating_leaves_the_values_under_the_old_keys`.

  **No payload on the variant.** The on-disk identity, the staged one and
  `changed_var_renames()` are read **live** at render *and* confirm time — same reasoning as
  `SaveWithPendingRename`, and the backdrop makes a change in between impossible.

  **Three buttons, not a checkbox.** *Why not the shape `DeleteModule`'s purge option uses:*
  a checkbox defaults silently, and the whole point is that the default cannot be corrected
  afterwards. Two labelled verbs force the reading. `render_confirm_dialog` grew an optional
  `alt_label` third button between the affirmative and Cancel; `confirmed` *is* the migrate
  boolean handed to `perform_rename`.

  Regressions: `renaming_the_author_name_pair_asks_before_migrating`,
  `renaming_only_a_variable_asks_before_migrating`,
  `migrating_moves_stored_values_across_global_profile_and_game` (global + profile + game),
  `renaming_without_migrating_leaves_the_values_under_the_old_keys`,
  `cancelling_the_migrate_offer_leaves_the_rename_staged`.
- **Rename / identity migration** (Phase 3 stage 2b, `GuiApp::perform_rename`) — a **Rename**
  header button, enabled only when `has_pending_identity() && identity_error.is_none()`.
  `identity_error` rejects an empty/colliding (Author, Name) (`name_collides`, Version-blind,
  self excluded by path) and any bad var rename via the pure `validate_var_renames`: an
  empty target, a **chained** rename (a new name equal to another live variable — would
  strand config, do them one at a time), or two vars renamed to the same name. On commit,
  in **exactly** this order: (1) compute `from` = on-disk `(Author,Name)`, `to` = new pair,
  `var_rename` = changed existing-field vars; (2) **scope sweep FIRST** —
  `config::migrate_renamed_module` moves stored config across every scope; on error, abort
  **without** touching the manifest; (3) build the new manifest from the **on-disk body**
  (`ModuleDraft::baseline`, *not* `snapshot()` — see below) — apply
  the new Author/Name and rewrite in-module references via `schema::apply_var_renames`
  (each `{old}` interpolation token → `{new}`, each exact `old` identifier in a `Requires`
  → `new`, plus each field's own `Variable`; exact-token match so `old_thing` / `global:old`
  survive); (4) write the manifest **LAST, in place** (file never renamed; `id()` comes from
  JSON meta) via `config::write_atomic`. *Why this order:* the sweep is idempotent and the
  manifest is written last, so a crash between (2) and (4) leaves the manifest on the OLD
  identity — re-pressing Rename re-runs cleanly (already-moved scopes no-op). No WAL/journal.
  Dropped vars reuse the `carryover_report` banner; the editor stays open on the new `id`.

  **`perform_rename(migrate: bool)`** (2026-07-19, issue #19) — `true` is the historical
  path described above and is unchanged, ordering included. `false` (the "Rename Only"
  answer to the migrate offer) **skips steps 2 and 2b outright** and renames the manifest
  alone. *The crash-safety property survives because on that path there is nothing for it to
  protect:* with no step 2 to be half-done, the whole operation is step 4's single
  `write_atomic`, which is atomic by construction — either the old manifest or the new one is
  on disk, never an intermediate. Steps 2 and 2b are gated **together**: declining the
  migration declines the disk sweep and the in-memory IDE-preview remap as one, because a
  half-swept state (new identity on disk, old identity in the preview column, or the
  reverse) would be a bug in either direction. The error contract is unchanged and still
  total — `RenameError::Migration` is simply unreachable when `migrate == false`, since the
  only call that produces it is the one being skipped, so no variant changes meaning and
  none is added. With nothing moved there is nothing dropped in the moving, so the report is
  empty and the banner shows nothing — correct, because the user was just told in the dialog
  exactly what staying behind means.
  **`perform_rename` returns `Result<(), RenameError>`** (2026-07-19, issue #30), with one
  variant per failure mode: `NotApplicable` (the gate refused — nothing was attempted, and
  nothing on disk or in memory was touched), `Migration(String)` (step 2 failed; the
  manifest was deliberately not written) and `ManifestWrite(String)` (step 4 failed, after
  the sweep had already landed — idempotent, so re-pressing Rename retries cleanly).
  *Why an enum and not the `Result<(), String>` the issue suggested:* "refused" and "tried
  and broke" are genuinely different answers for a caller deciding whether to fall back to
  another action, and a string cannot carry that distinction without the caller matching on
  prose. **The banner is unchanged and is not replaced by the return value** — it is the
  *user's* channel and every failure still surfaces there (or on stderr) exactly as before;
  `RenameError` is the *caller's* channel. Before this, the only signal was the banner, so a
  caller had to infer the outcome from how the draft happened to be left afterwards — an
  inference that worked by coincidence rather than contract, and that stopped holding once
  075183b changed the post-rename draft bookkeeping.
  This step order is load-bearing and must not be reordered by anything that reuses it.

  **Rename writes the identity only** (2026-07-19 — the independence decision in [module-editor-save.md](module-editor-save.md)).
  Step (3) used to build the manifest from `snapshot()`, i.e. the whole *in-memory*
  body, so Rename silently saved the body too. It now builds from
  `ModuleDraft::baseline`. *Why `baseline` and not a re-read of the file:* `baseline`
  **is** the on-disk state by definition — it is the value `ModuleDraft::dirty` measures
  against. A re-read would be a second source of truth that can disagree with it (an
  external edit, a text-vs-serde round-trip difference), and step (6) re-bases the draft
  onto exactly these bytes, so a disagreement would leave `dirty()` answering about
  state the write never saw. `from` (the identity the scope sweep migrates *away* from)
  is read off the same value for the same reason.

  **The `!dirty() || save_enabled()` gate is gone.** It was added earlier the same day
  because Rename wrote the body and could therefore commit unsaved — even
  `extension::validate`-rejecting — edits behind the user's back. Rename no longer
  writes the body, so a dirty or invalid body is not a reason to refuse a rename;
  renaming a module with a half-finished field in progress must work. The surviving
  gates are `editable && has_pending_identity() && identity_error.is_none()`.

  **Step (6), the draft bookkeeping** — the subtle half. After the write, disk holds the
  NEW identity and the OLD body. The draft used to be dropped and re-seeded from disk
  via `ensure_draft` (correct only while disk and draft agreed, i.e. while Rename also
  wrote the body); re-seeding now would throw the pending body edits away. So the entry
  is **re-based in place** instead — it never needed re-keying, since the manifest is
  rewritten in place and `drafts` is keyed by path. Updated: `id`, `baseline`,
  `baseline_vars`, and `identity` (re-seeded from the new on-disk identity, so nothing
  reads as pending). The live body travels across the rename too — its Author/Name are
  set to the new pair and `apply_var_renames` runs over it. *Why rename the live body's
  variables as well:* otherwise a later Save would write the OLD variable names back,
  undoing the manifest half of the rename while the config sweep had already moved the
  stored values under the new ones. Its UI fields make that trip through **one synthetic
  section** and are split back by the original per-section counts, because
  `Extension::ui` is an `IndexMap` and folding `sections` into it would collapse two
  identically-named sections — legal in a draft mid-edit, blocked only at the Save gate.
  Resulting state: `has_pending_identity()` false, `dirty()` unchanged (body edits
  against an equally-renamed baseline), `has_unsaved_work()` therefore exactly "there
  are body edits". Pinned by
  `rename_writes_the_new_identity_and_leaves_the_body_edit_pending`.
