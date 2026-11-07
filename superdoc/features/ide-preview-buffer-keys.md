# IDE preview — buffer-key namespacing, `show_legend`, `read_only` and widget ids

How the IDE preview keeps its text buffers and widget ids apart from the Config-mode ones, and the `show_legend` / `read_only` parameters it passes down. Part of the [settings GUI](settings-gui.md); the column is on [ide-mode.md](ide-mode.md).

## Buffer-key namespacing (`GuiApp::buffer_scope_tag`)

`text_buffers` keys used to be `"{spec.id()}::{var}"` with **no** scope tag, and both
`multi_edit` scope-tag sites mapped the (now-deleted) `NavSel::ModuleEditor(_)` onto
`"game:{appid}"` — so
the IDE preview and Config mode's Game view computed **identical** keys for the same
module/variable, over two different resolution bases. That was inert only while the
preview never wrote; making it interactive fires it. Every `text_buffers` / `multi_edit`
key now goes through `buffer_scope_tag()`, which returns `"preview"` when
`write_target == Preview` and the old value otherwise. Sites: the `String` arm of
`render_value_editor` (insert *and* `entry`), `render_multi_string_field`,
`render_env_pair_field`, `poll_detect`, and `unset_current`. Pinned by
`buffer_scope_tag_namespaces_preview_away_from_every_real_scope` (see [Test coverage of the guards](ide-preview-scratch-layer.md#test-coverage-of-the-guards-2026-07-19-issue-16)).

The same change also fixes an `egui::Id`: the `String` arm mints
`egui::Id::new(("text_edit", &key))`, an **absolute** id that `push_id` does not
namespace and that becomes reachable the moment the preview's fields turn editable.
Folding the tag into `key` fixes the id and the buffer key in one move.

## `show_legend` is its own parameter, not `!read_only`

The scope legend and the trailing colour-hint footer used to ride on `!read_only`.
Flipping `read_only` to `false` would have **silently resurrected them**, so
`render_module_settings_body` takes a separate `show_legend: bool`. Config mode passes
`true`; the preview passes `preview_game.is_some()` — the colours describe layers that are
only actually participating once a real game is selected, so with **None** the palette
would be decorative.

## `read_only` has no live caller — kept, and pinned by a test

Both callers of `render_module_settings_body` pass `read_only: false`: Config mode always
did, and the IDE preview has been deliberately interactive since S5a. That left four
correctly-written guards completely unexercised in production. Issue #39 posed the choice
as delete-or-pin; **kept and pinned** (2026-07-19), by
`read_only_true_makes_the_body_inert`.

*Why kept:* it is **not** a redundant second copy of `WriteTarget::Preview`. That guard
controls the write's *destination* (redirect into the scratch layer); `read_only` controls
*interactivity* — greyed widgets and no write-back at all. Deleting it would remove the
only way to render this form genuinely inert, a capability with an obvious future claimant
(inspecting a bundled, un-forkable module), and the deletion is wide and delicate: the flag
reaches eight functions plus `scope_checkbox`, through the most intricate rendering code in
`gui.rs`, for zero runtime benefit. S5a deliberately *split* it from `editable` (see the
section above) so the two could not be confused; unpicking that trades a real risk for a
tidiness gain.

*How it is pinned without synthesising input:* the fixture stores a `multi_string` value
containing a blank entry (`["a", ""]`). The list renderer filters blanks out and persists
the difference (`if !read_only && cleaned != stored`), so that value is rewritten on the
first frame **unprompted** — the one guarded path reachable with no input events at all,
which avoids the brittle coordinate arithmetic a synthetic click would need. The test
asserts the body reports no change, that all three config stores are byte-identical, and
that `multi_edit` / `text_buffers` were neither seeded nor consumed (read-only *clones* its
working copy instead of taking and re-inserting it). A companion control test,
`read_only_false_does_rewrite_the_stored_list`, proves the fixture actually reaches the
write — without it, an inertness test whose fixture never triggers a write would pass
vacuously. Both were verified non-vacuous by removing the `!read_only` guard and watching
the inertness test fail.

## Widget ids

`ui.push_id("ide_preview", ..)` wraps the entire body. It must wrap the whole body, not
just the combo: the multi_string and env-pair renderers auto-id their `TextEdit`s,
`+ Add` buttons and `icon_button`s too. This is the only `push_id` in `gui.rs`; S4
replaces the per-widget salts properly. Note that in IDE mode
`render_module_settings_body` runs **once per frame** — the editor column renders
`render_module_editor` (the manifest editor), not a second settings body — so `push_id`
guards against Config-mode id reuse and future S4 layouts, not a same-frame collision.
The one id that `push_id` cannot cover is the absolute `("text_edit", key)`, handled by
`buffer_scope_tag` above.

If the module resolves to no `ExtResolution`, the column renders an **explicit notice**
rather than staying blank — a blank column reads as "this module has no settings", which
is a very different (and wrong) message.
