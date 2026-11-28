# Manifest editor — unsaved-edits guards (leaving and closing)

What the manifest editor does when you try to leave it, or close the window, with unsaved edits. Part of [module-editor.md](module-editor.md) and the [settings GUI](settings-gui.md).

- **Leaving the editor with unsaved edits always asks first** (2026-07-19) — the three
  **category tabs** (Profiles / IDE Mode / Settings, in the title bar) sit *above* both locked trees and
  used to switch instantly, so clicking Profiles or Settings from a dirty editor let the
  frame-start nav-away guard destroy the draft without a word. That was silent data loss,
  and it is now gated: `GuiApp::handle_tab_click` raises
  `ConfirmAction::DiscardEdits { then: DiscardThen::Nav(cat) }` instead of applying the
  click. Confirm discards the draft **and completes the switch**; Cancel leaves the editor
  and the draft exactly as they were.
  - **The prompt names exactly what it destroys, and destroys no more than the
    destination requires** (2026-07-19, issue #35). Originally the dialog listed
    `GuiApp::unsaved_module_names` (*every* unsaved draft) while
    `GuiApp::apply_discard_edits` ran `drafts.clear()` (*every* draft, unsaved or not) —
    two different sets, neither of which matched what any destination actually needed.
    Three things changed, and they are one principle applied three times:
    - `DiscardThen::Nav(cat)` **no longer clears the map**. It calls
      `GuiApp::select_nav_category(cat)` and lets the destination drop what it drops, so
      the confirmed path and the plain (nothing-unsaved) path are the same code and
      cannot drift.
    - **`NavCategory::GeneralSettings` no longer prompts at all.** `select_nav_category`
      keeps every draft there and only clears `focused_module` — so the old prompt was
      offering a "yes" that `drafts.clear()` then made expensive. *Why this is the whole
      bug in miniature:* the confirmation created a loss the destination never required,
      and Cancel was the only non-destructive answer. A destination that costs nothing
      must not ask a question.
    - **`NavCategory::GamesProfiles` asks about, and destroys, the focused draft only.**
      Its destination calls `GuiApp::close_focused_draft` — one draft — so
      `nav_category_drops_draft` now takes `GuiApp::focused_draft_unsaved` instead of
      `!unsaved_drafts.is_empty()`. A background draft the click would never touch is no
      longer a reason to prompt.

    The dialog's list comes from `GuiApp::discard_names(then)`, keyed on the
    destination, not from `unsaved_module_names`: focused-draft-only for `CloseEditor`
    and `Nav(GamesProfiles)`, empty for the two destinations that drop nothing, every
    unsaved draft for `ExitApp`. *Why `ExitApp` still clears the whole map while naming
    only the unsaved ones:* a clean, unstaged draft is byte-identical to its manifest and
    is rebuilt by reopening the module, so dropping it destroys nothing a user could
    notice — naming it would pad the prompt with modules that are not at risk. The
    map-clear is a cache eviction for those entries and a real loss only for the ones
    listed.
  - *Why the destination is a payload on the existing variant* rather than three
    variants: all three cases render the identical dialog and differ only in what runs
    after Confirm. `DiscardThen::CloseEditor` is the editor's own Close button (Close
    doubling as Discard), which drops the focused draft via `discard_module` and clears
    focus — there is no separate "remembered view" to land on any more (S4b); in IDE mode
    the reopen invariant picks the tree's current selection up again the next frame.
    `DiscardThen::ExitApp` is the whole window closing — see "Closing the window" below.
  - **Only when there is unsaved work.** A clean draft is byte-identical to disk *and* has
    no staged rename, so dropping it loses nothing and prompting on every tab click would
    be pure noise. The gate is `ModuleDraft::has_unsaved_work`, not `dirty()` — see [unsaved-vs-dirty.md](unsaved-vs-dirty.md). The pure predicate
    `nav_category_drops_draft` decides *which* clicks even qualify: **Profiles** does
    (it drops the focused draft), while **General Settings** and **IDE Mode** never do —
    since S4a made `drafts` a keyed map, switching modules inside IDE mode destroys
    nothing, and General Settings keeps every draft too, so a prompt on either would be
    pure noise. (Pre-#35 both config destinations prompted on `any_unsaved`; see "The
    prompt names exactly what it destroys" above.)
  - The prompt **names the modules at risk** — "These modules have unsaved changes:
    Author::Name." — from `GuiApp::discard_names`, which returns a list even though
    S3b only ever holds one draft, so multi-draft (S4) grows the list without rewording
    the dialog. Names come from the on-disk identity (`ext.meta`), not the staged rename
    buffers: a half-typed rename is not what the user recognises the module by.
  - Confirm runs `GuiApp::apply_discard_edits`, a method (not an inline match arm) *so it
    can be tested* — inline in `render_confirm_dialog` it is only reachable through a
    live egui frame.
  - **Still unguarded, by design:** switching modules *within* the IDE tree replaces a
    dirty draft silently. That tree is deliberately not lockable (see "Locked trees while editing" in [module-editor.md](module-editor.md)) and per-row
    dirty markers are the S4 answer; likewise Fork/Create from a dirty draft drops it.
- **Closing the window with unsaved edits asks the same question** (2026-07-19, issue
  #33) — closing the settings window used to drop every open draft in silence. It now
  raises **the same `ConfirmAction::DiscardEdits` dialog** the Profiles-tab switch does:
  same title, same "These modules have unsaved changes: …" list, same buttons, carrying
  `DiscardThen::ExitApp(outcome)`. *Why the same dialog and not a bespoke "quit anyway?"
  prompt:* the user asked for exactly that — "when I close, it shows the same discard
  dialogue that I get when I would switch to profiles" — and a second prompt would be a
  second thing to keep in step with the first.
  - **Both close entry points are guarded**, which is the whole point. There are exactly
    two in `gui.rs`:
    1. the **OS close** — X button, Alt+F4, window-manager close — intercepted by
       `GuiApp::handle_close_request`, which reads `close_requested()` near the top of
       `GuiApp::ui` (right after the frame's `refresh_unsaved_drafts`, before any panel
       renders) and answers with `egui::ViewportCommand::CancelClose`;
    2. the launch-mode title-bar **"Launch Game" / "Cancel Launch"** buttons, which now
       call `GuiApp::request_app_close` instead of sending `Close` themselves.

    *Why (2) matters as much as (1):* it is the more frequently clicked path, and this
    codebase already had three bypasses of exactly this shape (Ctrl+S around the Save
    button's guard, Ctrl+E around its button, Ctrl+R around the modal). So the file now
    has **one** `ViewportCommand::Close` send site — the tail of `GuiApp::ui`, driven by
    the `GuiApp::pending_close` flag. Everything that wants the window shut sets that
    flag; there is no second door to leave unguarded. (`splash.rs` has its own two
    `Close` sends; the splash holds no drafts and is a separate window.)
  - **The gate is `has_unsaved_work()`, never `dirty()`** — the pure predicate
    `close_needs_confirm(any_unsaved, already_approved)` reads the same frame-cached
    `unsaved_drafts` set the tab guard does. A staged-but-uncommitted rename is unsaved
    work and `apply_discard_edits` destroys it along with the draft; asking `dirty()`
    here would reintroduce issue #34's blind spot on the *one* path where the loss is
    permanent, because the process exits straight afterwards. **No unsaved work → the
    window closes on one click**, no dialog: the common case must not pay for the guard.
  - **The close genuinely happens after Confirm.** `CancelClose` makes eframe skip
    setting its internal `close` flag, so nothing closes the window afterwards unless it
    is asked again — and `ViewportCommand::Close` only arrives back as `close_requested()`
    on the *following* frame. Confirm therefore sets `pending_close`, whose two jobs are
    (a) making the tail of `ui()` re-send `Close` and (b) making `close_needs_confirm`
    wave that re-issued close through, so the guard doesn't cancel its own approved close
    forever.
  - **Launch mode still launches.** The outcome (`EditOutcome::Continue` / `Cancel`) is
    carried *in* `DiscardThen::ExitApp` and applied only when Confirm runs — not when the
    button is clicked. *Why:* a user who clicks "Launch Game", sees the prompt and cancels
    must not be left with `outcome` silently flipped to `Continue`, or the next plain
    X-close would launch the game instead of honouring their "Editor closing action"
    setting. *Why Launch is guarded at all, given the issue is about closing:* launching
    **is** closing — the window goes away and the drafts go with it, so the loss is
    identical. Auto-saving drafts on launch was rejected instead: Save has its own gate
    (validation, name collisions, the pending-rename prompt), and writing a half-valid
    manifest unasked at launch time is worse than one question.
  - **Re-entrancy: an existing dialog wins.** If a close is requested while any
    `ConfirmAction` is already on screen, the close is cancelled and the pending dialog is
    left untouched rather than overwritten. *Why:* clobbering a half-made decision (say a
    pending "Delete Module") would silently cancel something the user had already chosen,
    and the modal backdrop means only one question can be answered at a time anyway.
    Pressing Alt+F4 again after answering works.
  - **What is not covered by tests:** the viewport round-trip itself. `close_requested()`
    / `CancelClose` / `Close` exist only inside a live eframe event loop, which needs a
    window server. The tests cover the *decision* — `close_needs_confirm`, the prompt
    `request_app_close` raises (including for a rename-only draft), what
    `apply_discard_edits(ExitApp)` does to drafts/outcome/`pending_close`, Cancel leaving
    the app usable, and the re-entrancy rule.
  - **The whole guard is dead code under Hyprland/wlroots** (issue #40). The chain above
    starts at `ctx.input(|i| i.viewport().close_requested())`, and on this compositor that
    flag never becomes true — the xdg `close` request never reaches the app, verified with
    a probe and reproduced in a minimal eframe app. Everything downstream is therefore
    correct and unreachable there; on X11 and on compositors that do send the request it
    works as documented.

    *Why the 0.29 → 0.33 eframe upgrade did not fix it* (2026-07-20): it cannot, and this
    was checked rather than assumed. `WindowEvent::CloseRequested` originates in winit's
    wayland backend, and **eframe 0.29.1 and 0.33.3 resolve to the identical winit
    0.30.13** — the windowing layer is not merely similar but the same code. `egui-winit`'s
    translation of that event into the `close_requested()` flag is also character-identical
    between the two versions. eframe 0.33 *does* carry a "Properly end winit event loop"
    change (`EventResult::CloseRequested` now destroys windows while the loop is still
    running, `eframe/src/native/run.rs`), but that governs the **shutdown sequence after a
    close is already decided** — it may cure a window lingering after
    `ViewportCommand::Close`, and does nothing for a close request that never arrives.
    **Do not re-attempt this by bumping egui again**; the fix has to come from winit or the
    compositor, or from a non-xdg close path.
