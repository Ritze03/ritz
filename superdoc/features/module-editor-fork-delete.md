# Manifest editor — Fork, Create and Delete

The Fork, Create (+ New Module) and Delete operations of the manifest editor. Part of [module-editor.md](module-editor.md) and the [settings GUI](settings-gui.md).

- **Fork / Create / Delete** (Phase 3 stage 2a) — the editor header carries a **Fork**
  button (on *any* module, bundled or user) and a **Delete** button (only when
  `editable`), laid out **[Fork] [Delete] [Close] [Save]** left→right (plus **Rename** when an
  identity edit is staged). In **IDE mode**, a bundled (non-`editable`) module drops
  Close and Save too, leaving just **[Fork]** — see [ide-module-header.md](ide-module-header.md); this
  is unchanged in Config mode. Creating a new module is reached only via IDE Mode's
  **+ New Module** button (see the nav-panel bottom band in [settings-navigation.md](settings-navigation.md)) — the Config-mode
  `ext_list` header's own glyph-only **+** button and the read-only module detail
  view's **✎ Edit** button were both removed on 2026-07-19 as redundant now that IDE
  Mode owns module creation and editing; forking is reached from inside the editor, so
  there is one place to do it. Fork/Create open `GuiApp::module_dialog`
  (`ModuleDialog` — Author + Name, Fork adds a "Copy saved settings" checkbox), rendered by
  `GuiApp::render_module_dialog` with live red/green uniqueness feedback
  (`name_collides`, whole loaded set) and the confirm button disabled while colliding or
  Name empty. On confirm:
  - **Fork** (`GuiApp::perform_fork`) deep-copies the parent `Extension`, sets the new
    Author/Name + `ForkedFrom = "<parentAuthor>::<parentName>"`, writes it to the user
    extensions dir under `sanitize(Author)__sanitize(Name).json` (suffixed `-2`, `-3`, …
    on slug clash — `unique_slug_path`/`uniquify_slug`) via `config::write_atomic`, and if
    "Copy saved settings" is on calls `config::snapshot_config_to_fork`. It then reloads
    and opens the fork in the editor (now an editable user module; the bundled parent is
    untouched on disk).
  - **Create** (`GuiApp::perform_create`) writes a minimal valid template (meta + one empty
    `General` UI section, no builders) that passes `extension::validate`, then reloads and
    opens it.
  - **Delete** (`GuiApp::delete_module`, gated behind a `ConfirmAction::DeleteModule`
    dialog with an "Also purge saved settings" checkbox, default OFF) removes the manifest
    file; when purge is checked it runs `GuiApp::config_cleanup` after reload so the now
    undeclared vars are swept across every scope. Bundled modules are never deletable.
- **Dropped-var report** — a fork snapshot (and later rename) returns
  `(scope-label, dropped-vars)` entries; `GuiApp::set_carryover_report` formats a non-empty
  report into `GuiApp::carryover_report`, shown as a dismissible banner atop the editor.
  (A clean copy carries everything, so this is usually empty.)
