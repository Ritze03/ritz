# Installation — building, linking and removing ritz with `install.sh`

`install.sh` at the repo root builds ritz from the clone and symlinks it into
`$HOME/.local/bin`. It follows the **ritz-get spec v1** (the script's header says
`# ritz-get-spec: 1`), so the same script serves a hand install (`./install.sh --install`)
and the `ritz-get` package manager (`ritz-get install ritz`, `ritz-get update ritz`).

## How it works

- **Two modes, one optional flag.** `--install` and `--remove`, plus `--yes` (never read
  stdin; ritz-get runs the script with stdin on `/dev/null`). Anything else prints the usage
  line and exits 2. Running as root is refused (exit 1, "do not run install.sh as root");
  the per-user symlink needs no privileges.
- **The script has two halves.** Only the *per-program section* is ritz's (`NAME`, `TARGET`,
  `ROOT_LINK`, `check_tools`, `build`, `install_files`, `remove_files`); everything under
  "ritz-get plumbing: do not edit below" comes from the spec (the script's own header says
  to edit only the per-program section). If the script and the spec disagree, the spec wins.
- **`--install` order** (`set -eu`, so any failure stops it before the next step):
  `check_tools` → `root_check` → `mkdir -p build` → `build` → `install_files` →
  `root_link` → "ritz installed", then a note if `$HOME/.local/bin` is not on `PATH`.
- **Tools are checked up front.** `check_tools` names every tool the build needs (`cargo`,
  `cc`), each with its package name per package manager (`pacman:rust` / `dnf:cargo` /
  `apt:cargo`, and `pacman:gcc` / `dnf:gcc` / `apt:gcc`). *All* of them are checked before
  anything changes; a miss prints `missing: <tool> (try: <pkg-manager:package ...>)` and
  exits 3. *Why per-manager names and no distro detection in the script:* package names
  differ across distros, and the spec leaves distro detection to ritz-get, so the script
  only lists the names it knows.
- **Atomic build output.** `build` runs `cargo build --release --locked`, copies the binary
  to `build/.ritz.new`, then `mv -f`s it over `build/ritz`. *Why:* a rename swaps the
  directory entry, so a running ritz keeps its old file (an update is safe while a game is
  running under ritz), and a failed build never reaches the `mv`, so the previous
  `build/ritz` survives. `--locked` makes the build use the committed `Cargo.lock`.
- **rustup fallback.** If `rustup` exists but `cargo --version` fails (a fresh rustup has
  no default toolchain), `build` installs the `stable` toolchain with the minimal profile,
  undoes rustup's habit of making the first toolchain the default
  (`rustup default none`, only when there was no default before), and builds with
  `RUSTUP_TOOLCHAIN=stable`. *Why:* the installer must work on a fresh rustup without
  changing the user's own toolchain setup (commit `27c236f`).
- **The link.** `install_files` runs `link "$dir/build/ritz" "$HOME/.local/bin/ritz"`
  (`ln -sfn`, creating the directory if needed). The link points *into the clone*, so
  updating is `git pull` and re-run `./install.sh --install` (idempotent: it rebuilds and
  re-links). *Why a symlink and not a copy:* nothing else has to be kept in sync after a
  rebuild. *Consequence:* moving the clone breaks the link; re-run the installer from the
  new location.
- **No root.** `ROOT_LINK=no`: the spec's optional `/usr/local/bin/ritz` link (which needs
  root once, via ritz-get) is switched off, so a hand install needs no privileges. The
  root plumbing stays in the file but returns early.
- **`--remove`** deletes `$HOME/.local/bin/ritz` only if it points into *this* clone
  (`unlink_ours`), prints "ritz removed (config and user data left alone)", and never
  touches `~/.config/ritz` or any game config.
- **Exit codes:** 1 (root, or a failed root step), 2 (usage), 3 (missing build tools), 4
  (root needed but no way to ask for it; only reachable with `ROOT_LINK=yes`).

## Using it

```sh
git clone <repo-url> && cd ritz
./install.sh --install     # first install, update and repair are the same command
./install.sh --remove      # unlink; config and user data stay
```

- **Steam must find `ritz` on its `PATH`.** The installer only prints a note when
  `$HOME/.local/bin` is missing from the installer's own `PATH`; Steam's `PATH` can differ
  (for example on Arch, `~/.local/bin` is not on the login `PATH` by default, per the README). If so, use the full path in
  the launch options: `~/.local/bin/ritz %command%` (commit `106adb6`; README quickstart).
- **`ritz.desktop`** (repo root) is a desktop entry (`Name=Ritz`, `Exec=ritz`,
  `Categories=Game;`) for opening the settings GUI from an application menu. `install.sh`
  does **not** install it today (`install_files` only creates the binary link), and
  `Exec=ritz` relies on the same `PATH` rule as Steam. It was added together with the
  ritz-get conversion (commit `7c5e9e8`); copy it to `$HOME/.local/share/applications/`
  by hand if you want the menu entry.

## Related links

- [resource-export.md](resource-export.md) — what ritz writes into `~/.config/ritz` on first
  run, which is why `--remove` can leave config alone.
- [launch-command-assembly.md](launch-command-assembly.md) — what `ritz %command%` does once
  it is on `PATH`.
- [Architecture overview](../architecture/overview.md) — module map, including `install.sh`
  and `ritz.desktop`.
