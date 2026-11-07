# IDE-mode header band — the full-width module header

The full-width module header band (`ide_module_header`) above the IDE editor and preview columns: its action cluster, fixed height and the measured layout it is built on. Part of the [settings GUI](settings-gui.md); panel layout is on [ide-layout.md](ide-layout.md).

## IDE-mode header band (`ide_module_header`)

The module header — name, version, author, and the `[Fork] [Delete] [✕ Discard] [Save]`
(+ `Rename`) cluster — spans the **full width right of the nav**, above both columns.
Rendered by the free function `render_editor_header_row`; see "Header / status / body split" in [module-editor-structure.md](module-editor-structure.md) for how the state reaches it across panel closures.

*Save/Close hidden for a bundled module in IDE mode* (2026-07-19): `render_editor_header_row`
takes an `ide_mode: bool` (`true` from this band, `false` from Config mode's inline call in
`render_module_editor`) and skips Save and Close entirely when `!info.editable && ide_mode`
— leaving only `[Fork]`. Save can never be enabled on a bundled module (nothing to save —
the fields render disabled) and, in IDE mode specifically, that button is not "leave the
editor":
the `Mode::Ide` invariant (a module is always focused, `GuiApp::focused_module().is_some()`)
reopens whatever the tree has selected on the very next frame (the guard in `GuiApp::ui`
right after the draft-drop guard), so Close in IDE mode only ever discards-and-reloads the
current selection — see `GuiApp::dispatch_top_action`'s `TopAction::Close` arm. On a bundled
module there is nothing to discard, so the reload was a no-op; hiding the button removes a
control that did nothing observable. **Config mode keeps both for bundled modules,
unchanged** (though this whole call path is currently unreachable — see [module-editor.md](module-editor.md)): Save's disabled "Fork to edit" tooltip is the established way Config teaches the
fork gesture — this fix does not touch that path.

*The button is labelled **Discard** in IDE mode and **Close** in Config mode*
(2026-07-19, S5): both raise the same `TopAction::Close` and run the same
`GuiApp::dispatch_top_action` arm, including the dirty-draft confirmation — only the
wording differs, because only the meaning does. `TopAction::Close` calls
`GuiApp::discard_module`, but the `Mode::Ide` invariant reopens the tree's selected module on
the next frame, so in IDE mode it can only ever mean "throw away my edits and reload the
draft". Labelling it Close there promised an exit that structurally cannot happen.
`render_editor_header_row` picks the label from its existing `ide_mode` parameter; no
behaviour changed.

*Why full-width and not inside the editor column* (2026-07-19): the action cluster plus
the heading needs roughly 500pt of row. Inside the editor's half — `(window − 280) / 2`
— that made the **button row the thing setting the editor column's minimum usable
width**: below about a 1300pt-wide window the right-to-left cluster overflowed its
region and drew over the module name. (The editor's *field rows* were never the
constraint: `editor_control_width` floors at `MIN_CONTROL_W`, so they degrade gracefully
at any width.) Spanning the full width right of the nav roughly halves that floor and
decouples the editor column's width from the button row outright, rather than moving
the problem somewhere else.

- **`exact_height(IDE_HEADER_H)`**, where

  ```
  IDE_HEADER_H = IDE_HEADER_MARGIN.top (8)   top inset
               + IDE_HEADER_ROW_H     (27)   heading + button row (button-driven)
               + 7.0                         item_spacing.y
               + IDE_HEADER_DESC_H    (17)   one-line description slot
               + IDE_HEADER_MARGIN.bottom (11)  bottom inset
               = 70.0
  ```

  The frame's `inner_margin` is `IDE_HEADER_MARGIN`
  (`{ left: 14.0, right: 16.0, top: 8.0, bottom: 11.0 }`) — a **shared constant**, not a
  literal at the panel, because two of its four numbers are terms of the sum that sizes
  the panel. Written twice, a margin edit that failed to reach the sum would reintroduce
  the black bar below with no compile error and no test failure (verified: changing only
  the panel's copy left every test green). The test
  `ide_header_content_is_exactly_ide_header_h` renders the real two rows headlessly,
  with the real bundled font and `theme::apply`, and asserts the laid-out content plus
  those margins equals `IDE_HEADER_H` on the nose.

  *The band briefly held the status lines, and no longer does* (2026-07-19, issue #26,
  revised the same day): commit `7f6109c` hoisted the draft's status messages into this
  band as a third row, in a slot reserved for the four-line worst case, which put
  `IDE_HEADER_H` at `134.0` and the bottom margin at `12`. It was rejected on sight —
  *"It's way too large."* Only the first status line is normally present, so three of the
  four reserved rows (~42pt, a third of the band) were permanently empty. Shrinking the
  reservation to one line and letting the band grow per message was considered and
  dropped in favour of the user's own better suggestion: *"We could move it into the
  diagnostic view?"* **The status lines now live in the diagnostics band** — see [diagnostics-band.md](diagnostics-band.md) for why that surface absorbs them for free. This band is back
  to exactly the two rows and the `70.0` it had before `7f6109c`, bottom margin included
  (the `12` existed only because an 11pt `Small` status row sits 1pt closer to its slot's
  bottom edge than the 13pt description does; with the description last again, the point
  goes back).

  *Where the original 70 came from*
  (2026-07-19): the first cut was one row (`6 + 23 + 8 = 37`), then two rows at
  `6 + 23 + 7 + 16 + 8 = 60` (top/bottom inset `6`/`8`) — both read as cramped beside
  Config mode's module header. That header (`render_module_detail_header`) is **not**
  fixed-height — it is natural-sized — but its structure is: `6` space (on top of the
  enclosing `CentralPanel`'s own 8px margin — 14 total), the same button-driven heading
  row, an edit-context line, the description, `10` space, a separator. The band
  reproduces it minus the two pieces it does not own — the edit-context line (IDE Mode
  has no edit scope to name; the tree shows the selection) and the trailing separator
  (`show_separator_line` draws that) — which leaves heading row + description, now at
  the same 14px top inset as Config's fixed same-day fix (see "Header top/left symmetry" in [field-rendering.md](field-rendering.md)). The frame's *left*
  margin was raised from 8 to 14 to match, for the same top-vs-left symmetry reason,
  and the *bottom* margin was raised from 8 to 10 to match Config's `add_space(10.0)`
  gap between the description and its trailing separator — the closest analogue to
  this frame's own bottom margin.

  *Same-day black-bar fix* (2026-07-19, later the same day): the `14 + 23 + 7 + 16 + 10`
  version above turned out to have two wrong terms. The heading/button row is
  **button-driven** — `max(interact_size.y, Body galley + 2*button_padding.y)`
  (`egui::Button`'s own sizing) — and with this app's `theme.rs` numbers and the
  bundled Geist Mono font that comes out to `27.0`, not the `interact_size.y` value of
  `23.0` the original derivation assumed (the Fork button renders on every path
  through the row, so the button term always applies; confirmed with a headless
  `egui::Context` render of `secondary_button("Fork")`, which measured exactly
  `27.0`pt). The description slot was also a point short of its own text: Geist
  Mono's row height is `size * 1.3`, so a 13pt Body row measures `16.9` → `17.0`, not
  the `16.0` `IDE_HEADER_DESC_H` had. Because `exact_height` clips the panel's *fill*
  to `70.0` but egui still returns the frame's full (larger) laid-out rect and
  advances the cursor from there, the real `74.0`pt of content (using the wrong `27`
  row but still the old `16` slot) left a `70..74` strip nothing painted — the
  framebuffer clear colour showed through as a black bar under the separator hairline.
  Naming the row height `IDE_HEADER_ROW_H = 27.0` and correcting
  `IDE_HEADER_DESC_H` to `17.0` fixed the content itself, but their honest sum
  (`14 + 27 + 7 + 17 + 10 = 75`) is one point taller than the original bug, not
  shorter — so to hold `IDE_HEADER_H` at `70.0` (no reflow of the editor/preview
  columns) the frame's margins absorbed the full 5-point difference:
  `top: 14.0 → 8.0`, `bottom: 10.0 → 11.0`. The two are **deliberately unequal**, not a
  rounding accident — the visual gap a margin produces also depends on font
  ascent/cap-height above the heading and ascent below the description, and measured
  ink-to-edge distance only comes out even (top 14.61, left 14.72, bottom 14.94, within
  0.35pt) when the bottom margin is about 2.67pt more than the top. Do not "simplify"
  these back to equal numbers.

  *Why pinned rather than auto-sized:*
  the band spans half the window, so any height change reflows both columns — the hazard
  that ultimately sent the status lines to the diagnostics band rather than letting this
  band grow; and on the
  frames where `GuiApp::editor_header_info` returns `None` (a module switch, before
  `ensure_draft` catches up) an auto-sized band would collapse to nothing and snap back,
  which reads as a flicker. `None` renders an **empty band of the same height** instead.
- **The description renders as a fixed one-line second row**, full band width, under the
  name and left of nothing — the action cluster owns the right end of row *one*, so a row
  of its own can never collide with it. Painted by the free function
  `render_editor_header_description` in `theme::DIM`, matching how
  `render_module_detail_header` shows the same field in Config mode. **Its height cannot
  vary**, which `IDE_HEADER_H`'s budget depends on, and three things had to be closed off
  to say that: a module with **no** description still allocates the slot (the rect is
  reserved before the text is looked at, so walking the tree never twitches the band); a
  **long** description elides rather than wraps (`LayoutJob` with `max_rows = 1` and an
  ellipsis overflow character — this is why the text is painted from a hand-built job
  instead of `ui.label`, which would size the `Ui` from its galley); and a **narrow
  window** only moves the ellipsis, since wrapping was the only route from width to
  height. Elided text keeps the full string on hover.
- **Fill is `theme::PANEL`** — the same fill as the nav column, the editor `CentralPanel`
  and the preview panel, so the header reads as the top of one continuous surface rather
  than as a separate toolbar. (The first cut used `theme::PANEL2`, the 198px bands' fill,
  for a toolbar look; seen in place, it read as a strip bolted on top of the editor.) With
  the band and the columns beneath it now sharing a fill, `show_separator_line(true)` — the
  `theme::BORDER` hairline — is the only thing marking the edge, so it stays; a hand-drawn
  bottom border on top of it would just double the line.
- **The click is dispatched after the CentralPanel**, not at the point of the click:
  `ide_action` is hoisted out of the panel closure and fed to
  `GuiApp::dispatch_top_action` once the preview column and editor body have rendered.
  Acting on Save/Close inside the header closure would drop the draft mid-frame and leave
  everything downstream rendering a "no longer available" flash against state the header
  had already invalidated.
