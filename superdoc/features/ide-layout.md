# IDE-mode layout — module tree | manifest editor | interactive preview

How `Mode::Ide` lays out its panels, and what it drops or skips compared with `Mode::Config`. Part of the [settings GUI](settings-gui.md); the full-width header band has its own page, [ide-module-header.md](ide-module-header.md).

## Layout: `Mode::Ide` — module tree | manifest editor | interactive preview

```
┌─────────────────── titlebar (render_title_bar) ───────────────────┐
├────────────────┬──────────────────────────────────────────────────┤
│ ┌────────────┐ │ ide_module_header — name v… by …                 │
│ │Prof·IDE·Set│ │   [Rename][Fork][Del][Close][Save]               │
│ └────────────┘ │   description, one line, elided…                 │
│                ├────────────────────────┬─────────────────────────┤
│                │  manifest editor       │  PREVIEW (interactive)  │
│ ⚠ errors banner│  (render_module_       │  (render_module_settings│
│ [module tree,  │   editor, full-width)  │   _body → preview_cfg)  │
│  all_specs]    │←──── exactly half ────→│←──── exactly half ─────→│
├────────────────┼────────────────────────┼─────────────────────────┤
│ Group by Author│  ide_editor_band       │  ide_launch_band        │
│ Preview against│  (BOTTOM_BAND_H,       │  (launch command,       │
│ [ None      ▾ ]│   DIAGNOSTICS)         │   nested in the preview)│
│ [+ New Module ]│                        │                         │
│ [Open Folder →]│                        │                         │
│  extensions/   │                        │                         │
└────────────────┴────────────────────────┴─────────────────────────┘
```

**Panel declaration order is load-bearing** — egui hands each panel the rect left over
by the panels declared before it (both `SidePanel::show` and `TopBottomPanel::show`
start from `ctx.available_rect()`), so `GuiApp::ui` declares, in this order: titlebar →
`SidePanel::left("nav")` → `TopBottomPanel::top("ide_module_header")` →
`SidePanel::right("ide_preview_split")` → `TopBottomPanel::bottom("ide_editor_band")` →
`CentralPanel`. Two slots in that order carry weight:

- Declaring the **right panel before the bottom band** is what makes `ide_editor_band`
  span only the editor column instead of the whole window.
- Declaring the **header after the nav but before the right panel** is what makes it
  start at the nav's right edge (not the window's) *and* span the editor **and** preview
  columns (not just the editor's half). Moving it after `render_ide_preview_panel` would
  silently shrink it back to the editor column — no compile error, just the old layout.

## Panels dropped, skipped and added in IDE mode

- **Config mode is untouched** — the whole band is inside `if self.mode == Mode::Ide`, and
  `render_module_editor(.., header_inline = true)` keeps drawing the header inline there.

- The `ext_list` column is **dropped entirely** in IDE mode (its tree moves into the nav
  column); a second copy would be redundant and would eat the width the editor/preview
  split needs.
- The full-width `preview` footer is **skipped entirely**, not emptied. *Why:* a
  zero-content bottom panel still reserves height across the full window width, which
  would stack a dead strip under the editor column on top of `ide_editor_band`.
- `ide_editor_band` is the **diagnostics band** (`crate::gui::render_ide_diagnostics_band`)
  — declared but empty until 2026-07-19, when the env-overwrite lint moved into it from
  the launch band, joined later the same day by the open draft's status lines (issue #26).
  Its `exact_height(BOTTOM_BAND_H)` matches the nav footer band so the two bottom
  edges align, and it stays `exact_height` however much it ends up showing: a
  variable-height band here would reflow the editor column above it every time the warning
  count changed. That fixed height plus the scroll area inside it is exactly why the status
  lines could move in — however many appear as you type, the band does not move a pixel.
  See [diagnostics-band.md](diagnostics-band.md).
- `ide_preview_split` is **`resizable(false)` with an `exact_width` of exactly half** of
  everything right of the fixed `NAV_W` (280px) nav column:
  `((ctx.screen_rect().width() - NAV_W) * 0.5).max(0.0)`, recomputed every frame so the
  halves track a window resize instead of holding a width captured at first paint.

  *Why static and not a clamped drag range* (2026-07-19): the splitter could be dragged
  far enough left that the preview slid **behind** the nav column and disappeared.
  Clamping would have papered over that; removing the handle removes the failure mode
  outright, and a static half-and-half is what was asked for. The `PREVIEW_MIN_W` /
  `EDITOR_MIN_W` / `width_range` / `default_width` machinery existed only to bound that
  drag and was deleted rather than left inert — half a window clears either column's
  usability floor (preview 400px, editor 340px) on any display this app is usable on.

  *It is half to within one pixel, not exactly half:* `SidePanel` paints its separator
  line out of the space **outside** `exact_width`, so the editor's central panel ends up
  ~1px narrower. Compensating would make the columns provably unequal the other way; a
  1px asymmetry from a hairline is the smaller lie.
- The panel id is `ide_preview_split` rather than `ide_preview` for a reason that is now
  **historical**: `default_width` only applied the first time egui saw a panel id, and
  eframe persists egui memory, so the rename was needed to retire a stale stored width.
  `exact_width` + `resizable(false)` ignores stored width entirely, so the hazard is
  gone; the id stays only because renaming again would be pure churn. The
  `push_id("ide_preview")` widget namespace inside the panel is unrelated and unchanged.
- The editor column renders at `body_max_width(ui, full_width = true)`: the 743px clamp
  exists for Config mode's wider unsplit central panel and would only add a dead gutter
  here.
