pub mod rhythm;

use serde::{Deserialize, Serialize};

use self::rhythm::{Rhythm, RhythmTrait};
use crate::{
    gui::*,
    note::{Note, NoteRange},
    song::InstrumentNotes,
    trait_enum,
};

pub trait GeneratorTrait: Send {
    fn reset(&mut self);
    fn next(&mut self, notes: &mut InstrumentNotes);
}

#[derive(Serialize, Deserialize)]
pub struct Chord {
    count: usize,
    rhythm: Rhythm,
    #[serde(skip)]
    current_notes: Vec<Note>,
}

impl Default for Chord {
    fn default() -> Self {
        Chord {
            count: 3,
            rhythm: Default::default(),
            current_notes: Vec::new(),
        }
    }
}
impl GeneratorTrait for Chord {
    fn reset(&mut self) {
        self.rhythm.reset();
    }
    fn next(&mut self, notes: &mut InstrumentNotes) {
        if !self.rhythm.next() {
            return;
        }
        for note in self.current_notes.drain(..) {
            notes.note_off(note);
        }
        for note in 0..self.count {
            let note = Note::from(note as i32);
            notes.note_on(note);
            self.current_notes.push(note);
        }
    }
}
impl EditUi for Chord {
    fn edit_ui(&mut self, ui: &mut egui::Ui, indent: usize) {
        edit_field_custom(ui, indent, "Count", |ui| field_value_slider(ui, &mut self.count, 1..=8));
        edit_field(ui, indent, "Rhythm", &mut self.rhythm);
    }
}

#[derive(Serialize, Deserialize)]
pub struct Random {
    range: NoteRange,
    rhythm: Rhythm,
    #[serde(skip)]
    current_note: Option<Note>,
}

impl Default for Random {
    fn default() -> Self {
        Self {
            range: (0..4).into(),
            rhythm: Rhythm::always(),
            current_note: None,
        }
    }
}
impl GeneratorTrait for Random {
    fn reset(&mut self) {
        self.rhythm.reset();
    }
    fn next(&mut self, notes: &mut InstrumentNotes) {
        if !self.rhythm.next() {
            return;
        }
        if let Some(note) = self.current_note {
            notes.note_off(note);
        }
        let note = self.range.random_note();
        notes.note_on(note);
        self.current_note = Some(note);
    }
}
impl EditUi for Random {
    fn edit_ui(&mut self, ui: &mut egui::Ui, indent: usize) {
        edit_field(ui, indent, "Range", &mut self.range);
        edit_field(ui, indent, "Rhythm", &mut self.rhythm);
    }
}

#[derive(Serialize, Deserialize, Default)]
struct NoteRhythm {
    note: i32,
    rhythm: Rhythm,
}

impl EditField for NoteRhythm {
    fn field_value(&mut self, _ui: &mut egui::Ui) {}
    fn field_children(&mut self, ui: &mut egui::Ui, indent: usize) {
        edit_field_custom(ui, indent, "Note", |ui| field_value_drag(ui, &mut self.note));
        edit_field(ui, indent, "Rhythm", &mut self.rhythm);
    }
}

#[derive(Serialize, Deserialize, Default)]
pub struct Select {
    notes: Vec<NoteRhythm>,
    #[serde(skip)]
    current_note: Option<Note>,
}

impl GeneratorTrait for Select {
    fn reset(&mut self) {
        for note in self.notes.iter_mut() {
            note.rhythm.reset();
        }
    }
    fn next(&mut self, notes: &mut InstrumentNotes) {
        let mut next_note = None;
        for note in self.notes.iter_mut() {
            let on = note.rhythm.next();
            if on && next_note.is_none() {
                next_note = Some(note.note);
            }
        }
        if let Some(next_note) = next_note {
            if let Some(note) = self.current_note {
                notes.note_off(note);
            }
            let note = Note::from(next_note);
            notes.note_on(note);
            self.current_note = Some(note);
        }
    }
}
impl EditUi for Select {
    fn edit_ui(&mut self, ui: &mut egui::Ui, indent: usize) {
        edit_field_vec(ui, indent, "Notes", &mut self.notes);
    }
}

trait_enum!(Generator -> dyn GeneratorTrait, Chord, Random, Select);

impl Default for Generator {
    fn default() -> Self {
        Generator::Random(Default::default())
    }
}
impl EditField for Generator {
    fn field_value(&mut self, ui: &mut egui::Ui) {
        self.enum_value_combo_box(ui);
    }
    // fn field_indicator(&mut self, _ui: &mut egui::Ui) {}
    fn field_children(&mut self, ui: &mut egui::Ui, indent: usize) {
        self.enum_children(ui, indent);
    }
}
