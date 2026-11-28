# Settings GUI — the window that renders extensions and previews the launch command

The settings manager is the whole visible surface of ritz: a native egui window with a
navigation panel (games/profiles/general/global), a module tree, a dynamically-rendered
field editor for whichever module is selected, and a live launch-command preview.
Everything lives in `crates/ritz-app/src/gui.rs` (~14.4k lines as of 2026-07-19), one
`GuiApp` struct implementing `eframe::App`.

> The line count is stamped with the date it was measured rather than left bare: it
> has been wrong twice already (the header claimed ~3.4k while the file was ~8.7k, and
> was ~14.4k by the time that was noticed). A dated figure tells you how much to trust
> it; an undated one just rots. Re-measure with `wc -l`, don't guess.

## Pages

The settings GUI is documented one topic per page.

**Window and layout**

- [settings-window.md](settings-window.md) — the two modes, title bar, `Mode::Config` layout, General Settings panel, confirmation dialog, using it.
- [ide-layout.md](ide-layout.md) — `Mode::Ide` panel layout: module tree | manifest editor | interactive preview.
- [ide-module-header.md](ide-module-header.md) — the full-width IDE header band (`ide_module_header`).

**Navigation**

- [settings-navigation.md](settings-navigation.md) — the navigation panel: body, bottom band, `NavSel`, tree rows, the "Global Profile" label.
- [nav-category-tab-bar.md](nav-category-tab-bar.md) — the category tab bar (Profiles / Logs / IDE Mode / Settings) in the middle of the title bar.
- [module-tree.md](module-tree.md) — which modules each screen lists (`cur_specs`) and the module tree.

**Config field editing**

- [field-rendering.md](field-rendering.md) — `render_field` and the config-values editor.
- [field-value-editors.md](field-value-editors.md) — `render_value_editor`: per-type widgets and write guards.

**Manifest editor (IDE mode)**

- [module-editor.md](module-editor.md) — entering/leaving, key bindings, locked trees, focus stability.
- [module-editor-structure.md](module-editor-structure.md) — header/status/body split, draft state, editability.

- [module-editor-unsaved-guards.md](module-editor-unsaved-guards.md) — leaving or closing with unsaved edits.
- [module-editor-widgets.md](module-editor-widgets.md) — write-back rules and shared layout idioms.
- [module-editor-identity.md](module-editor-identity.md) — staged identity edits and trimming.
- [module-editor-save.md](module-editor-save.md) — Save vs. Rename independence and save gating.
- [module-editor-rename.md](module-editor-rename.md) — Rename / identity migration (`perform_rename`).
- [module-editor-fork-delete.md](module-editor-fork-delete.md) — Fork, Create and Delete.
- [module-drafts.md](module-drafts.md) — multi-draft model (`GuiApp::drafts`, S4a).
- [unsaved-vs-dirty.md](unsaved-vs-dirty.md) — unsaved work vs. dirty.

**Preview and diagnostics**

- [launch-preview.md](launch-preview.md) — the launch-command preview footer (`Mode::Config`).
- [inheritance-preview.md](inheritance-preview.md) — the per-layer inheritance preview.
- [ide-mode.md](ide-mode.md) — IDE preview column, preview game selector, spec resolution.
- [ide-preview-scratch-layer.md](ide-preview-scratch-layer.md) — the interactive scratch layer (S5a).
- [ide-preview-buffer-keys.md](ide-preview-buffer-keys.md) — buffer-key namespacing, `show_legend`, `read_only`, widget ids.
- [diagnostics-band.md](diagnostics-band.md) — the diagnostics band: severity vocabulary, pinned info line.
- [preview-lints.md](preview-lints.md) — the preview lints and `lossy_env_overwrites`.

## Related links

- [scoped-config.md](scoped-config.md) — the four-layer resolution model
  (`Provenance`, tri-state, profile-chain depth) that `render_field` visualizes.
- [extension-system.md](extension-system.md) — how a manifest's `UI`/`Requires`/field
  types are parsed, which the field renderer ([field-rendering.md](field-rendering.md)) walks.
- [bundled-modules.md](bundled-modules.md) — what the custom-env/custom-args/backend
  modules this GUI special-cases actually do.
- [launch-command-assembly.md](launch-command-assembly.md) — what the preview footer's
  `assemble_launch` call produces.
- [../ui/STYLING-GUIDE.md](../ui/STYLING-GUIDE.md) — the theme/color-role rules
  `render_field` and friends follow (`theme::scope_color`, `theme::ACCENT`, button
  helpers).
