# Category tab bar — Profiles / Logs / IDE Mode / Settings

The tab bar in the middle of the title bar (`GuiApp::render_title_bar` / `GuiApp::render_tab_bar`): the tabs, what each owns, how the bar is placed, and the locking and ordering rules around them. Part of the [settings GUI](settings-gui.md); the rest of the window is on [settings-window.md](settings-window.md) and [settings-navigation.md](settings-navigation.md). (The file keeps its old name from when the bar was the nav column's header.)

## Where it lives and how it is placed

**Location** (2026-11-28): the middle of the title bar, between the left group (logo,
wordmark, breadcrumb chip) and the right group (launch mode's Launch Game / Cancel Launch).
It used to be the header box of the left nav column (`render_nav_category_box`, with its own
`nav_header` panel); both are gone — nothing else lived in that header, so the nav tree now
starts at the top of the column. *Why moved:* the tabs switch the whole window, and the new
**Logs** tab replaces the whole window, so a nav-column control no longer matched what they
do; the title bar's middle was empty.

The group is a rounded `PANEL2` box with a `BORDER` stroke (`TAB_BAR_PAD` = 5px inside,
stroke included) around the tabs, painted by hand in `render_title_bar` (an `egui::Frame`
would not centre vertically in the bar). It groups the tabs as one control.

**Width.** Every tab is `TAB_W` = 80px wide with `TAB_GAP` = 4px between (`tab_group_width`):
3 tabs (IDE Mode off) = 3×80 + 2×4 + 10 = **258px**, 4 tabs = 4×80 + 3×4 + 10 = **342px**.
Fixed, so the active tab never reflows the group. 80px is measured for the worst case,
`mono_ui` (Geist Mono, 0.6em per glyph): at `TAB_TEXT_SIZE` = 11px a glyph + gap + 8 characters
is about 6.6 + 7 + 53 = 67px, "Logs (12)" (9 characters) about 73px; 100 or more running
sessions (10 characters, about 80px) would sit tight. 11px is the existing `TextStyle::Small`
step. *Why not icon-only with tooltips:* a tooltip is not discoverable, and top-level
navigation is exactly where a first-time reader should not have to hover.

**Placement** (`gui.rs:tab_group_x`, pure, unit-tested): the group is centred on the
*window's* horizontal centre line when it fits between the left and right groups; otherwise
it is shifted just enough. The **breadcrumb chip is what gives way first**: its text cap
(`breadcrumb_chip`'s `max_text_w`) is whatever is left between the chip's start and the tab
group, down to 0 (elided with `…`, full text in a tooltip), up to `BREADCRUMB_MAX_TEXT_W`.
The group only shifts right when the chip would drop below `CHIP_MIN_TEXT_W` (60px). The
limit from the right group wins over the left one, so the tabs never cover Launch/Cancel.
Order in `render_title_bar`: right group first (its left edge is the right limit), then the
left group up to the chip, then `tab_group_x`, then the chip with its cap, then the tabs.
*Why chip-first and not shift-first:* the chip text changes with the selection ("Settings" vs
a game name); if the tabs moved to make room for it they would jump on every click.

*Fit at the 940px minimum window width, launch mode* (estimates; layout unverified in a
running window): left group before the chip ≈ 187px; right group ≈ 18 margin + Launch Game
≈ 125 + 8 + Cancel Launch ≈ 120 ≈ 270px (starts ≈ 670). Four tabs centred: 470 ± 171 =
299…641, inside both limits, so the chip gets 299 − 12 − 187 ≈ 100px, i.e. ≈ 76px of text.
Wider windows give it more (about 240px of text at 1280).

## Tabs

Order: **Profiles**, **Logs**, **IDE Mode** (only with the *Enable IDE Mode* general
setting), **Settings**. Profiles is first because it is the startup destination.

- **Active state is derived, never cached.** `GuiApp::render_tab_bar` computes it every frame:
  **Logs** is active iff `GuiApp::monitor.is_some()`, and then **no other tab is drawn active**;
  otherwise `GuiApp::category_active(cat)` reads `mode` and `nav_sel`. Any code path that moves
  them is followed by the bar automatically. `GuiApp::new` starts in `Mode::Config` /
  `NavSel::Game(appid)`, so the app lands on **Profiles**.
- **Clicks** come back from `render_title_bar` as a `TabClick` (`Logs` or
  `Category(NavCategory)`) and are applied right after by `GuiApp::handle_tab_click`.
- **Logs** opens the [log view](session-logs.md) (the full-window early-return path in
  `GuiApp::ui`) and does nothing else: no nav, mode or draft change, no unsaved-work guard
  (it replaces the view, it drops nothing). The label shows the live count, `Logs (2)`, plain
  `Logs` when nothing runs. Glyph `\u{f15c}` (Font Awesome "file text", a document with
  lines; checked present in the bundled Nerd Font), accent `theme::ACCENT`.
- **A category tab while the log view is open** closes the view, then: if that category is
  already the one underneath, that is all; otherwise it performs its normal action through
  the guard below. Escape also closes the view.
- **The guard.** The tabs are the one route out of an open module editor that nothing else
  gates (the Config-mode trees lock while a draft is open; Close prompts). `handle_tab_click`
  raises `ConfirmAction::DiscardEdits { then: DiscardThen::Nav(cat) }` when
  `nav_category_drops_draft` says the click would drop the *focused* draft's unsaved work
  (issue #35: not "anything anywhere is unsaved"), else calls `select_nav_category(cat)`.

Each category owns what the nav list shows:

| Tab | Nav list |
| --- | --- |
| Settings | **empty** — the page renders in the central panel |
| IDE Mode | all modules (`render_ide_module_tree` over `all_specs`) |
| Profiles | Global Profile · Profiles ▸ · Games ▸ |
| Logs | (the whole window is the log view) |

*Why Settings shows an empty list:* the tree lists config **scopes**, and General Settings is
not one — it edits app-wide preferences.

- *Profiles* from IDE mode drops the one focused draft (clean or already-confirmed-dirty — see
  `nav_category_drops_draft`) and clears focus; `nav_sel` needs no restoring (S4b). Coming from
  **General Settings** it lands on the ambient game (`NavSel::Game(appid)`) — leaving `nav_sel`
  on `GeneralSettings` would make the bar snap straight back and the click look dead.
- *IDE Mode* focuses `all_specs[ide_selected]` (`GuiApp::focus_module`), establishing the
  `focused_module().is_some()` invariant IDE mode's columns rely on, and re-runs
  `GuiApp::refresh_games` for the preview column's game selector. `select_nav_category(Ide)` is
  a no-op while the setting is off (see [ide-mode.md](ide-mode.md)).

  **The mode switch is deliberately *not* gated on a non-empty `all_specs`** (2026-07-19,
  issue #4). With no modules on disk IDE mode comes up with nothing focused — but that is the one
  state from which the nav footer's **+ New Module** button is the only route to authoring a
  first module. Refusing entry would turn a bare screen into a dead end; instead
  `crate::gui::empty_central_message` picks per-mode copy.

  *`refresh_games` on mode entry only is sufficient* (2026-07-19, issue #7): the game set can be
  changed only from Config-mode controls, so re-entry — which refreshes — is unavoidable between
  any edit and the next look at the selector; `Ctrl+R` covers files changed on disk.

## Tab rendering and colour

`crate::gui::nav_category_tab`: a glyph + label built as a `LayoutJob` and hand-painted into a
cell of exactly `tab_w` points. *Why not `full_selectable`:* it is `top_down_justified`, i.e.
deliberately full-width, and its plain selection fill reads in a horizontal strip as "one cell
is slightly lighter" rather than "this is the open tab".

**Each tab owns its colour**, applied only while it is active: **Profiles** `COL_PROFILE` (the
green of the Profile scope in the settings tree), **Logs** and **IDE Mode** `ACCENT` (both are
tools; blue is what the chrome treats as live), **Settings** `theme::DIM` (deliberately *not*
`COL_DEFAULT`, which already means "no override anywhere" in the scope palette).

**Selected state layers two cues** derived from the accent: fill + border from
`theme::selection_tint(accent)` (the ~16%/~42% alpha formula `SEL`/`SELBD` are hand-expanded
from; pinned by a unit test), on **all four corners** at `CornerRadius::same(8)` per
[STYLING-GUIDE.md](../ui/STYLING-GUIDE.md); and ink — glyph in the accent, label `TEXT`.
Unselected is identical for all tabs (transparent, `HOV` wash on hover, glyph `FAINT`, label
`DIM`), so exactly one tab reads as live. *Why colour and not a bold weight:* the bold family is
reserved for the logo wordmark, and a weight switch would reflow the label inside a fixed-width
cell. *Why no underline* (2026-07-19): it read as a flat outline bar and fought the uniform
rounding.

Glyphs: `\u{f4ff}` (person, Profiles), `\u{f15c}` (Logs), `theme::ICON_EDIT` = `\u{f044}`
(pencil, IDE Mode — the same pencil the module detail header uses for Edit, since both mean
"author this thing"; it replaced `\u{eef4}`, whose ink is too fine at this size) and `\u{f013}`
(cog, Settings). All resolve from `resources/assets/GeistMonoNerdFont-Regular.otf` via the
`Proportional` family's icon fallback, through a plain `LayoutJob`, **not** `IconCenterCache`
(which corrects ink for a square `icon_button`).
