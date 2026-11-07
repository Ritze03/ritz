# Module list and module tree — `cur_specs` and `ext_list`

Which modules each screen lists (`cur_specs`) and how the module tree (`render_ext_tree`) renders them. Part of the [settings GUI](settings-gui.md).

## Which modules a screen lists (`cur_specs`)

`cur_specs` (+ the index-aligned `cur_dirs` / `cur_is_folder_ext`) is the module set the
**currently showing screen** lists, rebuilt by `GuiApp::rebuild_cur_specs` from
`all_specs`. The filter it applies comes from `GuiApp::cur_specs_filter`:

| Screen | Filter |
| --- | --- |
| Game (`NavSel::Game`), manifest editor, General Settings | `Extension::applies_to(appid)` — the ambient game |
| **Global Profile** (`NavSel::GlobalSettings`), **Profile** (`NavSel::Profile`) | none — every loaded module |

*Why the Global Profile and Profile screens take no filter* (2026-07-19): those scopes
apply **across** games. Filtering them by whichever game happened to be selected last is
meaningless — the ambient game is not what the screen is configuring — and it *hid*
modules the user has to be able to set a global/profile value for. Before this, the
filter was applied unconditionally because `rebuild_cur_specs` only ever ran from
`switch_game`.

Mechanics worth knowing:

- **When it rebuilds** — `GuiApp::ui` compares the stored `cur_specs_filter` against
  `cur_specs_filter()` once per frame and rebuilds on a change, so a screen switch costs
  exactly one rebuild. `switch_game` / `reload_extensions` still rebuild eagerly (they
  change the underlying data, not just the filter). *Why the check lives in the frame
  loop* rather than beside each assignment: `nav_sel` moves from a dozen call sites, and
  the next one added would forget it.
- **Selection safety** — `selected_ext` is a raw *index* into `cur_specs`, so a list that
  changes length would otherwise re-point it at a different module. `rebuild_cur_specs`
  re-finds the previously selected module by `Extension::id()` and only falls back to
  index 0 when it is genuinely absent from the new list.
- **This only ever widens the list.** `RequiresDesktop`-gated modules are dropped much
  earlier — at load time in `crate::context::load_extensions`, shared by
  `AppContext::load` and the GUI hot-reload — so they never reach `all_specs` and
  dropping the `AppIds` filter cannot resurrect them.
- **The launch preview keeps the game filter regardless** — `GuiApp::game_specs()` is
  `all_specs` filtered by the ambient `appid` on *every* screen, and it (not `cur_specs`)
  is what the launch-command preview and `ide_specs` assemble from. *Why:* a launch
  command is by definition for one concrete game, so assembling it from modules that can
  never apply to that game would print a command that will never be run. The two lists
  are equal everywhere except the Global Profile / Profile screens.

## Module tree (`ext_list` panel)

`crate::gui::GuiApp::render_ext_tree` renders `cur_specs` (the modules the current
screen lists — see [Which modules a screen lists](#which-modules-a-screen-lists-cur_specs)) either **grouped by Author** (`group_by_author: true`, the default —
a flat `CollapsingHeader` per author) or **grouped by folder** (mirrors the nested
`extensions/` directory layout on disk via `crates/ritz-app/src/gui.rs:TreeNode`, a
simple trie built from each spec's `rel_dir`). *Why folder mode collapses single-leaf
folders* (`crates/ritz-app/src/gui.rs:render_node`): a folder that only contains its own
extension's manifest (a "folder extension", `is_folder_ext`) would otherwise show a
redundant header wrapping a single row.

Extensions whose manifest declares a `backend` (custom-env, custom-args,
lsfg-vk — see [bundled-modules.md](bundled-modules.md)) are pulled out of both grouping
modes and shown under a trailing **Built-In** header.

Each row (`crates/ritz-app/src/gui.rs:leaf`) can carry up to a few small icons showing
where the module's value comes from — global inheritance, profile-chain inheritance
(color/number/arrows-only, per `InheritanceDisplayMode`), and a pencil for "edited at
this scope" — computed per extension per frame in `render_ext_tree`'s `icon_lists`
closure. A field only counts as "configured" if its variable is still declared by the
loaded schema *and* its `Requires` gate currently evaluates visible
(`field_visible`) — a stored value behind a closed gate, or for a since-removed
variable, doesn't light up the icon.

**Shadowed layers get no badge (2026-09-22).** A lower layer only earns its
inheritance icon for variables that actually survive to the effective config: if
*every* variable it sets for that module is also present in a higher layer, it
contributes nothing and is skipped. *Why "present" and not "different":* the storage
convention (`crates/ritz-core/src/config.rs` module doc) is that a key present at a
scope — **including a `null`, which means "explicitly disabled"** — is an override, so
presence is exactly the shadowing test. Before this, a profile setting one option kept
showing its inheritance arrow/number after the game overrode that same option, which
read as "something is still coming from the profile" when nothing was.
