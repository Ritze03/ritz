# Manifest editor — identity edits (Author, Name, trimming)

How staged identity edits behave and where module identity is trimmed. Part of [module-editor.md](module-editor.md) and the [settings GUI](settings-gui.md); renaming itself is [module-editor-rename.md](module-editor-rename.md).

- **Staged identity edits vs Save** (Phase 3 stage 2b) — for an editable module, Author,
  Name and every *existing* field's `Variable` are editable, but their edits go into a
  separate `PendingIdentity` (`identity.author` / `identity.name` /
  `identity.var_edits[current-name]`), **never** `ext.meta` or `field.variable`. Because
  `ModuleDraft::snapshot` reads only `ext`/`sections`, identity edits never mark the draft
  `dirty()` and never enable Save — they commit
  *only* through the explicit **Rename** action. A *newly-added* field's `Variable` is still
  edited directly (no config to orphan). Version stays fixed. `ModuleDraft::name_error`
  (on-disk identity, `GuiApp::refresh_draft_name_error`) feeds the Save gate and stays
  `None` for an existing module; the *pending* identity's validity is a separate
  `identity_error` (`GuiApp::refresh_identity_state` → `ModuleDraft::compute_identity_error`).
- **Module identity is always trimmed — at every boundary** (2026-07-19) — Author, Name
  and field `Variable` are stripped of surrounding whitespace when they are **loaded**,
  when they are **saved**, and when they are **read out of a text box**. The three
  boundaries:
  - **Load & save (structural).** `ritz_core::schema` gives `ExtensionMeta::name`,
    `ExtensionMeta::author` and `UiField::variable` a trimming `deserialize_with`
    (`de_trimmed`) *and* `serialize_with` (`ser_trimmed`). Every manifest read is
    therefore trimmed no matter who wrote it, and every manifest write is trimmed no
    matter what is in memory. This is one place, not a `.trim()` per call site.
  - **Read-from-textbox.** The live buffers are read through
    `PendingIdentity::staged_author()` / `staged_name()` / `staged_var_changed()`.
    Everything downstream goes through them: `has_pending_identity`,
    `compute_identity_error`, `draft_identity_collides`, `refresh_identity_state`,
    `perform_rename`, and the
    `(rename pending)` notes under Author / Name / Variable. The Fork/Create dialog
    already trimmed at its own boundary (`render_module_dialog`).

  *Why:* trailing whitespace is **invisible**, but `==` sees it. `has_pending_identity`
  used to compare the raw buffers, so one typed space made a module report a pending
  rename it did not have — which lit the `(rename pending)` note, the diagnostics-band
  warning and the Rename button, put the module into `unsaved_drafts`, and made the
  close/nav discard prompt claim work that did not exist. In the other direction a
  hand-edited manifest carrying `"Name": "Foo "` loaded as a module that could never
  match itself: permanently pending, with config stored under a key nothing would ever
  resolve. Neither failure showed the user anything to look at.

  > **Do not "simplify" this into an in-place trim.** `identity.author` / `identity.name`
  > and the `var_edits` buffers are live `TextEdit` buffers, and module names
  > legitimately contain interior spaces ("LSFG VK"). Normalising the buffer each frame
  > deletes the space the instant it is typed, so the second word can never be reached
  > and the field becomes impossible to type into. **Trim on read; never mutate the
  > buffer.** Regressions: `whitespace_only_identity_edit_is_not_a_pending_rename` (which
  > also asserts an interior space survives),
  > `untrimmed_manifest_loads_trimmed_and_presents_as_clean`,
  > `saving_writes_trimmed_identity_even_if_memory_is_untrimmed`.

  **Section names** are the same class and are handled the same way: `ModuleDraft::snapshot`
  folds them into `ext.ui` trimmed, and `sections_unique` compares them trimmed. *Why:*
  `ext.ui` is an `IndexMap`, so `"General"` and `"General "` are two visually identical
  keys — untrimmed, one of them silently disappeared on Save instead of being reported as
  the duplicate it is.

  **`Requires` expressions** are the third member of the class (2026-07-19, issue #29).
  `requires_edit` decided `None`-vs-`Some` on `s.trim()` but stored the raw `s`, so `"  "`
  correctly became `None` while `" enabled "` kept its padding. `gui::normalize_requires`
  now trims every `Requires` in the manifest — `UiField`, `ENV_VARS`/`GAME_ENV_VARS` and
  their builder steps, `WRAPPERS` and their builder steps, `GAME_LAUNCH_ARGS` — in the same
  `snapshot()` fold as section names.

  *Why it is data hygiene and not a behaviour fix:* `condition::tokenize` skips whitespace,
  so `" enabled "` and `"enabled"` always parsed to the same AST. What the padding broke was
  `dirty()`, which is a **serialized-value** comparison — two logically identical drafts
  compared unequal, re-triggering the spurious-dirty class `6f47e5a` fixed — and the padding
  also landed verbatim in the written manifest.

  *Why at the snapshot fold rather than in `requires_edit`'s write-back*, which is what the
  issue proposed: `val` **is** the live `TextEdit` buffer, so trimming on write-back eats a
  trailing space the instant it is typed and the user can never get from `enabled` to
  `enabled AND !clear` — the identical hazard the block-quote above describes for identity
  buffers. Trim on read, mutate the buffer never.

  > **`normalize_requires` trims but must never collapse `Some("")` to `None`.** Bundled
  > manifests ship an explicit `"Requires": ""` (`dxvk.json`), so `Some("")` is a real
  > on-disk state; nulling it makes `snapshot()` differ from `baseline` and merely *opening*
  > DXVK marks it unsaved with nothing on screen to change back. Empty and absent both mean
  > "always true" to `condition::eval_opt`, so keeping them distinct costs nothing and keeps
  > the round-trip byte-exact. Caught by the existing
  > `rendering_a_draft_without_touching_it_leaves_it_clean` and
  > `an_empty_string_in_an_optional_slot_survives_a_render`; new regression:
  > `requires_padding_is_canonicalised_at_the_snapshot_boundary`.
