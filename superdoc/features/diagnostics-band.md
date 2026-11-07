# Diagnostics band — `render_ide_diagnostics_band`

The IDE editor column's fixed-height diagnostics band: severity vocabulary and the pinned info line. The lints that feed it are on [preview-lints.md](preview-lints.md). Part of the [settings GUI](settings-gui.md).

## Diagnostics band (`crate::gui::render_ide_diagnostics_band`)

The contents of `ide_editor_band`: a `DIAGNOSTICS` heading row over a framed, scrolling
list, styled to match `ide_launch_band` beside it exactly (same `FIELD` fill, `BORDER`
stroke, 8px rounding, 13/11 inner margins, same fill-the-band `available_height - 22`
arithmetic). The two 198px bands are peers and have to read as peers.

The list holds two sources, assembled in display order by
`crate::gui::ide_diagnostic_entries`:

1. **The open draft's status messages** (`crate::gui::editor_status_lines`) — the state
   line, then whatever is blocking Save or Rename.
2. **The launch-preview lints** (`crate::gui::preview_lints`) — three checks over the
   assembled preview, described on [preview-lints.md](preview-lints.md): `lossy_env_overwrites`,
   `wrapper_priority_ties` and `variable_reference_lints`.

It was laid out as a **down payment** on the full ok/warning/error diagnostics panel the
IDE plan calls for, and issue #26 spent part of it: the heading is a row with a
right-aligned tally opposite the title (adding an ok count appends to that row and moves
nothing below it), and the list scrolls inside the fixed band rather than growing it.

### Severity vocabulary (`crate::gui::DiagSeverity`)

Three ranks, each an icon + colour pair:

| rank | icon | colour | what it means |
|---|---|---|---|
| `Info` | `` circled *i* | `theme::ACCENT` (blue) | state, not a problem — the draft's dirty / clean / read-only line |
| `Warning` | `` triangle | `theme::COL_WARN` (amber) | unfinished or lossy, but nothing is being refused — an env overwrite, a staged-but-unapplied rename |
| `Error` | `` circled *!* | `theme::COL_ERROR` (the danger red) | the reason an action is refused — every `Draft::save_enabled` gate, plus a blocked Rename |

**`Warning` and `Error` used to share `theme::COL_GLOBAL`**, separated by icon alone,
because `theme.rs` had no amber and a `Color32` literal at the call site would have broken
the styling guide's top-level rule. That was tolerable while the band held one or two
warnings. It stopped being tolerable when 60a56b3 added three lints that all rank as
`Warning`: a draft with a few undeclared references painted the whole band danger-red, so
a screen where **nothing** was refused read exactly like a screen where Save was blocked.
Fixed 2026-07-19 (issue #39) the way that note always pointed at — as real palette tokens
in `theme.rs`, where palette decisions belong. See [ui/STYLING-GUIDE.md](../ui/STYLING-GUIDE.md#diagnostic-severity-colours), "Diagnostic severity colours", for the two hex values and why they are those values.

The band's **tally row** ("3 warnings", "1 error · 2 warnings") is coloured by the worst
rank it summarises — `COL_ERROR` when there is at least one error, `COL_WARN` otherwise.
It was unconditionally red, which was the same misread one level up: the summary claimed
something was refused when nothing was.

### The pinned info line

The draft's **state line is always first, always `Info`, and always blue.** It is
unconditional — `editor_status_lines` emits exactly one of "Unsaved changes…" /
"Unsaved rename…" / "All changes saved." / "Bundled module — read-only" on every path, and
nothing else in the list is ever `Info`. The test
`status_lines_have_exactly_one_pinned_info_line` walks all 256 flag combinations to hold
both halves of that.

**A staged rename counts as unsaved** (2026-07-19, issue #34). With a clean body and a
pending Author/Name/`Variable` edit the state line reads
*"Unsaved rename — Rename or Discard to apply."*, not
"All changes saved." — the user's words: *"to the user, that's just wrong."*

- *Why its own arm rather than reusing the "Unsaved changes" wording:* the button that
  commits it is **Rename**, not Save. `ModuleDraft::save_enabled` stays `dirty()`-gated
  (see [unsaved-vs-dirty.md](unsaved-vs-dirty.md)), so naming Save here would point at a greyed
  control.
- *Why the "Pending identity change — press Rename to migrate saved settings and apply it."
  `Warning` still fires alongside it:* the two entries do different jobs. The `Info` line
  says **that** there is unsaved work; the `Warning` says **what** is unfinished about it
  (staged, settings not yet migrated). Merging them would either lose the state line in the
  "body dirty *and* rename staged" case or duplicate it in the rename-only case. The
  invariant is unaffected: the state line grew a third *arm*, not a second entry.

*Why pinned at the top rather than sorted in* (2026-07-19, issue #26, user's call): it
answers "is my work saved", and that question should not slide down the list as errors
appear above it. Everything after it keeps source order rather than sorting by severity —
sorting would scramble `editor_status_lines`' deliberate sequence (state → why Save is
blocked → why Rename is blocked), and with the whole list in a scroll area there is no
truncation for a sort to protect against.

**Why the status lines are here at all** (2026-07-19, issue #26): they spent one commit
(`7f6109c`) in the IDE header band, in a fixed slot reserved for the four-line worst case
— see [ide-module-header.md](ide-module-header.md). That band spans both columns and is `exact_height`, so
the reservation was the price of not reflowing half the window mid-keystroke, and the
reservation read as far too tall. This band has neither problem: it is *already* a fixed
198px, always visible, and its list already scrolls, so any number of messages costs zero
height and nothing moves. Most of them are diagnostics on the merits, too — a `validate`
error, a section-name collision and an unparseable `Requires` are exactly what this
surface is for. **Config mode is unchanged**: it has no diagnostics band, so it still
renders the same messages inline under its header via `render_editor_status_lines`, in
the per-message palette it has always used (`StatusLine::config_color`). Both surfaces
draw from the one `editor_status_lines` builder, so they cannot drift.

**The tally** counts errors and warnings, never `Info`, and omits a rank at zero
(`3 warnings`, not `0 errors · 3 warnings`). *Why info is excluded:* exactly one info
entry is always present, so counting it would mean the band never reads below "1" and a
clean draft would claim to have an issue. The tally answers "how much is wrong", and the
state line is by definition not wrong. Errors are named before warnings, in the order
they have to be dealt with.

**Empty state:** a quiet `✔ No issues.` in `FAINT`, keyed to the **problem** count rather
than the entry count — so a clean draft reads `All changes saved.` (blue) then
`✔ No issues.`, which states the clean case twice rather than leaving an empty box under a
lone blue line. *Why an explicit line and not a blank box:* the band is fixed-height and
always visible, so "nothing is wrong" and "the lint never ran" would look identical if it
rendered empty — precisely the distinction a diagnostics surface exists to make. `FAINT`
rather than a success green because the absence of a problem shouldn't be the loudest
thing on screen.
