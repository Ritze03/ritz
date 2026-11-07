# Manifest editor — `render_module_editor`

The IDE-mode editor for a module's manifest: entering and leaving, key bindings, locked trees and focus stability. Part of the [settings GUI](settings-gui.md). Sibling pages: [header/status/body split, draft state, editability](module-editor-structure.md), [unsaved guards](module-editor-unsaved-guards.md), [widgets and layout idioms](module-editor-widgets.md), [identity edits](module-editor-identity.md), [save vs. rename](module-editor-save.md), [rename and migration](module-editor-rename.md), [fork, create and delete](module-editor-fork-delete.md).


Opening a module in the **IDE Mode** tab routes through `GuiApp::focus_module`, which sets
`GuiApp::focused_module: Option<String>` — a plain field, independent of `nav_sel` (S4b,
2026-07-19; see "Two modes" in [settings-window.md](settings-window.md#two-modes-modeconfig-and-modeide)) — whose central panel is a full editor for the module's
*manifest* (not its config values). *Why the IDE Mode tab is now the only route*
(2026-07-19): the Config-mode module detail header used to carry an **✎ Edit** icon
button calling the same handler, and **Ctrl+E** used to open the editor for
`cur_specs[selected_ext]`. Both were removed as redundant entry points now that IDE
Mode owns module authoring — the Edit button because a second door into the editor
from a read-only view was confusing, Ctrl+E because it was keyed off `selected_ext`,
an index that only exists because the Config-mode `ext_list` column exists (see [brainstorm/ide-mode.md](../brainstorm/ide-mode.md), which staged it as "removed for now, not ported"). The
keybinding may be revisited once IDE Mode has its own notion of a selected module.

- **Entering / leaving** — `GuiApp::focus_module(id)` sets `focused_module = Some(id)`,
  immediately builds that module's draft via `GuiApp::sync_focused_draft`, and
  does not touch `nav_sel` at all (S4b) — there is no "prior view" to remember any more,
  because focusing a module never moves `nav_sel` away from whatever real config scope was
  already selected. Which module the editor is *focused* on is read through the single
  accessor `GuiApp::focused_module() -> Option<&str>`; drafts themselves are keyed
  independently (see [module-drafts.md](module-drafts.md)), so leaving the editor no longer destroys
  anything but the focused draft. `GuiApp::close_focused_draft` (renamed from
  `exit_module_editor` in S4b, which is what pre-S4b restored a remembered `nav_sel` via
  `editor_return`/`editor_exit_target` — both deleted, nothing left to restore) removes
  that one entry and clears focus. The header's
  always-present close button (labelled **Discard** in IDE mode, **✕ Close** in Config mode;
  both `TopAction::Close`) acts on the *focused* draft only — with an editable draft that
  holds unsaved work (`has_unsaved_work`, so a staged rename counts, issue #34) it
  opens the `ConfirmAction::DiscardEdits` modal first and only `discard_module()`s on
  confirm, which in IDE mode re-seeds that draft from disk and stays on the same module.
  **Save** also clears focus on success (`GuiApp::close_focused_draft`), so the
  `Mode::Ide` reopen invariant lands the user back on the real (now-saved) module the very
  next frame.

  *Why `focus_module` builds the draft on the spot instead of leaving it to the next
  frame's top-of-frame sync* (2026-07-19, issue #5): both interactive routes that move
  focus — a click on an IDE tree row, and entering IDE mode via `select_nav_category` —
  run inside `render_nav_panel`, which `GuiApp::ui` declares **after** its top-of-frame
  `sync_focused_draft` but **before** the header band, the editor column and the preview
  column. Setting focus alone therefore left those three rendering against a
  `focused_module` with no draft behind it for exactly one frame: `editor_header_info`
  returns `None`, the editor column prints "Loading…" and the preview column blanks, all
  self-healing on the next frame — a visible flash on the mode's most common gesture.
  Syncing at the point of the focus change removes the window outright rather than racing
  the panel declaration order, so the frame-order comments in `ui()` (load-bearing for the
  *panel rects*) have one less thing riding on them. `sync_focused_draft` bundles
  `ensure_draft` + `refresh_draft_name_error` + `refresh_identity_state` because those
  three must stay together — a draft whose two error states were not refreshed is a draft
  the Save gate reads stale. *Why no separate Discard button:* Close already means
  "leave without saving"; two buttons for one outcome, with the warning attached to only one
  of them, was the confusing part.

- **Locked trees while editing** — the nav-away guard ([unsaved guards](module-editor-unsaved-guards.md)) is now a *backstop*, not the
  normal path. **Both trees key their lock on `unsaved_drafts`, never on `drafts`
  itself** — this distinction matters and is corrected as of 2026-07-31, issue #41 (see
  that entry, and [brainstorm/ide-mode.md](../brainstorm/ide-mode.md)'s "Why" note, for the bug this
  replaced): the **left nav** (Profiles / Games / General / Global,
  `render_nav_panel`'s `Mode::Config` arm) is wrapped in
  `ui.add_enabled_ui(self.unsaved_drafts.is_empty(), …)`, and the Config-mode **MODULES
  tree** (`ext_list`'s `tree_live`) now uses the identical predicate,
  `self.unsaved_drafts.is_empty()`. *Why the left nav is only locked then:* it retargets
  the editor's live launch preview, which is useful — the lock exists to protect unsaved
  edits, not to pin the preview. Exit stays Close / Save (or Ctrl+S), or — since drafts
  are multi-draft (S4a) — simply re-focusing a different module in IDE mode, which drops
  nothing.
- **Keybinds** (handled at the top of `GuiApp::ui`, before panels render) — **Ctrl+S**
  triggers Save when the editor is open and `ModuleDraft::save_enabled` holds (same gate
  as the button), a no-op otherwise; **Ctrl+R** hot-reloads extensions and configs
  through `GuiApp::request_reload`. The `command` modifier means text editing is never
  swallowed. *There is deliberately no Ctrl+E* — see the entry-point note at the top of this page.

  Both shortcuts are **guarded on `confirm.is_none()`** (Ctrl+R since 2026-07-19, issue
  #38 — Ctrl+S always was). *Why:* the confirmation dialog's backdrop eats **pointer**
  input only, so a keyboard shortcut fires straight through an open modal; the toolbar
  buttons that run the same two reloads individually are genuinely blocked by the
  backdrop and need no guard, which is exactly the inconsistency #38 closed. *Why it
  matters even though it cannot corrupt anything* — and it can't: `perform_rename`
  re-checks `identity_error` at execution time and re-derives its target from the live
  draft, so a dialog's captured state is advisory. The cost is a smaller data loss:
  `reload_configs` → `switch_game` clears `text_buffers` and `multi_edit`, and any row
  that has not yet reached `cleaned` — a freshly added blank multi_string row, an env
  pair with an empty or invalid NAME — lives *only* in `multi_edit`.
- **Focus stability (no reflow steal)** — the dirty/identity/validation status lines that
  appear on the first keystroke must not knock the focused `TextEdit` out of focus. Two
  mechanisms guarantee this: (1) the "unsaved changes / All changes saved" line is
  **always rendered** (greyed when clean) so the clean→dirty transition never inserts a
  line above the fields — and in IDE mode, where the lines now live in the diagnostics
  band, they are out of the editor column altogether and cannot shift the body at all
  (issue #26); (2) the body `ScrollArea` carries an explicit `id_salt`
  ("module_editor_body") and **every** editor `TextEdit` a stable `.id_salt` keyed on its
  structural path (section/field/block index + role), so a focused box keeps the same egui
  id — and thus focus — even if a banner above it appears and shifts its screen position.
