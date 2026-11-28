# Ritz — Documentation

Ritz is a Linux game launcher with a pluggable extension system. Start with
[architecture/overview.md](architecture/overview.md) for the big picture, then use the
sections below to find the doc you need.

## architecture/ — how the code fits together

- [Overview](architecture/overview.md) — big-picture hub: module map, data flow, where to look for X. **Start here.**

## features/ — what the launcher does

- [Extension System](features/extension-system.md) — the module/builder engine extensions plug into.
- [Scoped Config](features/scoped-config.md) — four-layer config inheritance (extension default / global / profile / game).
  - [Module config migration](features/module-config-migration.md) — moving a module's config across scopes on fork / rename.
  - [Profile management](features/profile-management.md) — renaming or deleting a profile sweeps every reference.
- [Settings GUI](features/settings-gui.md) — hub for the settings window; links to the pages below.
  - [Settings window](features/settings-window.md) — modes, title bar, Config layout, General Settings panel, confirmation dialog.
  - [IDE layout](features/ide-layout.md) — `Mode::Ide` panel layout.
  - [IDE module header](features/ide-module-header.md) — the full-width IDE header band.
  - [Navigation panel](features/settings-navigation.md) — nav body, bottom band, `NavSel`, the "Global Profile" label.
  - [Category tab bar](features/nav-category-tab-bar.md) — the title-bar Profiles / Logs / IDE Mode / Settings tabs and their placement.
  - [Module tree](features/module-tree.md) — `cur_specs` and the module tree.
  - [Field rendering](features/field-rendering.md) — `render_field`, the config-values editor.
  - [Field value editors](features/field-value-editors.md) — per-type widgets and write guards.
  - [Manifest editor](features/module-editor.md) — entering/leaving, key bindings, locked trees, focus stability.
  - [Manifest editor: structure](features/module-editor-structure.md) — header/status/body split, draft state, editability.

  - [Manifest editor: unsaved guards](features/module-editor-unsaved-guards.md) — leaving or closing with unsaved edits.
  - [Manifest editor: widgets](features/module-editor-widgets.md) — write-back rules and shared layout idioms.
  - [Manifest editor: identity](features/module-editor-identity.md) — staged identity edits and trimming.
  - [Manifest editor: Save](features/module-editor-save.md) — Save vs. Rename independence and gating.
  - [Manifest editor: Rename](features/module-editor-rename.md) — `perform_rename` and the migrate offer.
  - [Manifest editor: Fork / Create / Delete](features/module-editor-fork-delete.md) — the module lifecycle operations.
  - [Module drafts](features/module-drafts.md) — the multi-draft model (S4a).
  - [Unsaved vs. dirty](features/unsaved-vs-dirty.md) — what counts as unsaved work.
  - [Launch preview](features/launch-preview.md) — the `Mode::Config` launch-command footer.
  - [Inheritance preview](features/inheritance-preview.md) — per-layer inheritance table.
  - [IDE preview](features/ide-mode.md) — preview column, game selector, spec resolution.
  - [IDE scratch layer](features/ide-preview-scratch-layer.md) — the interactive preview layer (S5a).
  - [IDE buffer keys](features/ide-preview-buffer-keys.md) — buffer-key namespacing, `show_legend`, `read_only`, widget ids.
  - [Diagnostics band](features/diagnostics-band.md) — severity vocabulary and the pinned info line.
  - [Preview lints](features/preview-lints.md) — `preview_lints` and `lossy_env_overwrites`.
- [Splash & New-Game Wizard](features/splash-and-new-game-wizard.md) — launch splash screen and new-game flow.
- [Process Supervisor](features/process-supervisor.md) — game process lifecycle management.
  - [Session logs](features/session-logs.md) — per-launch game log files, retention, Open Logs and the Logs tab's log view.
- [Hooks & Scripts](features/hooks-and-scripts.md) — lifecycle hooks and user scripts.
- [Launch Command Assembly](features/launch-command-assembly.md) — `%command%` and launch block assembly.
- [Bundled Modules](features/bundled-modules.md) — reference for modules shipped with Ritz.
- [Runtime Backends](features/runtime-backends.md) — the LSFG-VK `Backend`-trait handler (the list-backed `custom-env`/`custom-game-env`/`custom-args` `Backend` values are a builder pre-pass, documented in Launch Command Assembly instead).
- [Resource Export](features/resource-export.md) — exporting embedded resources (bundled extension manifests).
- [Installation](features/installation.md) — `install.sh` (ritz-get spec v1): build, symlink into `$HOME/.local/bin`, update, remove.

## ui/ — interface conventions

- [Styling Guide](ui/STYLING-GUIDE.md) — egui styling conventions and reusable helpers.

## brainstorm/ — design records & decision logs

- [Custom Module Editor](brainstorm/custom-module-editor.md) — design record and decision log for the GUI custom-module editor (implemented; branch `feat/custom-module-editor`).
- [IDE Mode](brainstorm/ide-mode.md) — design record for the three-column module authoring mode (module tree + editor + live WYSIWYG preview); stages S1–S5 shipped, S6 (IDE settings pane) not built.
  - [Findings and staging](brainstorm/ide-mode-findings-and-staging.md) — code findings, open items, staged plan S1–S6.
  - [Applied log](brainstorm/ide-mode-applied-log.md) — what shipped, stage by stage (index of the three log pages).
    - [Issue #41 S4b](brainstorm/ide-mode-applied-issue41-s4b.md)
    - [S4a / S5](brainstorm/ide-mode-applied-s4a-s5.md)
    - [S3b](brainstorm/ide-mode-applied-s3b.md)

## claude-instructions/ — mandatory rules for agents

- [Working with the Docs](claude-instructions/documentation.md) — doc-maintenance discipline: read before you touch, update after you change.
- [Changelog Maintenance](claude-instructions/changelog.md) — every user-facing change adds a short plain-language dated entry to `CHANGELOG.md`.
- [Documentation Version Policy](claude-instructions/documentation-version-policy.md) — how doc/version markers get bumped.

## meta/

- [Terminology](meta/TERMINOLOGY.md) — project-specific vocabulary glossary.
