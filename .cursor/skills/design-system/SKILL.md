---
name: design-system
description: >-
  Aligns APrint Studio egui chrome to one flat light theme and the Bastien
  and Scapin ergonomic criteria (prompting, grouping, feedback, one primary
  call to action). The gap between controls shows which information has
  priority. Use when changing panels, editors, buttons, labels, colors,
  spacing, hints, errors, icons, toolbars, tabs, or layout in aprint-studio.
  Ask which information has priority when that order is not clear.
---

# Design system

APrint Studio chrome is a flat light desktop UI. One theme, one spacing scale, one primary action per group. The gap is how priority is shown: items of one decision sit closer, and the next decision sits farther. Visual guides are labels, units, status, and that primary action — not a tour, arrows, or coach marks.

egui is 0.38 (eframe 0.38). Shared chrome is `crates/aprint-studio/src/editor_ui.rs`. Icons are `icons.rs`. Both startup paths call `theme::install`, which loads the light theme and the icon font. Editors: `studio.rs`, `scale_editor.rs`, `instrument_editor.rs`.

The book canvas is not chrome. Paper, holes, tracks, the ruler, the playhead, and the HUD keep their own ink. Do not recolor them to match buttons. Display budgets stay in the display-performance skill.

Token values, the icon roles, the egui install, and the source notes are in [reference.md](reference.md). Read it before adding a color, a gap, or an icon.

## Flat mode

Professional flat: fill plus a 1 px stroke. No gradients, no bevels, no shadow on a button, a field, or a section.

- A control must be recognizable while idle. Hover is extra confirmation, not the only cue that it can be clicked.
- Fields look hollow: white fill, hairline stroke, label outside the field.
- Secondary buttons look raised only by a fill one step off the panel and the same hairline. `button_frame` stays on.
- Floating windows and popups keep a short egui shadow so they sit above the desk. Do not make that shadow larger, and do not copy it onto in-panel frames.
- Corner radius stays small and shared: 2 on controls, 4 on a `section` frame and on the error plate. No other radius.
- Leave `interact_cursor` unset. This is a desktop toolkit, not a web hand cursor.
- Disabled controls stay on screen, grayed by egui, with a hint that says why they are disabled.

## Tokens

Chrome color and spacing come from one module, `crates/aprint-studio/src/theme.rs`. If that file does not exist yet, the first chrome edit that needs a color or a gap creates it and installs it in both startup paths:

```rust
cc.egui_ctx.set_theme(egui::Theme::Light);
cc.egui_ctx.set_visuals(theme::visuals());
cc.egui_ctx.all_styles_mut(theme::apply);
```

Rules:

- Panels call the theme. They do not call `Color32::from_rgb` for text, plates, or buttons. `error_banner` in `editor_ui.rs` and the second red in `scale_editor.rs` move onto the error tokens when either is touched.
- A gap is 4, 8, 12, 16, or 24. How to spend it is in [Space shows priority](#space-shows-priority). `button_padding` and `interact_size` are the hit area. Do not grow a button to make it look more important.
- A local exception uses `ui.scope` and an existing role (the error plate). It does not invent a new hex.
- Canvas `painter` colors stay next to the paint function, as named constants. They are not theme slots.

## Space shows priority

Same gap on every row means nothing is first. `add_space` only steps up from the default. It does not invent 6 or 10.

`section` uses inner margin `space_md`. Title, hint, and body stay on `item_spacing` (`space_sm`); do not add a second gap there. It is margin 10 and an extra 6 today. Change both when you edit `section`. Between sections, the caller adds `space_lg`. A stack that still uses 8 between sections gets `space_lg` when that stack is edited. An error plate keeps `space_sm` before the form it belongs to.

| Gap | Between |
|---|---|
| `space_xs` (4) | A label and its field, or an icon and its word. Set `item_spacing.x` on that row only. |
| `space_sm` (8) | Title and hint, and the controls of one task. This is the default `item_spacing`. |
| `space_md` (12) | The section edge and its content. Also the gap above the action row, when the section has fields above that row. |
| `space_lg` (16) | The next section. Also a destructive action and the safe actions. |
| `space_xl` (24) | A group that is not this task: a collapsed "More", or another job. |

Order inside a section, top to bottom: the information to see first, the fields that change it, then one primary action. Secondary actions share that action row, after the primary, at `space_sm`. The fill marks the primary. The destructive action is not on that row.

A section with no fields keeps `space_sm` between the hint and its button. Do not insert `space_md` there.

## When the priority is not clear

Name the order before placing a control or a gap: what is seen first, what is the one action, what stays tight or collapsed. If the screen and the task do not already say that order, ask which information has priority. Wait for the answer before spacing the group.

Ask once: which information should be seen first, and which action is the one to press. If several fields compete for the first place, ask for that order too. Do not pick a primary to finish the layout, and do not give every row the same gap.

## Visual guides and the call to action

Guides are how someone sees where they are, what they can type, and what to press. Each one is either words (prompting) or a shared format (grouping by format). Use both. The fill does not replace the verb.

| Guide | Where it goes |
|---|---|
| Window title | Every window, including the instrument editor |
| Section title + one sentence | `editor_ui::section`. The sentence says what the group is for or the next step. It does not repeat the title. |
| Field label | On every input. A number shows its unit (mm, MIDI, ms). A code shows its name: `note_text` (`C5 (60)`), `state_label` (`In progress`). |
| Status | The current tool, playing, saved, or "Not set", in the same view as the work |
| Icon | Before the word on a menu command, a toolbar control, and a tab. One glyph per role. |
| Primary action | One filled accent button per section or dialog. The label is a verb: "Save scale", "Apply", "Import". On a toolbar the primary is `primary_command`: the same verb, white, with its icon. |
| Secondary action | A stock button: "Cancel", "Zoom in". A toolbar command uses `command_button` so the icon sits with the verb. |
| Destructive action | A stock button in the error text color, after the safe action: "Remove", "Clear range". Never the filled button. |
| Empty state | One line that names the next action |
| Error | `error_banner`, at the form it belongs to. What failed, then what to do. Leave the typed values in place. |

One primary per group. Play is the primary of the transport. Stop stays a stock button. A dialog's Apply is that dialog's primary, not a second accent on the parent page.

Unavailable actions stay visible through `add_enabled`. Hiding them is not prompting.

An icon without a text label needs `on_hover_text`. Prefer the label. The word stays on the menu, the toolbar, and the tab. A toolbar mode keeps `tool_button` plus the existing hover hint.

## Icons

Menu commands, toolbar controls, and tabs take their mark from one TrueType font: Phosphor Regular, `crates/aprint-studio/assets/icons/Phosphor.ttf`. `theme::install` loads it as the family `aprint-icons`. The outlines are rasterized at the window's pixels per point, so the mark stays sharp when the scale changes. Do not add a bitmap, a second icon font, or a second weight.

One role, one glyph, from `icons::ROLES`. The same role uses that glyph in the menu and on the toolbar. A different role uses a different glyph even when the English word matches.

- "Scale" the page is the musical scale (`MUSICAL_SCALE`). "Scale" the tool stretches time (`STRETCH`).
- Save writes the current file (`SAVE`). Save as and Save as 2010 write a new file (`SAVE_AS`).
- Delete selection removes holes (`DELETE`). Clear selection drops the selection and leaves the holes (`CLEAR_SELECTION`).
- Open book is a book (`BOOK`). Open instrument folder is a folder (`FOLDER`). Open an instrument bundle is a bundle (`BUNDLE`). Each open book tab uses `BOOK` again. The title says which book.

The icon sits `space_xs` before the word. A menu checkbox stays a checkbox. The box is that control.

Codepoints are in [reference.md](reference.md).

## Toolbar and tabs

A toolbar and a tab are different controls. They do not share a widget.

| | Toolbar | Tab |
|---|---|---|
| Job | A mode or a command on the work in front of you | Which document, or which page |
| Widget | `tool_button` for a mode. `command_button` for a command. `primary_command` for the one primary. | `Tabs::tab` inside `tab_bar` |
| Look | Raised: fill plus the hairline. The active mode uses the selection fill, the accent stroke, and radius 2. | No frame. A hairline runs along the bottom of the strip. The current tab uses the window fill and a 2 px accent line on that hairline. |
| Gap | `space_sm` between controls and between wrapped rows. A separator between groups that share a line. | `space_xs` between tabs, so they read as one strip. `space_lg` between a toolbar and the tab strip under it. |
| Narrow window | `editor_ui::toolbar`. A group that does not fit the rest of the row starts the next line. | Tabs stay one strip. |

Draw a toolbar with `toolbar` and one `Toolbar::group` per cluster. Call the groups in the same order every frame, and give each toolbar its own `id_salt`. The book tools are the modes, then zoom, then undo, redo, and clear selection. The transport is Play, Rewind, and Stop, then Play at time, then the clock and the title. The recognition view is Pan and Zoom, then zoom in, zoom out, and fit.

A wide window stays one row. When the row runs out, the next group starts the following line. Groups that share a line keep the separator between them. `space_sm` is the gap between those rows. A group wider than the window wraps its own controls. Buttons keep their size and their labels. Do not hide the rest in an overflow menu, and do not shrink a button to make the row fit.

Book tabs are their own strip, on the edge above the canvas. They are not items in the tool row. Instrument pages are tabs under the file toolbar. Play is the primary of the transport, in the first transport group, so it stays on the first line. Stop is a command. Play at time is a mode, in the next group.

## Bastien and Scapin

The eighteen elementary criteria (INRIA RT-0156, version 2.1) are the review. Apply them to the screen you are changing. Definitions and the French names are in [reference.md](reference.md).

1. **Prompting.** Label, unit, format, status, and the next action are written on the screen.
2. **Grouping by location.** One task per `section`. The gap matches the space table. The destructive control is not beside the primary. A toolbar group stays together when the row wraps.
3. **Grouping by format.** The same kind of control looks the same. Only the primary is filled accent. Only errors use the error color. A toolbar mode, a toolbar command, and a tab do not share a shape.
4. **Immediate feedback.** The control or `status_line` changes in the same frame as the action (selection, playing, saved, validation).
5. **Legibility.** Body text is the body style. Weak small text is for hints, never for an action or a field label. Do not put gray text on a nearby gray.
6. **Concision.** The hint is one sentence. Do not ask the user to type the unit as well as the number.
7. **Minimal actions.** The frequent action is the primary button or the toolbar, not only a menu item. Keep a shortcut that already exists.
8. **Information density.** A section shows one task. Lower-priority information is later or collapsed. Do not open every property at once.
9. **Explicit user action.** Save, delete, import, and transpose run because the user pressed that control. A paint, a timer, or a selection change does not run them.
10. **User control.** Cancel sits with Apply. Stop sits with Play. Undo stays available for an edit that already has it.
11. **Flexibility.** Do not remove a second path that already exists (menu and toolbar).
12. **User experience.** Hints stay one sentence. Do not add a tutorial wall for people who already know the book.
13. **Error protection.** Disable a destructive control when nothing is selected. Ask before an action that cannot be undone and is not on the undo stack.
14. **Quality of error messages.** Name the problem and the correction. No bare "Error".
15. **Error correction.** Keep the entered values. Point at the field that failed.
16. **Consistency.** The same action uses the same word and the same icon in the menu, the toolbar, and the editor. "Save" stays "Save".
17. **Significance of codes.** No raw `INPROGRESS`, no bare MIDI number. Use `state_label` and `note_text`.
18. **Compatibility.** Time runs left to right, tracks top to bottom, transport stays in the transport bar. Put a known action where it already is.

Prompting is the words. A bolder button without a verb is grouping by format, not prompting. A message that reports the last action is feedback. A message that says what to do next is prompting. A long hint that was meant to help is a concision problem.

## While implementing

1. Read `editor_ui.rs` and the screen you are changing. Reuse `section`, `hint_line`, `error_banner`, `status_line`, `note_text`, and `state_label`.
2. Put new chrome color and spacing in `theme.rs`. Put a new icon role in `icons.rs` and in the reference table. `theme::install` already loads both, on both startup paths.
3. Name what is seen first and the one primary action. If that order is not clear, ask which information has priority before adding a button or a gap.
4. Walk the eighteen checks on the screen you touched.
5. Run:

```bash
cargo fmt -p aprint-studio
cargo test -p aprint-studio
```

6. If a window was actually shown, say what you looked at (what is first in the section, the gap above the primary, the gap between sections, the error plate). If no display was available, say so. Do not claim the screen looks aligned without that look or a test that locks the token (no new `Color32::from_rgb` in panel code, both startup paths call `theme::visuals`).

## Leave alone

- Book paint, pitch colors, and the HUD in `studio.rs`, and `examples/measure_paint.rs`.
- A second theme. Light only, until a dark theme is asked for.
- Ghost buttons (text and a hairline, no fill) for the primary action.
- Two accent buttons in one section.
- A new widget crate. The theme, `icons`, and `editor_ui` are the design system.
- A second icon font, a second weight, or a bitmap icon. Marks come from Phosphor Regular.
