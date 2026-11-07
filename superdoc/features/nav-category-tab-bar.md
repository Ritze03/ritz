# Navigation category tab bar — Profiles / IDE Mode / Settings

The header of the navigation panel (`render_nav_category_box`): the category tabs, what each owns, and the locking and ordering rules around them. Part of the [settings GUI](settings-gui.md); the rest of the panel is on [settings-navigation.md](settings-navigation.md).

- **Header — the category tab bar** (`GuiApp::render_nav_category_box`): a bordered
  frame (the `editor_card` border idiom, rebuilt locally — `editor_card` itself is
  specialised for the manifest editor) holding three tabs **side by side in one
  horizontal row**: **Profiles**, **IDE Mode**, **Settings**, in that left-to-right
  order (2026-07-19 — was **Settings**, **IDE Mode**, **Profiles**; reordered so
  **Profiles**, the app's startup destination, sits first). It replaced the old single
  `header_label("Profiles / Games")`. *Why a box and not two top-level categories:* it
  is the cheapest change that splits the old "Profiles / Games" destination in two — the
  nav's existing "fixed header box above a scrolling tree" shape is reused verbatim and
  only the body's data source swaps. Clicks are collected as a `NavCategory` and applied
  after the render closure by `GuiApp::select_nav_category` (the closure already holds
  `&mut self`).

  *Why a horizontal tab strip and not the original stacked rows* (2026-07-19): three
  full-width rows plus an uppercase `GENERAL` caption spent four lines of vertical space
  on navigation that the module tree needs, and read as a list of *items* rather than as
  a mode switch. One row of tabs is the conventional shape for "pick one of N views" and
  costs one line. The caption was removed with it — the tabs label themselves — and the
  labels shortened (`General Settings` → **Settings**, `Games / Profiles` →
  **Profiles**). The border stays; it is what still groups the three as one control.

  **The bar is the *only* control for these three destinations, and it is always
  truthful.** `is_ide` / `is_general` / `is_games` are recomputed from `mode` and
  `nav_sel` on every frame — there is no cached "current category" that could drift, so
  any other code path that moves `nav_sel` (Close, the IDE tree, the exit interlock) is
  followed by the box automatically. *Why the reorder above didn't need a matching
  change to the startup default:* which tab reads as selected is derived from state
  (`mode`/`nav_sel`), never from draw order — `GuiApp::new` starts in
  `Mode::Config` / `NavSel::Game(appid)`, which makes `is_games` true regardless of
  where the Profiles tab sits in the row, so the app still lands on **Profiles** at
  startup.

  Each category owns what the list below it shows:

  | Tab | List below the bar |
  | --- | --- |
  | Settings | **empty** — the page renders in the central panel |
  | IDE Mode | all modules (`render_ide_module_tree` over `all_specs`) |
  | Profiles | Global Profile · Profiles ▸ · Games ▸ |

  *Why Settings shows an empty list:* the tree lists config **scopes**, and
  General Settings is not one — it edits app-wide preferences. Drawing the scope tree
  under it would offer a selection the right-hand panel isn't showing.
  - *Profiles* from IDE mode drops the one focused draft (clean or already-confirmed-dirty
    — see `nav_category_drops_draft`) and clears focus; `nav_sel` needs no restoring (S4b),
    since focusing a module never moved it away from a real config scope in the first place.
    Coming from **General Settings** it lands on the ambient game (`NavSel::Game(appid)`) —
    leaving `nav_sel` on `GeneralSettings` would make the box snap straight back to that
    category and the click look dead.
  - *IDE Mode* focuses `all_specs[ide_selected]` (`GuiApp::focus_module`), establishing the
    `GuiApp::focused_module().is_some()` invariant IDE mode's columns rely on. `nav_sel` is
    deliberately left untouched. It also re-runs `GuiApp::refresh_games` so the preview
    column's game selector offers the current set.

    **The mode switch is deliberately *not* gated on a non-empty `all_specs`**
    (2026-07-19, issue #4). With no modules on disk the invariant cannot fire and IDE mode
    comes up with nothing focused — but that is the one state from which the nav footer's
    **+ New Module** button (which renders for `Mode::Ide` regardless of focus) is the only
    route to authoring a first module. Refusing entry would close that route and turn a
    bare screen into a real dead end. What the screen was missing was *copy*: the central
    panel fell through to Config mode's "No extensions apply to this game", which names a
    game IDE mode does not have and blames a game filter that is not why the list is empty.
    `crate::gui::empty_central_message` now picks per mode — a free function rather than a
    string inline in a `ui.label`, so the choice is assertable without driving a render
    pass (same seam as `save_gate` / `nav_category_drops_draft`).

    *`refresh_games` on mode entry only is sufficient, not a staleness bug* (2026-07-19,
    issue #7): the game set can be changed only from Config-mode controls (create / rename
    / delete on the nav tree), and reaching them means leaving IDE mode — so re-entry, which
    refreshes, is unavoidable between any edit and the next look at the selector. The one
    remaining window is a game file changed **on disk by something else** while IDE mode is
    open, and `Ctrl+R` covers that: it calls `reload_configs`, which calls `refresh_games`.
    Nothing inside IDE mode itself touches the game set — `delete_module`'s `config_cleanup`
    rewrites values inside existing game files, never their membership. Per-frame directory
    scanning was rejected as cost with no window to close.
  - **Tab rendering** (`crate::gui::nav_category_tab`): a glyph + label built as a
    `LayoutJob` and hand-painted into a cell of exactly `tab_w` points. *Why not
    `full_selectable`,* which the stacked-row version used: it is `top_down_justified`,
    i.e. deliberately full-width — the wrong primitive once three tabs share one row —
    and its plain rounded selection fill reads in a horizontal strip as "one cell is
    slightly lighter" rather than "this is the open tab".

    **Each tab now owns its own colour** (2026-07-19; all three used to share `ACCENT`
    when selected): `nav_category_tab` takes an `accent: Color32` parameter — **Profiles**
    passes `COL_PROFILE` (the same green the settings tree already uses for the Profile
    scope, so the tab ties back to a meaning the user already associates with that word;
    it reads acceptably against `PANEL2`, if anything helping the three tabs stay
    distinguishable at a glance), **IDE Mode** keeps `ACCENT` (the app's primary authoring
    surface, unchanged), **Settings** passes `theme::DIM` (deliberately *not*
    `COL_DEFAULT`, which already means "no override anywhere" in the scope palette and
    would be a confusing second meaning for the same colour; `DIM` is also visibly
    brighter than the `FAINT` the *unselected* icon already renders in, so selecting the
    tab still reads as a state change).

    **Selected state layers two cues, both derived from that per-tab `accent`:** a fill +
    border from `theme::selection_tint(accent)` — the same ~16%/~42% alpha formula
    `SEL`/`SELBD` are hand-expanded from (`selection_tint(ACCENT)` reproduces them
    byte-for-byte, pinned by a unit test), rounded on **all four corners** at the same
    `8` radius every other rounded container in the app uses (`CornerRadius::same(8)`,
    per [STYLING-GUIDE.md](../ui/STYLING-GUIDE.md)); and ink — glyph in `accent`, label
    `TEXT`. Unselected stays identical across all three tabs — transparent (a `HOV` wash
    on hover only), glyph `FAINT`, label `DIM` — so exactly one tab reads as "live" and
    resting state doesn't look like an undecided 3-colour legend; the colour only shows up
    once a tab is actually selected. *Why colour and not a bold weight:* the bold family
    (`FontFamily::Name("bold")`) is reserved for the logo wordmark, and a weight switch
    would reflow the label inside a fixed-width cell.

    *Why no underline anymore* (2026-07-19): the selected cell used to round only its
    top two corners and sit on a separate 2px `ACCENT` underline across its bottom edge,
    so it would read as "sitting on a strip." In practice this read as a flat outline
    bar rather than a rounded, selected tab. Rounding all four corners and dropping the
    underline lets the fill/border plus the accent icon + bright label carry "this one
    is selected" on their own, matching the uniform rounding every other control in the
    app uses.

    **Width and text size are measured, not chosen.** The nav column is a fixed `NAV_W`
    280px; the header frame's 16px side margins and the category frame's 8px inner
    margins leave **232px**, so each tab is `(232 − 2×TAB_GAP) / 3 ≈ 74.7px` (`TAB_GAP`
    = 4px, tighter than the global 7px `item_spacing.x`). Worst case is `mono_ui` (the
    default), where Geist Mono makes every glyph 0.6em wide and all three labels are
    exactly 8 characters:

    | size | glyph + gap + label (mono) | fits 74.7px? |
    | --- | --- | --- |
    | 13px (`Body`) | 8 + 8 + 64 = **80px** | no — clips |
    | 12px | 7 + 7 + 56 = **70px** | only just — 4.7px slack |
    | 11px (`Small`) | 6 + 7 + 48 = **61px** | yes — 13.7px slack |

    Hence `TAB_TEXT_SIZE = 11.0`, which is also an existing step of the type scale rather
    than an invented size. *Consequence worth knowing:* the fit is driven by **label
    length**, not by the size — any label longer than 8 characters clips again, so the
    three labels cannot grow without revisiting this table. *Why not icon-only with
    tooltips,* which would fit at full 13px: a tooltip is not discoverable, and top-level
    navigation is exactly where a first-time reader should not have to hover to find out
    where a button goes.

    Glyphs are `\u{f013}` (cog, reused verbatim from the retired tree row),
    `theme::ICON_EDIT` = `\u{f044}` (pencil) and `\u{f4ff}` (person). The pencil replaced
    `\u{eef4}` on 2026-07-19 — that glyph's ink is too fine to read at this size — and is
    deliberately the *same* pencil the module detail header uses for its Edit
    affordance, since both mean "author this thing". All three resolve from
    `resources/assets/GeistMonoNerdFont-Regular.otf` via the `Proportional` family's icon
    fallback, so they share one font path. They go through a plain `LayoutJob`, **not**
    `IconCenterCache`, which corrects glyph ink for a square `icon_button` and has
    nothing to say about a glyph that is simply the first run of a text line.
