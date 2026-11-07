# Manifest editor — header/status/body split, draft state and editability

How `render_module_editor` is assembled from header, status lines and body, how it reads the module draft, and when a module is editable. Part of [module-editor.md](module-editor.md) and the [settings GUI](settings-gui.md).

- **Header / status / body split** (2026-07-19) — `render_module_editor` is assembled from
  three pieces rather than one straight-line function:
  - `GuiApp::editor_header_info(id) -> Option<EditorHeaderInfo>` snapshots the name,
    version, author and every gate flag (`editable`, `dirty`, `unsaved`, `save_on`,
    `has_identity`, `identity_err`, `sections_unique`, `validate_err`, `req_ok`) out of the
    draft. `dirty` is the body-vs-disk check that explains the Save gate; `unsaved` is
    `has_unsaved_work` and is what the state line and Close read. It takes
    `&self` only, so it can run **before any panel is declared**.
  - `render_editor_header_row(ui, cache, info, ide_mode) -> TopAction` draws the
    name/version/author heading and the `[Fork] [Delete] [✕] [Save]` (+ `Rename`)
    cluster, and *returns* the click rather than acting on it. `ide_mode` hides
    Save/Close for a bundled module in IDE mode only — see [ide-module-header.md](ide-module-header.md).
  - `editor_status_lines(info) -> Vec<StatusLine>` builds the dirty/validation/identity
    messages **once**, and two surfaces lay that one list out two ways:
    `render_editor_status_lines(ui, info)` stacks them as ordinary labels in the
    Config-mode editor body, painting by `StatusLine::config_color`; IDE mode feeds them
    through `ide_diagnostic_entries` into the diagnostics band, painting by
    `StatusLine::severity` (issue #26). *Why an entry carries both a colour and a
    severity:* Config's state line is green when dirty, grey when clean and red when
    bundled — three colours for what is one informational message under the severity
    vocabulary, so severity cannot be mapped back onto Config's palette without changing
    Config mode. Splitting the list from its layout is what keeps the two surfaces from
    drifting — each only ever shows one mode's version, so a divergence would be
    invisible in use.

  *Why the snapshot struct rather than passing `&ModuleDraft`:* IDE mode renders the header
  row in a **different panel closure** from the body (see [ide-module-header.md](ide-module-header.md)), while the
  body holds `&mut self.module_draft` for its whole scope. Handing the header owned, plain
  data means neither closure borrows the draft while the other runs — that decoupling is
  what makes the full-width header band possible at all. The two free functions take the
  `IconCenterCache` directly for the same reason.

  `render_module_editor`'s `header_inline: bool` parameter selects between the two layouts:
  Config mode passes `true` (header drawn in the editor column, action dispatched there);
  IDE mode passes `false` and owns both itself. **The status lines follow the header row**
  (2026-07-19, issue #26): `render_module_editor` draws them only on the `header_inline`
  path, and IDE mode draws them in its diagnostics band instead — rendering both would put
  them on screen twice. Gated on `header_inline` rather than `self.mode` because `header_inline` is
  what actually means "this column owns the header"; the two agree today, and if a third
  call site ever disagrees, the header and its status lines should still travel together.

  `GuiApp::dispatch_top_action(action, id, unsaved, editable)` carries out the click and is
  shared by both paths, so Save / Close-as-Discard / Fork / Rename / Delete can never drift
  between modes.

- **Draft state** — `GuiApp::module_draft: Option<ModuleDraft>`, (re)synced each frame by
  `GuiApp::ensure_draft`. A `ModuleDraft` holds the module `id`, its `manifest` path, an
  `editable` flag, the `Extension` (minus UI sections), the UI `sections` as an ordered
  `Vec<(name, fields)>` (folded back via `ModuleDraft::snapshot`), a `baseline` JSON value
  (the on-disk manifest) for the `dirty()` check, a `baseline_vars` set, a `name_error`
  (on-disk-identity collision, feeds the Save gate), and a `PendingIdentity` (staged
  Author/Name/Variable edits) + its `identity_error`. *Why sections live in a `Vec`, not the
  `IndexMap`:* reorder/rename/remove become plain `Vec` ops with no mutable-key problem.
- **Editability** — a module is editable only when its manifest is *not* one of the
  bundled sets (`GuiApp::module_editability` checks the `default/` / `built-in/` rel-dir
  roots; those are bootstrapped into the user config dir but stay inspect-only until
  forked). Bundled modules render the same widgets **disabled**, Save shows a
  "Fork to edit" tooltip.
