# Terminology

Project-specific vocabulary. When the user uses a term defined here, use the same
meaning.

**If the user uses a non-standard term that is not defined here, ask what they mean by
it before acting on it.** Once its meaning is clear, add it to this file. Keep this
file up to date automatically: whenever the user introduces or clarifies a term, add or
amend the entry here.

**Keep every entry short: what the term is, and where to read more.** One or two
sentences, about 200 characters. Details, behaviour, option names, history and rationale
belong on the linked doc page. If that page doesn't exist and there is more to say, write
the page; don't grow the entry. When you amend an entry, trim it to this form instead of
appending. This file stays in context for the whole session.

## Terms

- **Extension / module** — a JSON file declaring one unit of launch-time functionality
  (e.g. Gamescope, LSFG-VK); the two words are interchangeable. Schema:
  `crates/ritz-core/src/schema.rs:Extension`. See `superdoc/features/extension-system.md`.

- **UI field** — one configurable control an extension exposes in the settings GUI
  (`crates/ritz-core/src/schema.rs:UiField`), grouped in the `UI` map's named sections.
  See `superdoc/features/extension-system.md`.

- **`ENV_VARS`** — the extension JSON block of env vars applied to the whole launch chain
  (wrapper + game); `GAME_ENV_VARS` reaches only the game.
  See `superdoc/features/launch-command-assembly.md`.

- **Builder** — the `Builder` array of steps (one per condition/value pair) that computes
  one `ENV_VARS`/`WRAPPERS`/`GAME_ENV_VARS`/`GAME_LAUNCH_ARGS` entry's value.
  See `superdoc/features/extension-system.md`.

- **`EnvOp` (set/append/unset)** — what one env `Builder` step does to a variable: replace,
  join (with `Separator`, default `,`), or clear (`crates/ritz-core/src/schema.rs:EnvOp`).
  See `superdoc/features/extension-system.md`.

- **`Requires` condition grammar** — the boolean gate language for fields, builder steps,
  wrappers and args: `AND`, `OR`, `!`, no parentheses, empty = true
  (`crates/ritz-core/src/condition.rs:parse`). See `superdoc/features/extension-system.md`.

- **Scope (extension default / global / profile / game)** — the four-layer precedence chain
  a variable resolves through, lowest to highest; unset means inherit from the layer below.
  See `superdoc/features/scoped-config.md`.

- **Profile** — a reusable named bundle of module settings assignable to games; on disk a
  `Preset` in `profiles/<name>.json`, optionally with a `Parent`.
  See `superdoc/features/scoped-config.md`.

- **"Global Profile" (UI label for the global scope)** — the nav/banner label for the global
  scope. A pure UI label, **not a Profile**: no `Parent`, not assignable, stored at
  `global.json`. See `superdoc/features/settings-navigation.md`.

- **Backend** — two unrelated uses: an extension's `"Backend"` key routing to a built-in
  Rust handler (`lsfg-vk`, `custom-env`, ...), and Gamescope's per-field "Backend" selector
  for gamescope's own backend. See `superdoc/features/runtime-backends.md`.

- **Wrapper vs env var vs launch arg** — the three ways a module affects the launch
  command: a command left of `%command%`, an env var (chain-wide or game-only), or an arg
  after it. See `superdoc/features/launch-command-assembly.md`.

- **Splash** — the countdown window before every launch once a game's identity is set,
  giving time to open settings (`splash_timeout_secs`).
  See `superdoc/features/splash-and-new-game-wizard.md`.

- **`%command%` (the Steam launch token)** — Steam's placeholder for the game's real launch
  command (`ritz %command%`); ritz keeps it verbatim between the env/wrapper and arg blocks.
  See `superdoc/features/launch-command-assembly.md`.

- **`RequiresDesktop` gate** — an extension-level gate limiting a module to a named
  `$XDG_CURRENT_DESKTOP`, filtered in `crates/ritz-app/src/context.rs:load_extensions`.
  See `superdoc/features/extension-system.md`.

- **IDE mode vs Config mode** — the two top-level GUI modes
  (`crates/ritz-app/src/gui.rs:Mode`): Config edits scope values; IDE is the opt-in
  (Enable IDE Mode) module-authoring workbench, never persisted. See `superdoc/features/settings-window.md`.

- **Provenance** — which scope a resolved value came from
  (`crates/ritz-core/src/resolve.rs:Provenance`); drives the GUI's inheritance colours.
  See `superdoc/features/scoped-config.md`.

- **Preset** — the code and on-disk type name (`crates/ritz-core/src/config.rs:Preset`) of a
  Profile; the same struct also stores `global.json`. See `superdoc/features/scoped-config.md`.

- **Session log** — the per-launch file `logs/<appid>/YYYY-MM-DD_HH-MM-SS.log` holding ritz's
  header, the game's output and a footer; `current*.log` symlinks mark live sessions.
  See `superdoc/features/session-logs.md`.

- **Draft** — an open, editable copy of a module manifest in IDE mode (`GuiApp::drafts`),
  kept until saved or discarded. See `superdoc/features/module-drafts.md`.
