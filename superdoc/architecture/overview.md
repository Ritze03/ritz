# Architecture Overview

The start-here page for the ritz codebase: what it is, how the two crates split the
work, and the pipeline that turns Steam's `%command%` plus a stack of JSON modules into
a supervised game process. It links out to the deep-dive pages rather than repeating
them — every feature has its own page (see the [documentation map](#documentation-map)),
and the [terminology](../meta/TERMINOLOGY.md) is defined once there, not re-explained
here.

## Big picture

Ritz is a Linux Steam launch wrapper: you put `ritz %command%` in a game's Steam launch
options, and ritz inserts itself between Steam and the game. It is a native egui desktop
app that also runs headless as a launch coordinator — the same binary is both the
settings GUI and the process that Steam tracks for the game's lifetime.

The workspace is two crates:

- **`ritz-core`** — pure domain logic, no egui and no threads. The extension schema, the
  `Requires` condition grammar, four-scope variable resolution, the launch-command
  builder, and the Steam `%command%` parser. Everything here is unit-testable in
  isolation (`crates/ritz-core/src/lib.rs`).
- **`ritz-app`** — the egui binary and everything that touches the OS: window/event
  loop, the settings GUI, the splash, process supervision, shell hooks, runtime
  backends, and embedded-resource export (`crates/ritz-app/src/main.rs`).

*GUI toolkit version:* `eframe`/`egui` **0.33** (bumped from 0.29 on 2026-07-20; `Cargo.lock`
pins 0.33.x). **0.33 is a deliberate ceiling, not the latest release.** The recorded reason
was that eframe 0.34+ needed a newer rustc than the project's toolchain at the time
(*unverified today:* `Cargo.toml` sets no `rust-version`, so recheck before treating it as
a hard block). See [STYLING-GUIDE.md](../ui/STYLING-GUIDE.md) for the two rendering changes the
0.31 step introduced (`Rounding` → `CornerRadius`, explicit `StrokeKind`), and
[module-editor-unsaved-guards.md](../features/module-editor-unsaved-guards.md)'s close-guard section for why the upgrade
did **not** fix the Wayland close-request bug (issue #40) and must not be re-attempted
for that reason.

*Why two crates:* the value of ritz is the config→launch-command transformation, and
that logic is worth testing without spinning up a window or a real process. Keeping it in
a UI-free, thread-free crate means the entire pipeline — schema, conditions, resolution,
builder, Steam parser — is exercised by plain `cargo test` with no egui or OS in the
loop; `ritz-app` is a thin shell that renders and executes what `ritz-core` decides.

The one struct everything in the app hangs off is
`crates/ritz-app/src/context.rs:AppContext` — it holds the loaded extensions, config
paths, and general settings, and every mode (`--print`, splash, GUI, supervisor) starts
by calling `AppContext::load` and then `resolve_game`.

## Process model

The binary has five invocation modes, dispatched by `crates/ritz-app/src/main.rs:main`
on the first arg:

| Invocation | Mode | Function |
| --- | --- | --- |
| `ritz` (no args / no appid) | settings GUI manager | `main.rs:cmd_gui` |
| `ritz %command%` | launch coordinator (windowless) | `main.rs:cmd_launch` |
| `ritz --print %command%` | dry-run, print assembled command | `main.rs:cmd_print` |
| `ritz --help` / `-h` | print usage text (`HELP`), exit 0; first arg only | `main.rs:main` |
| `ritz --splash <appid> -- %command%` | splash window | `main.rs:cmd_splash` |
| `ritz --edit [--launch] <appid> [-- %command%]` | settings GUI for one game | `main.rs:cmd_edit` |

*Why the split into subprocesses:* the splash and the editor each spawn as their **own
process** (`main.rs:run_splash_subprocess`, `main.rs:edit_in_subprocess`). winit permits
only one event loop per process, and a separate process guarantees the window despawns on
exit. The top-level `cmd_launch` process is windowless: it spawns the splash, optionally
the editor, then supervises the game — so ritz remains the single process Steam tracks
from click to game exit.

## Data flow

The launch pipeline is a straight line from Steam's launch token to a supervised child
process. Steam expands `%command%` into a nested-`--` runtime chain, which ritz preserves
verbatim (wrap, don't dissect) and prepends its own wrappers/env to. Loading extensions
and resolving the four config scopes produces a `ResolvedGame`; the builder folds every
active module into one argv; the supervisor runs it and stays alive for the game's
lifetime, firing lifecycle hooks and backends along the way.

```
Steam %command%  +  $SteamAppId / $RITZ_APPID
      │  nested-`--` runtime chain, preserved verbatim
      ▼
steam.rs:SteamCommand::parse            [boundary — wrap, don't dissect]
      │  appid + raw command
      ▼
context.rs:AppContext::load             [load extensions + config paths]
      │  extension.rs:load_all  →  schema.rs:Extension per JSON module
      ▼
context.rs:AppContext::resolve_game     [→ ResolvedGame]
      │  resolve.rs:resolve   ext default → global → profile → game
      ▼
context.rs:ResolvedGame::build_launch
      │  builder.rs:build   [ENV_VARS][WRAPPERS][GAME_ENV_VARS] %command% [GAME_LAUNCH_ARGS]
      ▼
supervisor.rs:run                       [spawn, wait, forward exit code + signals]
      │  fires hooks.rs stages + backends/mod.rs handlers
      ▼
game process
```

*Why resolution is separate from building:* `resolve.rs:resolve` computes each field's
effective value **and its provenance** (which of the four scopes it came from) up front,
so the same `ResolvedGame` drives both the GUI's colour-coded inheritance display and the
builder — the builder never re-derives inheritance, it just reads settled values. *Why
the builder is data-driven:* modules are JSON, not Rust, so adding a new launch tweak is
a manifest drop-in, not a recompile — `builder.rs:build` walks each extension's declared
`Builder` steps and `Requires` conditions rather than hard-coding any one module's
behaviour. The escape hatch for logic JSON can't express is a named
[runtime backend](../features/runtime-backends.md), not a special case in the builder.

## Module map

| path | role |
| --- | --- |
| `crates/ritz-app/src/main.rs` | Entry point; arg dispatch to the five modes (`main`). |
| `crates/ritz-app/src/context.rs` | `AppContext` — loads extensions + config, `resolve_game`, `ResolvedGame::build_launch`. The app's hub. |
| `crates/ritz-app/src/supervisor.rs` | `run` — spawns the game, waits, forwards exit code + signals, fires hooks/backends, polls live config reloads. |
| `crates/ritz-app/src/session_log.rs` | `SessionLog` — per-session log: header, one-pipe tee of the game's output, event lines, footer. See [session-logs.md](../features/session-logs.md). |
| `crates/ritz-app/src/log_view.rs` | `Monitor` — the full-window log view (running sessions + past logs per game, tailing log pane) behind the Logs tab. |
| `crates/ritz-app/src/gui.rs` | egui settings window: `run_manager` (all games) and `run` (one game). |
| `crates/ritz-app/src/splash.rs` | Pre-launch countdown window + new-game picker + unknown-id guide. |
| `crates/ritz-app/src/hooks.rs` | Lifecycle shell hooks (`run_stage`) and dynamic ScriptBuilders. |
| `crates/ritz-app/src/backends/` | Runtime backends: `Backend` trait, `registry`, `active`; `lsfg.rs`. |
| `crates/ritz-app/src/resources.rs` | Embedded assets; `bootstrap` copies them into the config dir on startup. |
| `crates/ritz-app/src/theme.rs` | "Graphite" theme tokens + egui style — single source of colour truth. |
| `crates/ritz-app/src/icon_center.rs` | `IconCenterCache` — measured ink-box centering for icon glyphs (`Galley::mesh_bounds`), so icon rows don't read ragged. |
| `crates/ritz-app/src/fonts.rs` | `install` — registers the bundled Geist Mono / Geist / Nerd Font faces with egui; callable at runtime to switch the mono/proportional UI font. |
| `crates/ritz-app/src/image.rs` | `load_logo_texture` — decodes a PNG into an egui texture with a premultiplied box-downsample; shared by the manager and the splash. |
| `crates/ritz-app/src/notify.rs` | `send` — best-effort desktop notifications via `notify-send`; exports the app logo to the config dir once so it can be the icon. |
| `crates/ritz-app/build.rs` | Emits `cargo:rerun-if-changed` on `resources/`, because `include_dir!` embeds it but cargo cannot see that dependency. |
| `crates/ritz-core/src/schema.rs` | The `Extension` manifest schema: fields, builders, env/wrapper/arg specs. |
| `crates/ritz-core/src/extension.rs` | Discovery, loading, validation, dir-merge (`discover`, `load_all`, `validate`). |
| `crates/ritz-core/src/condition.rs` | The `Requires` grammar parser + evaluator (`parse`, `eval_opt`). |
| `crates/ritz-core/src/resolve.rs` | Four-scope resolution → effective value + provenance (`resolve`, `Resolution`). |
| `crates/ritz-core/src/variables.rs` | Per-extension resolved-variable lookup surface for the builder. |
| `crates/ritz-core/src/builder.rs` | `LaunchCommand` assembly from resolved extensions (`build`). |
| `crates/ritz-core/src/config.rs` | On-disk config: `GameConfig`, `Preset`, `GeneralConfig`, `Paths`. |
| `crates/ritz-core/src/logs.rs` | Session-log files: naming, `current*.log` symlink slots, retention `prune`, `scan_live`, `list_past`. |
| `crates/ritz-core/src/steam.rs` | `SteamCommand::parse` — the `%command%` parser. |
| `crates/ritz-core/src/lsfg_toml.rs` | Pure read-modify-write transform for lsfg-vk's `conf.toml` (`apply`, `set_multiplier`); no IO, used by the LSFG-VK backend. |
| `crates/ritz-core/src/error.rs` | `RitzError` (`thiserror`: condition parse, invalid extension, io, json) and the crate `Result` alias. |
| `crates/ritz-core/src/lib.rs` | Crate root: declares the modules and re-exports `Result` / `RitzError`; the doc comment states the "no egui, no threads" rule. |
| `install.sh` | ritz-get spec v1 installer (build + symlink into `$HOME/.local/bin`). See [installation.md](../features/installation.md). |
| `ritz.desktop` | Desktop entry (`Exec=ritz`) that opens the settings GUI from an application menu. |
| `docs/` | The static project website (HTML/CSS plus screenshots) served via GitHub Pages; user-facing, separate from this agent-facing `superdoc/`. |

## Documentation map

Where to read about X. Every capability has its own page:

| Go here for… | Page |
| --- | --- |
| Project vocabulary (extension, scope, builder, wrapper, `%command%`…) | [meta/TERMINOLOGY.md](../meta/TERMINOLOGY.md) |
| GUI styling rules, theme tokens, do-NOT bans | [ui/STYLING-GUIDE.md](../ui/STYLING-GUIDE.md) |
| What a JSON module is and how it compiles into a launch command | [features/extension-system.md](../features/extension-system.md) |
| The four-scope inheritance chain and provenance display | [features/scoped-config.md](../features/scoped-config.md) |
| Moving a module's stored config on fork / rename; sweeping profile references on rename / delete | [features/module-config-migration.md](../features/module-config-migration.md), [features/profile-management.md](../features/profile-management.md) |
| The settings window: modes and layout, navigation, field rendering, previews, drafts (hub; index of every settings-GUI page) | [features/settings-gui.md](../features/settings-gui.md) |
| The IDE manifest editor: entry/exit, unsaved guards, widgets, identity, save, rename, fork/delete | [features/module-editor.md](../features/module-editor.md) (siblings linked from it) |
| The diagnostics band and its lints | [features/diagnostics-band.md](../features/diagnostics-band.md), [features/preview-lints.md](../features/preview-lints.md) |
| The pre-launch countdown window and the new-game wizard | [features/splash-and-new-game-wizard.md](../features/splash-and-new-game-wizard.md) |
| How ritz stays the process Steam tracks; exit codes, signals, live reload | [features/process-supervisor.md](../features/process-supervisor.md) |
| Per-launch game logs: files, retention, Open Logs, Logs tab / log view | [features/session-logs.md](../features/session-logs.md) |
| Shell hooks (PreLaunch/PostSpawn/OnGameReady/PostExit) and ScriptBuilders | [features/hooks-and-scripts.md](../features/hooks-and-scripts.md) |
| The five assembly blocks and how the argv is built | [features/launch-command-assembly.md](../features/launch-command-assembly.md) |
| The modules shipped out of the box | [features/bundled-modules.md](../features/bundled-modules.md) |
| Stateful Rust handler behind LSFG-VK | [features/runtime-backends.md](../features/runtime-backends.md) |
| Embedded assets and the first-run copy into the config dir | [features/resource-export.md](../features/resource-export.md) |
| Building, installing, updating and removing ritz (`install.sh`) | [features/installation.md](../features/installation.md) |

## Where to look for X

Task-oriented cheat-sheet for touching the code:

- **Add a new bundled module** — drop a JSON manifest under
  `resources/extensions/default/` (or `built-in/`); it's discovered by
  `crates/ritz-core/src/extension.rs:load_all` and validated by
  `crates/ritz-core/src/extension.rs:validate`. No Rust change. See
  [bundled-modules.md](../features/bundled-modules.md).
- **Add a new field type or manifest key** — extend
  `crates/ritz-core/src/schema.rs:Extension` (and `UiField`), then teach
  `crates/ritz-core/src/resolve.rs:resolve` and the GUI renderer in
  `crates/ritz-app/src/gui.rs` how to handle it.
- **Change how the launch argv is assembled** — `crates/ritz-core/src/builder.rs:build`;
  block order and the `%command%`-preservation rule live there. See
  [launch-command-assembly.md](../features/launch-command-assembly.md).
- **Change how a config field renders** — `crates/ritz-app/src/gui.rs:GuiApp::render_field`
  and `render_value_editor`. See [field-rendering.md](../features/field-rendering.md) and
  [field-value-editors.md](../features/field-value-editors.md).
- **Change the IDE manifest editor** — `crates/ritz-app/src/gui.rs:GuiApp::render_module_editor`
  (rename: `GuiApp::perform_rename`). See [module-editor.md](../features/module-editor.md).
- **Add or change a preview lint in the diagnostics band** —
  `crates/ritz-app/src/gui.rs:preview_lints`. See
  [preview-lints.md](../features/preview-lints.md) and
  [diagnostics-band.md](../features/diagnostics-band.md).
- **Change scope precedence or provenance** — `crates/ritz-core/src/resolve.rs:resolve`
  and the `Provenance` enum. See [scoped-config.md](../features/scoped-config.md).
- **Add a stateful backend** (needs a process lifecycle, not just env/args) — implement
  `crates/ritz-app/src/backends/mod.rs:Backend` and register it in `registry`. See
  [runtime-backends.md](../features/runtime-backends.md).
- **Add a lifecycle hook stage** — `crates/ritz-app/src/hooks.rs:Stage` and
  `run_stage`; fire it from `crates/ritz-app/src/supervisor.rs:run`. See
  [hooks-and-scripts.md](../features/hooks-and-scripts.md).
- **Change supervision / exit-code / signal behaviour** —
  `crates/ritz-app/src/supervisor.rs:run`. See
  [process-supervisor.md](../features/process-supervisor.md).
- **Change the `Requires` grammar** — `crates/ritz-core/src/condition.rs:parse` /
  `eval_opt`.
- **Change what Steam's `%command%` parsing derives** —
  `crates/ritz-core/src/steam.rs:SteamCommand::parse`.
- **Change colours / theme tokens** — `crates/ritz-app/src/theme.rs`; never hard-code hex
  at call sites. See [ui/STYLING-GUIDE.md](../ui/STYLING-GUIDE.md).
- **Change what is logged per launch / where logs go** — `crates/ritz-app/src/session_log.rs`,
  `crates/ritz-core/src/logs.rs`. See [session-logs.md](../features/session-logs.md).
- **Change config file locations** — `crates/ritz-core/src/config.rs:Paths`.
- **Change how ritz is built, installed or removed** — `install.sh` (only its
  per-program section; the plumbing below is ritz-get's). See
  [installation.md](../features/installation.md).
- **Change what ships embedded or how it's exported on first run** —
  `crates/ritz-app/src/resources.rs:bootstrap`. See
  [resource-export.md](../features/resource-export.md).
