# Design system reference

egui 0.38, as locked in `Cargo.lock`. `Button::fill` and `Button::stroke` exist. `Visuals` has `error_fg_color`, `warn_fg_color`, `extreme_bg_color`, `faint_bg_color`, `panel_fill`, `window_fill`, and `widgets.{noninteractive,inactive,hovered,active,open}`.

## Theme module

`crates/aprint-studio/src/theme.rs` is the only place chrome hex lives. Create it on the first chrome edit that needs a color or a gap. Declare `mod theme;` in `lib.rs` next to `editor_ui`.

Slots use colors already in the studio so the chrome sits with the book instead of the default egui blue-gray.

| Role | RGB | Used for |
|---|---|---|
| `panel` | 245, 243, 238 | `panel_fill`. Same family as the ruler. |
| `window` | 250, 248, 244 | `window_fill`, section fill |
| `text` | 28, 28, 28 | Body and button labels |
| `stroke` | 196, 190, 180 | Hairline on buttons, fields, sections |
| `field` | 255, 255, 255 | `extreme_bg_color` (text edits) |
| `accent` | 20, 80, 160 | Primary button fill, selection stroke. Already the book selection blue. White label on this fill. |
| `error` | 140, 32, 24 | `error_fg_color`, destructive label |
| `error_plate` | 255, 236, 232 | `error_banner` fill only |

`warn_fg_color` stays a dark amber (160, 90, 10). It is for warnings, not for the primary button. Book selection is the accent blue, with a brighter body on the punch.

Spacing scale, and nothing else: 4, 8, 12, 16, 24.

| Token | Value | Job |
|---|---|---|
| `space_xs` | 4 | Label and its field, icon and its word. That row only. |
| `space_sm` | 8 | Title and hint, controls of one task. Default `item_spacing`. |
| `space_md` | 12 | `section` inner margin. Gap above the action row when fields sit above it. |
| `space_lg` | 16 | Between sections. Between a destructive action and the safe actions. |
| `space_xl` | 24 | A group that is not this task (collapsed "More", another job). |

`button_padding` and `interact_size` are the hit area, not priority. Do not add padding to emphasize a button. 6 and 10 are not gaps. `section` is margin 10 and an extra 6 today; both become the tokens above when `section` is edited. Callers that separate sections with 8 move to `space_lg` when that stack is edited.

Type, set on `Style::text_styles`:

| `TextStyle` | Size |
|---|---|
| `Heading` | 18 |
| `Body` | 14 |
| `Button` | 14 |
| `Small` | 12 |
| `Monospace` | 13 |

`Spacing`: `item_spacing` (8, 8), `button_padding` (10, 6), `interact_size.y` 28, `window_margin` 12. Widget `expansion` is 0. Widget `corner_radius` is 2. Section frames and the error plate use 4. The 10 and the 6 in `button_padding` are hit area. They are not priority gaps.

A floating window title bar uses `title_frame`: horizontal `space_md`, vertical `space_xs`. The window body keeps `window_margin`. The title stays `Heading`.

Install both startup paths (`studio::run`, `instrument_app::run`):

```rust
pub fn visuals() -> egui::Visuals {
    let mut visuals = egui::Visuals::light();
    visuals.panel_fill = PANEL;
    visuals.window_fill = WINDOW;
    visuals.extreme_bg_color = FIELD;
    visuals.faint_bg_color = egui::Color32::from_rgb(236, 232, 224);
    visuals.error_fg_color = ERROR;
    visuals.warn_fg_color = egui::Color32::from_rgb(160, 90, 10);
    visuals.selection.stroke = egui::Stroke::new(1.0, ACCENT);
    visuals.button_frame = true;
    visuals.interact_cursor = None;
    // window_shadow / popup_shadow: leave the light() defaults
    let hairline = egui::Stroke::new(1.0, STROKE);
    for widgets in [
        &mut visuals.widgets.noninteractive,
        &mut visuals.widgets.inactive,
        &mut visuals.widgets.hovered,
        &mut visuals.widgets.active,
        &mut visuals.widgets.open,
    ] {
        widgets.bg_stroke = hairline;
        widgets.corner_radius = egui::CornerRadius::same(2);
        widgets.expansion = 0.0;
    }
    visuals.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0, TEXT);
    visuals.widgets.inactive.weak_bg_fill = egui::Color32::from_rgb(236, 232, 224);
    visuals.widgets.hovered.weak_bg_fill = egui::Color32::from_rgb(228, 223, 214);
    visuals.widgets.active.weak_bg_fill = egui::Color32::from_rgb(220, 214, 204);
    visuals
}

pub fn apply(style: &mut egui::Style) {
    style.spacing.item_spacing = egui::vec2(8.0, 8.0);
    style.spacing.button_padding = egui::vec2(10.0, 6.0);
    style.spacing.interact_size.y = 28.0;
    style.spacing.window_margin = egui::Margin::same(12);
    style.text_styles = [
        (egui::TextStyle::Heading, egui::FontId::new(18.0, egui::FontFamily::Proportional)),
        (egui::TextStyle::Body, egui::FontId::new(14.0, egui::FontFamily::Proportional)),
        (egui::TextStyle::Button, egui::FontId::new(14.0, egui::FontFamily::Proportional)),
        (egui::TextStyle::Small, egui::FontId::new(12.0, egui::FontFamily::Proportional)),
        (egui::TextStyle::Monospace, egui::FontId::new(13.0, egui::FontFamily::Monospace)),
    ]
    .into();
}
```

Primary and destructive live in `editor_ui.rs` and read the theme. They are not copied into each editor.

```rust
pub fn primary_button(ui: &mut egui::Ui, text: &str) -> egui::Response {
    ui.add(
        egui::Button::new(egui::RichText::new(text).color(egui::Color32::WHITE))
            .fill(crate::theme::ACCENT)
            .stroke(egui::Stroke::new(1.0, crate::theme::ACCENT)),
    )
}

pub fn danger_button(ui: &mut egui::Ui, text: &str) -> egui::Response {
    let error = ui.visuals().error_fg_color;
    ui.add(
        egui::Button::new(egui::RichText::new(text).color(error))
            .stroke(egui::Stroke::new(1.0, error)),
    )
}
```

`error_banner` fills with `error_plate` and draws text with `error_fg_color`.

## Icons

Phosphor Regular, TrueType, MIT (`crates/aprint-studio/assets/icons/Phosphor.ttf` and `LICENSE.txt`). `theme::install` calls `icons::install`, which adds the face as family `aprint-icons`. Glyphs are private-use codepoints. The widget helpers are `command_button`, `tool_button`, `primary_command`, and `tab_bar` / `Tabs::tab` in `editor_ui.rs`. The icon is laid out `space_xs` before the word, two points larger than `TextStyle::Button`, so the ink matches the label.

`icons::ROLES` is the list. A new role is a new char there, a new constant, and a new row here. The test `font_is_truetype_and_every_role_has_its_own_glyph` checks that the file is TrueType, that each role has a glyph, and that no two roles share one. Icon text uses `Color32::PLACEHOLDER` so the widget picks the ink. A toolbar primary passes white.

| Role | Constant | Phosphor | Code |
|---|---|---|---|
| Open book, book tab | `BOOK` | book-open | U+E0E6 |
| Close book tab | `CLOSE` | x | U+E4F6 |
| New book | `NEW_BOOK` | book | U+E0E2 |
| Open instrument folder | `FOLDER` | folder-open | U+E256 |
| Open instrument bundle | `BUNDLE` | package | U+E390 |
| Save | `SAVE` | floppy-disk | U+E248 |
| Save as, Save as 2010 | `SAVE_AS` | file-plus | U+E236 |
| Import MIDI | `IMPORT` | file-arrow-down | U+E232 |
| Restore shipped scales | `RESTORE` | arrow-counter-clockwise | U+E038 |
| Undo | `UNDO` | arrow-u-up-left | U+E08A |
| Redo | `REDO` | arrow-u-up-right | U+E08C |
| Select all | `SELECT_ALL` | selection-all | U+E746 |
| Select tool | `SELECT` | cursor | U+E1DC |
| Select a time range | `SELECT_TIME` | columns | U+E546 |
| Select a track range | `SELECT_TRACKS` | square-split-horizontal | U+E870 |
| Clear selection | `CLEAR_SELECTION` | selection-slash | U+E69E |
| Delete selection | `DELETE` | trash | U+E4A6 |
| Copy | `COPY` | copy | U+E1CA |
| Paste | `PASTE` | clipboard-text | U+E198 |
| Merge overlaps | `MERGE` | git-merge | U+E280 |
| Transpose | `TRANSPOSE` | arrows-down-up | U+E098 |
| Instrument editor | `INSTRUMENT` | piano-keys | U+E9C8 |
| Model editor | `MODEL` | graph | U+EB58 |
| Pan | `PAN` | hand | U+E298 |
| Create | `CREATE` | pencil-simple | U+E3B4 |
| Punch | `PUNCH` | stamp | U+EA48 |
| Space | `SPACE` | arrows-out-line-horizontal | U+E534 |
| Scale tool (stretch time) | `STRETCH` | arrows-left-right | U+E0A0 |
| Zoom in | `ZOOM_IN` | magnifying-glass-plus | U+E310 |
| Zoom out | `ZOOM_OUT` | magnifying-glass-minus | U+E30E |
| Zoom to a box | `ZOOM_BOX` | bounding-box | U+E6CE |
| Preferences | `PREFERENCES` | gear | U+E270 |
| Labels tab | `LABELS` | text-aa | U+E6EE |
| Toolbar tab | `TOOLBAR` | toolbox | U+ECA0 |
| Fit | `FIT` | frame-corners | U+E626 |
| Play | `PLAY` | play | U+E3D0 |
| Rewind | `REWIND` | rewind | U+E6A8 |
| Stop | `STOP` | stop | U+E46C |
| Play at time | `AUDITION` | ear | U+E70C |
| General tab | `GENERAL` | identification-card | U+E2C8 |
| Scale tab | `MUSICAL_SCALE` | music-notes | U+E340 |
| Sounds tab | `SOUNDS` | waveform | U+E802 |
| Drums tab | `DRUMS` | circles-four | U+E190 |
| Scripts tab | `SCRIPTS` | code | U+E1BC |
| Lua tools | `LUA_TOOLS` | wrench | U+E5D4 |
| Assistant | `ASSISTANT` | chat-circle | U+E168 |
| Dictate to the assistant | `MICROPHONE` | microphone | U+E326 |
| Help | `HELP` | question | U+E3E8 |
| Language | `LANGUAGE` | translate | U+E4A2 |
| Video to a book image | `FILM` | film-strip | U+E792 |
| Autodetect capture handles | `AUTODETECT` | magic-wand | U+E5B6 |
| Scale paper tab | `PAPER` | ruler | U+E6A6 |
| Hole checks tab | `HOLE_CHECKS` | seal-check | U+E606 |
| Pipe stops tab | `PIPE_STOPS` | faders | U+E2A0 |
| Tracks tab | `TRACKS` | rows | U+E5A2 |
| Score under the carton | `SCORE` | music-note | U+E33C |
| Fold the score strip | `FOLD` | caret-down | U+E136 |
| Unfold the score strip | `UNFOLD` | caret-up | U+E13C |
| Octave up | `OCTAVE_UP` | arrow-up | U+E08E |
| Octave down | `OCTAVE_DOWN` | arrow-down | U+E03E |
| Pick notes | `PICK` | scissors | U+EAE0 |
| Ligature | `LIGATURE` | link | U+E2E2 |

`DRUMS` is four pads. Phosphor Regular has no drum. The tab word is "Drums".

A toolbar mode is a raised button. The active mode uses the selection fill, the accent stroke, and radius 2. A tab has no frame. `tab_bar` draws a 1 px hairline along the bottom of the strip and a 2 px accent line under the current tab, on the window fill. Book tabs are the `books` top panel, separator off, bottom margin 0, so that line is the edge above the canvas.

`editor_ui::toolbar` is a wrapping row of `Toolbar::group` clusters. The wrap decision uses each group's width from the previous frame (`Id::unique` of the toolbar salt and the group index), then asks for another frame when that width changes. A group that does not fit the space left on the row calls `end_row` before it is placed, so the separator is not drawn at the start of the new line. The separator slot is egui's 6 px, plus `item_spacing` after it. A group wider than `available_width` is laid out with `main_wrap`, and a wrapped group ends the row so the next group starts at the left. The tests `toolbar_stays_one_row_when_the_groups_fit`, `toolbar_wraps_the_group_that_does_not_fit`, and `toolbar_wraps_inside_a_group_wider_than_the_window` lock that.

## Eighteen criteria

Bastien, J. M. C. and Scapin, D. L. (1993). *Ergonomic criteria for the evaluation of human-computer interfaces.* INRIA technical report 156, version 2.1. Eight main criteria, eighteen elementary ones.

| Elementary criterion | Pass when |
|---|---|
| Prompting (Incitation) | The screen says the format, the unit, the mode, and the actions that are possible now. |
| Grouping by location (Groupement par la localisation) | Items of one task are in one section. The gap matches the space table. Unrelated tasks are separated by `space_lg` or more. Equal gaps are a fail. |
| Grouping by format (Groupement par le format) | Shared format shows what is the same and what is special: accent fill = primary, error color = error, weak text = hint. A toolbar mode is a raised button, a tab is a flat label with an underline. |
| Immediate feedback (Feedback immédiat) | The result of the action is visible at once: status text, selection, or the new value. |
| Legibility (Lisibilité) | Body 14 on `window` or `panel`. Hints are small and weak. Action labels are not weak. |
| Concision (Concision) | Short labels, one-sentence hints, units shown rather than typed. |
| Minimal actions (Actions minimales) | The common path is one click on the primary or the toolbar. |
| Information density (Densité informationnelle) | Only the information for the current task is on screen. Lower-priority information is later or collapsed, not given the same gap as the first field. |
| Explicit user action (Actions explicites) | The system does not commit work the user did not ask for. |
| User control (Contrôle utilisateur) | The user can cancel, stop, or undo. |
| Flexibility (Flexibilité) | An existing alternate path (shortcut, menu) still works. |
| User experience (Expérience de l'utilisateur) | Experts are not blocked by instructions aimed at a first visit. |
| Error protection (Protection contre les erreurs) | Impossible and destructive actions are disabled or confirmed. |
| Quality of error messages (Qualité des messages d'erreur) | The message names the cause and the correction, in plain language. |
| Error correction (Correction des erreurs) | Fixing the input does not mean retyping the rest of the form. |
| Consistency (Homogénéité / Cohérence) | The same action, the same word, the same icon, the same control, in every window. |
| Significance of codes (Signifiance des codes) | A code is paired with a word the user already uses (`C5 (60)`, `In progress`). |
| Compatibility (Compatibilité) | Layout matches the book: time on x, tracks on y, transport grouped. |

Prompting versus grouping by format: telling the user "Save scale" is prompting. Drawing that button filled, and the others not, is grouping by format. Do both.

Prompting versus feedback: "Saved" reports the past (feedback). "Choose a JPEG to preview" guides the next step (prompting).

## Sources

- Bastien and Scapin, INRIA RT-0156 (1993), version 2.1. English text used for the criterion names. https://inria.hal.science/inria-00070012
- Nielsen Norman Group, *Flat-Design Best Practices*. Complex tools should stay semi-flat: signifiers for what is clickable, contrast, standard layout. Ultra-flat (no stroke, no fill difference) is for simple marketing pages. https://www.nngroup.com/articles/flat-design-best-practices/
- Nielsen Norman Group, *Flat Design: Its Origins, Its Problems, and Why Flat 2.0 Is Better for Users*. Subtle layering without pretending hover is enough. https://www.nngroup.com/articles/flat-design/
- A List Apart, *Flat UI and Forms*. Fields read as hollow, buttons as actions, primary styled apart from secondary. One primary action. https://alistapart.com/article/flat-ui-and-forms/
- Atlassian Design, button usage. One primary call to action in a group. https://atlassian.design/components/button/usage
- egui 0.38 `Visuals`, `Spacing`, and `WidgetVisuals` in the crate sources (`style.rs`). Role-based color, one spacing scale, no one-off hex in a screen — the same rule used by egui apps that keep a `theme` module (craft-anything `theme.rs`, egui-elements theme notes).
