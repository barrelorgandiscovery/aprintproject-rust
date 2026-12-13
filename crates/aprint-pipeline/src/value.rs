//! A value carried from one box to the next.

use std::path::PathBuf;

use aprint_kernel::{Book, Hole, Scale};

use crate::midi_events::NoteEvent;

#[derive(Clone, Debug)]
pub enum Value {
    Empty,
    Text(String),
    Integer(i64),
    Decimal(f64),
    Bool(bool),
    Scale(Scale),
    Book(Book),
    File(PathBuf),
    Holes(Vec<Hole>),
    Midi(Vec<NoteEvent>),
}

impl Value {
    pub fn is_nothing(&self) -> bool {
        match self {
            Self::Empty => true,
            Self::Holes(holes) if holes.is_empty() => true,
            Self::Midi(notes) if notes.is_empty() => true,
            _ => false,
        }
    }

    /// Short text for an output terminal. At most 20 characters.
    pub fn preview(&self) -> String {
        let text = match self {
            Self::Empty => String::new(),
            Self::Text(text) => text.clone(),
            Self::Integer(number) => number.to_string(),
            Self::Decimal(number) => number.to_string(),
            Self::Bool(flag) => flag.to_string(),
            Self::Scale(scale) => scale.name().to_string(),
            Self::Book(book) => format!("{} holes", book.hole_count()),
            Self::File(path) => path.display().to_string(),
            Self::Holes(holes) => format!("{} holes", holes.len()),
            Self::Midi(notes) => format!("{} notes", notes.len()),
        };
        text.chars().take(20).collect()
    }

    pub fn holes(&self) -> Vec<Hole> {
        match self {
            Self::Holes(holes) => holes.clone(),
            Self::Book(book) => book.holes().into_iter().map(|(_, hole)| hole).collect(),
            _ => Vec::new(),
        }
    }
}
