# Resource Export — embedded assets and the first-run copy to config

Ritz ships as one self-contained binary: fonts, the default/built-in extension
manifests are baked in at compile time and, for the
extensions half, copied out to the user's config directory on first run so the
rest of the app can treat them as ordinary files on disk.

## How it works

- `crates/ritz-app/src/resources.rs` embeds the whole `resources/` tree with
  `include_dir!("$CARGO_MANIFEST_DIR/../../resources")` into a `static RESOURCES: Dir`.
  Everything under `resources/` (fonts in `assets/`, manifests in `extensions/`) is part of the binary; there is no runtime dependency on the
  source tree.
- **Fonts and the logo are read straight from the embed for on-screen use.**
  `crates/ritz-app/src/resources.rs:mono_font_bytes` / `sans_font_bytes` /
  `bold_font_bytes` / `icon_font_bytes` / `logo_bytes` / `logo_1024_bytes` hand back
  `&'static [u8]` slices from `RESOURCES.get_file(...)`. `crates/ritz-app/src/fonts.rs:install`
  loads those bytes into `egui::FontDefinitions` on startup (and again, live, whenever
  `mono_ui` is toggled) — no filesystem round-trip for fonts at all.
- **The logo is the one exception that also lands on disk**, because `notify-send -i`
  needs a real file: `crates/ritz-app/src/notify.rs:icon_path` writes `logo_bytes` out
  to `<config>/ritz-icon.png` the first time a desktop notification fires (missing-only,
  so it doesn't churn), and passes that path as the notification icon. Best-effort — any
  IO error just drops the icon, the notification still goes out. *Consequence of
  missing-only:* if the bundled logo changes, the on-disk `ritz-icon.png` is not
  refreshed automatically — delete it to force a re-export on the next notification.
- **Extensions are exported to disk**, because
  `crates/ritz-core/src/extension.rs:discover` reads `.json` manifests off a real
  directory. `crates/ritz-app/src/resources.rs:bootstrap` is called once per
  process start from `crates/ritz-app/src/context.rs:AppContext::load`, before
  extensions are loaded, and copies the `extensions/` subtree from the
  embed into `paths.base` (`~/.config/ritz`, or `$RITZ_CONFIG_DIR`) — landing at
  `Paths::user_extensions` (`extensions/`) in `crates/ritz-core/src/config.rs`.
  The button label still says "Modules and Plugins" for historical reasons; there are
  no bundled plugins any more (the only one, `hypr-monctl.so`, was removed on
  2026-10-29 along with its module).
- **Discovery reads only that one exported directory.** At runtime
  `crates/ritz-app/src/context.rs:extension_dirs` returns `vec![paths.user_extensions()]`
  (or a single `$RITZ_EXTENSIONS_DIR` override, used by tests) — there's no separate
  "shipped" search path at runtime; the bundled manifests and any user drop-in placed
  in the same `extensions/` folder are discovered identically by
  `crates/ritz-core/src/extension.rs:discover`, which recurses to any depth and treats
  every `.json` file as a manifest.
- **Export is missing-only on startup, overwrite-everything only when asked.**
  `crates/ritz-app/src/resources.rs:export_dir` does the actual file-by-file copy and
  takes an `overwrite` flag: `bootstrap` calls it with `overwrite = false` (skip any
  file that already exists), `crates/ritz-app/src/resources.rs:reexport` calls it with
  `overwrite = true`. *Why export-missing-only:* the launcher must ship working
  defaults on first run, but a user who edited a shipped manifest or dropped in their
  own extension must never have it silently clobbered on the next launch — bootstrap is
  strictly additive, and only the explicit "Re-Export Modules and Plugins" action is
  allowed to overwrite.
- **Bundled files are never written in place, even on overwrite.** When a destination
  differs from the embedded contents, `export_dir` writes to a `.tmp` sibling
  (`dest.with_extension("tmp")`) then `std::fs::rename`s it over the real path, instead
  of truncating the existing file. *Why atomic writes:* this was introduced for the
  bundled `hypr-monctl.so` plugin, which Hyprland `dlopen`'d and `mmap`'d live —
  truncating and rewriting the same inode would corrupt that mapping and crash the
  compositor. The temp-file-then-rename swaps the directory entry to a fresh inode and
  leaves whatever's already mapped untouched. It is kept as the safe default for every
  exported file (nothing else needs it today), and `export_dir` also skips the write entirely when the on-disk bytes
  already match the embed, so an unchanged file is never touched at all — not even via
  the atomic path.
- **Overwriting still requires the user's explicit, confirmed consent.** Re-export is
  reachable only through `ConfirmAction::ReExportResources`, wired to the danger-styled
  "Re-Export Modules and Plugins" button (in `crates/ritz-app/src/gui.rs:GuiApp::render_general_settings_panel`) behind a confirmation modal (`crates/ritz-app/src/gui.rs:render_confirm_dialog`)
  that warns local edits will be lost. *Why gate it behind confirmation:* the same
  operation that fixes a corrupted or outdated shipped manifest is destructive to any
  user customization of that same file — there's no way to distinguish the two cases
  from the file alone, so the app asks instead of guessing.

## Using it

- **First run / every normal launch:** nothing to do — `AppContext::load` calls
  `bootstrap` automatically before extensions are loaded, so the config directory
  always has every shipped module present, without touching anything a user
  already customized.
- **Settings → Maintenance Actions** (`crates/ritz-app/src/gui.rs:GuiApp::render_general_settings_panel`)
  exposes two destructive, confirmed actions:
  - **Re-Export Modules and Plugins** — re-runs export with `overwrite = true`, restoring
    every shipped extension manifest to its bundled state, then calls
    `reload_extensions` so the running editor picks up the restored files immediately.
    Use this to recover from a manually broken shipped manifest or to pick up updated
    bundled defaults that `bootstrap` won't touch because a same-named file already
    exists.
  - **Clean Up Configs** — a related but separate maintenance action
    (`crates/ritz-app/src/gui.rs:config_cleanup`): not a resource-export operation, it
    prunes stored variable values that no longer correspond to any currently loaded
    module (e.g. after an extension update renames or removes a field), across the
    global config, every profile, and every game.

## Related links

- [Scoped Config](scoped-config.md) — the "Export on startup: missing-only, never
  overwrite" section covers the same `bootstrap`/`reexport` split from the config-layer
  side (why user overrides must never be clobbered).
- [Extension System](extension-system.md) — how the manifests this page exports get
  parsed, resolved, and built into a launch command once they're on disk.
- [Bundled Modules](bundled-modules.md) — the catalogue of shipped manifests under
  `resources/extensions/` that `bootstrap`/`reexport` copy out.
- [runtime-backends.md](runtime-backends.md) — the native Rust backends for modules
  that need a runtime handler.
