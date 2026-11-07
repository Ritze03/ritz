# Launch-command preview footer

The bottom preview panel that shows the assembled launch command in `Mode::Config`. Part of the [settings GUI](settings-gui.md); the IDE equivalent is on [ide-mode.md](ide-mode.md).

## Launch-command preview footer

Two different panels depending on `Mode`. In `Mode::Ide` the full-width footer below is
not declared at all — see [ide-mode.md](ide-mode.md) (the IDE-mode preview column).

The bottom `preview` panel (in `GuiApp::ui`, `Mode::Config` only) is either a fixed 198px band or, if
`GeneralConfig::dynamic_preview` is on, sized to its content. It shows the **About**
box (repo link + credits, `crate::gui::GuiApp::render_about`) when `NavSel` is
`GeneralSettings` — there's no launch command to preview there — otherwise it calls
`crate::context::assemble_launch` with whichever resolution matches the panel: when
editing a **Profile**, the edit-scope resolution (so the preview reflects the profile
being edited even if it's not the active one for any game); when `GuiApp::focused_module()`
is `Some` (the draft-spliced spec set, the edited module's entry
replaced by `ModuleDraft::snapshot`, resolved via `GuiApp::resolve_specs_for_game` — one
clone/frame, no disk, assembler signature unchanged) plus the red `lossy_env_overwrites`
lint (see [diagnostics-band.md](diagnostics-band.md)) — **this branch is currently unreachable**, since focus is
only ever set under `Mode::Ide`, which declares no `preview` panel at all (see [module-editor.md](module-editor.md)); otherwise the game resolution. *Why Config mode keeps the
lint in its launch band* while IDE mode moved it out (2026-07-19): there is no editor band
in Config mode to move it to — `ide_editor_band` is declared only under `Mode::Ide`. The
assembled command is rendered with `crates/ritz-app/src/gui.rs:command_job`,
which highlights every `%command%` token in the accent color. See
[launch-command-assembly.md](launch-command-assembly.md) for what `assemble_launch`
does with the resolved fields.
