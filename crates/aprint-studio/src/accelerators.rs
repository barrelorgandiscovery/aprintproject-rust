//! Key accelerators for the book window and the instrument editor.
//!
//! Each chord is one [`egui::KeyboardShortcut`]. The menu shows that chord,
//! and [`take_book_command`] consumes the same value, so the label and the
//! key cannot drift. A shifted chord is checked before the chord it contains:
//! Ctrl+Shift+A is clear selection, and Ctrl+A is select all. Extra Shift
//! would otherwise match the shorter chord.

use eframe::egui::{self, Key, KeyboardShortcut, Modifiers};

const COMMAND: Modifiers = Modifiers::COMMAND;
const COMMAND_SHIFT: Modifiers = Modifiers::COMMAND.plus(Modifiers::SHIFT);

pub const NEW: KeyboardShortcut = KeyboardShortcut::new(COMMAND, Key::N);
pub const OPEN: KeyboardShortcut = KeyboardShortcut::new(COMMAND, Key::O);
pub const SAVE: KeyboardShortcut = KeyboardShortcut::new(COMMAND, Key::S);
pub const CLOSE: KeyboardShortcut = KeyboardShortcut::new(COMMAND, Key::W);
pub const UNDO: KeyboardShortcut = KeyboardShortcut::new(COMMAND, Key::Z);
/// Shown on the Redo command. Ctrl+Y is the other chord, below.
pub const REDO: KeyboardShortcut = KeyboardShortcut::new(COMMAND_SHIFT, Key::Z);
pub const REDO_Y: KeyboardShortcut = KeyboardShortcut::new(COMMAND, Key::Y);
pub const SELECT_ALL: KeyboardShortcut = KeyboardShortcut::new(COMMAND, Key::A);
pub const CLEAR_SELECTION: KeyboardShortcut = KeyboardShortcut::new(COMMAND_SHIFT, Key::A);
pub const COPY: KeyboardShortcut = KeyboardShortcut::new(COMMAND, Key::C);
pub const PASTE: KeyboardShortcut = KeyboardShortcut::new(COMMAND, Key::V);
pub const DELETE: KeyboardShortcut = KeyboardShortcut::new(Modifiers::NONE, Key::Delete);
/// Same command as [`DELETE`]. The menu shows Delete.
pub const DELETE_BACKSPACE: KeyboardShortcut =
    KeyboardShortcut::new(Modifiers::NONE, Key::Backspace);

/// A book command started from the keyboard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BookCommand {
    New,
    Open,
    Save,
    Close,
    Undo,
    Redo,
    SelectAll,
    ClearSelection,
    Copy,
    Paste,
    Delete,
}

/// The book command for this key press, if it is one of the accelerators.
///
/// The press is consumed. A later check in the same frame does not see it.
pub fn take_book_command(input: &mut egui::InputState) -> Option<BookCommand> {
    if input.consume_shortcut(&CLEAR_SELECTION) {
        Some(BookCommand::ClearSelection)
    } else if input.consume_shortcut(&SELECT_ALL) {
        Some(BookCommand::SelectAll)
    } else if input.consume_shortcut(&REDO) || input.consume_shortcut(&REDO_Y) {
        Some(BookCommand::Redo)
    } else if input.consume_shortcut(&UNDO) {
        Some(BookCommand::Undo)
    } else if input.consume_shortcut(&NEW) {
        Some(BookCommand::New)
    } else if input.consume_shortcut(&OPEN) {
        Some(BookCommand::Open)
    } else if input.consume_shortcut(&SAVE) {
        Some(BookCommand::Save)
    } else if input.consume_shortcut(&CLOSE) {
        Some(BookCommand::Close)
    } else if input.consume_shortcut(&COPY) {
        Some(BookCommand::Copy)
    } else if input.consume_shortcut(&PASTE) {
        Some(BookCommand::Paste)
    } else if input.consume_shortcut(&DELETE) || input.consume_shortcut(&DELETE_BACKSPACE) {
        Some(BookCommand::Delete)
    } else {
        None
    }
}

/// The floating window owns the keyboard when one of its widgets has focus,
/// or when nothing else does and the pointer is over that window.
pub fn window_has_keyboard(ui: &egui::Ui) -> bool {
    let ctx = ui.ctx();
    let layer = ui.layer_id();
    if let Some(id) = ctx.memory(|mem| mem.focused()) {
        return ctx
            .read_response(id)
            .is_some_and(|response| layer_belongs_to(ctx, response.layer_id, layer));
    }
    ctx.pointer_hover_pos().is_some_and(|pos| {
        ctx.layer_id_at(pos)
            .is_some_and(|hit| layer_belongs_to(ctx, hit, layer))
    })
}

fn layer_belongs_to(ctx: &egui::Context, hit: egui::LayerId, window: egui::LayerId) -> bool {
    hit == window || ctx.memory(|mem| mem.areas().parent_layer(hit) == Some(window))
}

/// Open and Save for the instrument editor. Consumed only when that window owns the keyboard.
pub fn take_instrument_file(input: &mut egui::InputState) -> (bool, bool) {
    let open = input.consume_shortcut(&OPEN);
    let save = input.consume_shortcut(&SAVE);
    (open, save)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(input: &mut egui::InputState, key: Key, modifiers: Modifiers) {
        input.events.push(egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        });
    }

    fn command() -> Modifiers {
        Modifiers::COMMAND
    }

    #[test]
    fn shifted_chord_wins_over_the_shorter_one() {
        let mut clear = egui::InputState::default();
        press(&mut clear, Key::A, command().plus(Modifiers::SHIFT));
        assert_eq!(
            take_book_command(&mut clear),
            Some(BookCommand::ClearSelection)
        );

        let mut all = egui::InputState::default();
        press(&mut all, Key::A, command());
        assert_eq!(take_book_command(&mut all), Some(BookCommand::SelectAll));

        let mut redo = egui::InputState::default();
        press(&mut redo, Key::Z, command().plus(Modifiers::SHIFT));
        assert_eq!(take_book_command(&mut redo), Some(BookCommand::Redo));

        let mut undo = egui::InputState::default();
        press(&mut undo, Key::Z, command());
        assert_eq!(take_book_command(&mut undo), Some(BookCommand::Undo));
    }

    #[test]
    fn each_menu_accelerator_maps_to_its_command() {
        let cases = [
            (NEW, BookCommand::New),
            (OPEN, BookCommand::Open),
            (SAVE, BookCommand::Save),
            (REDO_Y, BookCommand::Redo),
            (COPY, BookCommand::Copy),
            (PASTE, BookCommand::Paste),
            (DELETE, BookCommand::Delete),
            (DELETE_BACKSPACE, BookCommand::Delete),
        ];
        for (shortcut, command) in cases {
            let mut input = egui::InputState::default();
            press(&mut input, shortcut.logical_key, shortcut.modifiers);
            assert_eq!(take_book_command(&mut input), Some(command));
            assert!(
                take_book_command(&mut input).is_none(),
                "a consumed accelerator fired twice"
            );
        }
    }
}
