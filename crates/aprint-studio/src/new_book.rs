//! New book: pick an instrument, then the fields stored on the book.
//! The book's scale is the instrument's scale. The instrument file is not written.

use aprint_kernel::{Book, Scale};
use aprint_repository::{InstalledInstrument, Library};
use eframe::egui;
use std::collections::HashMap;
use std::path::PathBuf;

use crate::editor_ui;
use crate::instrument_pick::{self, Offer};
use crate::theme;

/// What the new-book window did this frame.
pub enum NewBookOutcome {
    Create(Box<Book>),
    Cancel,
}

/// The form for one new book. Absent from the studio until File → New book.
pub struct NewBook {
    filter: String,
    instrument: Option<String>,
    title: String,
    /// The title was typed, so another instrument does not replace it.
    title_touched: bool,
    author: String,
    arranger: String,
    genre: String,
    description: String,
    scale: Option<Scale>,
    /// Picture of each listed instrument. `None` when the bundle has none.
    pictures: HashMap<String, CachedPicture>,
}

struct CachedPicture {
    path: Option<PathBuf>,
    texture: Option<egui::TextureHandle>,
}

impl NewBook {
    pub fn new() -> Self {
        Self {
            filter: String::new(),
            instrument: None,
            title: String::new(),
            title_touched: false,
            author: String::new(),
            arranger: String::new(),
            genre: String::new(),
            description: String::new(),
            scale: None,
            pictures: HashMap::new(),
        }
    }

    /// Copies that instrument's scale. An untouched title follows the name.
    pub fn choose(&mut self, name: &str, scale: Scale) {
        let same = self.instrument.as_deref() == Some(name);
        self.instrument = Some(name.to_string());
        if !self.title_touched {
            self.title = name.to_string();
        }
        if !same {
            self.scale = Some(scale);
        }
    }

    pub fn ui(
        &mut self,
        ui: &mut egui::Ui,
        instruments: &[InstalledInstrument],
        folder_open: bool,
        library: Option<&Library>,
    ) -> Option<NewBookOutcome> {
        let text = crate::i18n::t();
        self.ensure_pictures(ui.ctx(), instruments, library);
        let buttons = ui.spacing().interact_size.y + f32::from(theme::SPACE_MD);
        let scroll_h = (ui.available_height() - buttons).max(120.0);
        egui::ScrollArea::vertical()
            .max_height(scroll_h)
            .auto_shrink([false; 2])
            .show(ui, |ui| {
                editor_ui::section(ui, text.instruments, text.new_book_instrument_hint, |ui| {
                    self.instrument_list(ui, instruments, folder_open);
                });
                if let Some(name) = self.instrument.as_deref() {
                    if let Some(scale) = self.scale.as_ref() {
                        ui.add_space(f32::from(theme::SPACE_LG));
                        let description = instruments.iter().find_map(|item| {
                            (item.instrument.name == name)
                                .then_some(item.instrument.description.as_deref())
                                .flatten()
                        });
                        let picture = self
                            .pictures
                            .get(name)
                            .and_then(|slot| slot.texture.as_ref());
                        instrument_pick::definition(ui, name, description, scale, picture);
                        ui.add_space(f32::from(theme::SPACE_SM));
                        editor_ui::hint_line(ui, text.new_book_construct_hint);
                    }
                }
                ui.add_space(f32::from(theme::SPACE_LG));
                editor_ui::section(ui, text.new_book_book, text.new_book_book_hint, |ui| {
                    self.identity(ui);
                });
            });
        ui.add_space(f32::from(theme::SPACE_MD));
        let mut outcome = None;
        ui.horizontal(|ui| {
            let ready = self.instrument.is_some() && self.scale.is_some();
            let create = editor_ui::primary_button(ui, ready, text.create_book);
            let create = if ready {
                create
            } else {
                create.on_hover_text(text.new_book_pick)
            };
            if create.clicked() {
                if let (Some(name), Some(scale)) = (&self.instrument, &self.scale) {
                    outcome = Some(NewBookOutcome::Create(Box::new(assemble(
                        name,
                        &self.title,
                        &self.author,
                        &self.arranger,
                        &self.genre,
                        &self.description,
                        scale.clone(),
                    ))));
                }
            }
            if ui.button(text.cancel).clicked() {
                outcome = Some(NewBookOutcome::Cancel);
            }
        });
        outcome
    }

    fn ensure_pictures(
        &mut self,
        ctx: &egui::Context,
        instruments: &[InstalledInstrument],
        library: Option<&Library>,
    ) {
        self.pictures
            .retain(|name, _| instruments.iter().any(|item| item.instrument.name == *name));
        for item in instruments {
            let name = item.instrument.name.as_str();
            let path = item.bundle_path.clone();
            if self
                .pictures
                .get(name)
                .is_some_and(|slot| slot.path == path)
            {
                continue;
            }
            let texture = library.and_then(|library| {
                library
                    .read_picture(item)
                    .ok()
                    .flatten()
                    .and_then(|bytes| instrument_pick::load_picture(ctx, name, &bytes))
            });
            self.pictures
                .insert(name.to_string(), CachedPicture { path, texture });
        }
    }

    fn instrument_list(
        &mut self,
        ui: &mut egui::Ui,
        instruments: &[InstalledInstrument],
        folder_open: bool,
    ) {
        let pictures: Vec<Option<egui::TextureHandle>> = instruments
            .iter()
            .map(|item| {
                self.pictures
                    .get(&item.instrument.name)
                    .and_then(|slot| slot.texture.clone())
            })
            .collect();
        let offers: Vec<Offer<'_>> = instruments
            .iter()
            .zip(pictures.iter())
            .map(|(item, picture)| Offer {
                name: item.instrument.name.as_str(),
                description: item.instrument.description.as_deref(),
                scale: &item.instrument.scale,
                picture: picture.as_ref(),
            })
            .collect();
        if let Some(index) = instrument_pick::picker(
            ui,
            &offers,
            &mut self.filter,
            self.instrument.as_deref(),
            folder_open,
        ) {
            if let Some(item) = instruments.get(index) {
                self.choose(&item.instrument.name, item.instrument.scale.clone());
            }
        }
    }

    fn identity(&mut self, ui: &mut egui::Ui) {
        let text = crate::i18n::t();
        egui::Grid::new("new-book-identity")
            .num_columns(2)
            .spacing([f32::from(theme::SPACE_XS), f32::from(theme::SPACE_SM)])
            .show(ui, |ui| {
                ui.label(text.field_title);
                let before = self.title.clone();
                ui.add(
                    egui::TextEdit::singleline(&mut self.title).desired_width(ui.available_width()),
                );
                if self.title != before {
                    self.title_touched = true;
                }
                ui.end_row();
                line(ui, text.field_author, &mut self.author);
                line(ui, text.field_arranger, &mut self.arranger);
                line(ui, text.field_genre, &mut self.genre);
                ui.label(text.description);
                ui.add(
                    egui::TextEdit::multiline(&mut self.description)
                        .desired_rows(3)
                        .desired_width(ui.available_width()),
                );
                ui.end_row();
            });
    }
}

fn line(ui: &mut egui::Ui, label: &str, value: &mut String) {
    ui.label(label);
    ui.add(egui::TextEdit::singleline(value).desired_width(ui.available_width()));
    ui.end_row();
}

/// A book on `scale`. A blank title uses the instrument name. Hearing uses that name.
pub fn assemble(
    instrument: &str,
    title: &str,
    author: &str,
    arranger: &str,
    genre: &str,
    description: &str,
    scale: Scale,
) -> Book {
    let title = {
        let trimmed = title.trim();
        if trimmed.is_empty() {
            instrument.to_string()
        } else {
            trimmed.to_string()
        }
    };
    let mut book = Book::new(scale, title);
    let meta = book.meta_mut();
    meta.author = author.trim().to_string();
    meta.arranger = arranger.trim().to_string();
    meta.genre = genre.trim().to_string();
    meta.instrument_name = instrument.to_string();
    meta.description = description.trim().to_string();
    book
}

#[cfg(test)]
mod tests {
    use super::*;
    use aprint_kernel::ScaleBuilder;

    fn organ(name: &str, speed: f64) -> Scale {
        ScaleBuilder::new(name)
            .width(aprint_kernel::Mm(200.0))
            .first_track_axis(aprint_kernel::Mm(8.5))
            .track_width(aprint_kernel::Mm(3.0))
            .intertrack(aprint_kernel::Mm(3.5))
            .speed_mm_s(speed)
            .tracks(vec![aprint_kernel::TrackDef::Note {
                midi: 60,
                pipe_stop_group: Some("CHANT".into()),
            }])
            .build()
            .expect("scale")
    }

    #[test]
    fn a_new_book_keeps_the_instrument_scale_and_the_typed_fields() {
        let scale = organ("52 limonaire", 70.0);
        let book = assemble(
            "52 limonaire",
            "  Parade  ",
            "Ada",
            "Grace",
            "March",
            "Outdoor",
            scale,
        );
        assert_eq!(book.title(), "Parade");
        assert_eq!(book.meta().author, "Ada");
        assert_eq!(book.meta().arranger, "Grace");
        assert_eq!(book.meta().genre, "March");
        assert_eq!(book.meta().description, "Outdoor");
        assert_eq!(book.meta().instrument_name, "52 limonaire");
        assert_eq!(book.scale().speed_mm_s(), 70.0);
        assert_eq!(book.scale().name(), "52 limonaire");
        assert_eq!(book.hole_count(), 0);
    }

    #[test]
    fn a_blank_title_uses_the_instrument_name() {
        let book = assemble("Jazz", "  ", "", "", "", "", organ("scale", 60.0));
        assert_eq!(book.title(), "Jazz");
        assert_eq!(book.meta().instrument_name, "Jazz");
    }

    #[test]
    fn an_untouched_title_follows_the_instrument() {
        let mut draft = NewBook::new();
        draft.choose("Limonaire", organ("Limonaire", 60.0));
        assert_eq!(draft.title, "Limonaire");
        draft.choose("Jazz", organ("Jazz", 40.0));
        assert_eq!(draft.title, "Jazz");
        assert_eq!(draft.scale.as_ref().map(Scale::speed_mm_s), Some(40.0));
        draft.title_touched = true;
        draft.title = "Parade".into();
        draft.choose("Limonaire", organ("Limonaire", 60.0));
        assert_eq!(draft.title, "Parade");
        assert_eq!(draft.scale.as_ref().map(Scale::name), Some("Limonaire"));
    }
}
