pub mod rhythm;

use serde::{Deserialize, Serialize};

use self::rhythm::{Rhythm, RhythmTrait};
use crate::{
    gui::*,
    instrument::InstrumentNotes,
    note::{Note, NoteRange},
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
}

impl Default for Chord {
    fn default() -> Self {
        Chord {
            count: 3,
            rhythm: Default::default(),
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
        notes.all_off();
        for note in 0..self.count {
            let note = Note::from(note as i32);
            notes.note_on(note);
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
}

impl Default for Random {
    fn default() -> Self {
        Self {
            range: (0..4).into(),
            rhythm: Rhythm::always(),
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
        notes.all_off();
        notes.note_on(self.range.random_note());
    }
}
impl EditUi for Random {
    fn edit_ui(&mut self, ui: &mut egui::Ui, indent: usize) {
        edit_field(ui, indent, "Range", &mut self.range);
        edit_field(ui, indent, "Rhythm", &mut self.rhythm);
    }
}

#[derive(Serialize, Deserialize)]
pub struct Sequence {
    start: i32,
    multiply: i32,
    add: i32,
    wrap: NoteRange,
    rhythm: Rhythm,
    #[serde(skip)]
    value: Option<i32>,
}

impl Default for Sequence {
    fn default() -> Self {
        Self {
            start: 0,
            multiply: 2,
            add: 1,
            wrap: (0..7).into(),
            rhythm: Rhythm::always(),
            value: None,
        }
    }
}
impl GeneratorTrait for Sequence {
    fn reset(&mut self) {
        self.rhythm.reset();
        self.value = None;
    }
    fn next(&mut self, notes: &mut InstrumentNotes) {
        if !self.rhythm.next() {
            return;
        }
        let value = if let Some(value) = self.value {
            (value * self.multiply) + self.add
        } else {
            self.start
        };
        let value = self.wrap.wrap(value);
        self.value = Some(value);
        notes.all_off();
        notes.note_on(value.into());
    }
}
impl EditUi for Sequence {
    fn edit_ui(&mut self, ui: &mut egui::Ui, indent: usize) {
        edit_field_custom(ui, indent, "Start", |ui| field_value_drag(ui, &mut self.start));
        edit_field_custom(ui, indent, "Multiply", |ui| field_value_drag(ui, &mut self.multiply));
        edit_field_custom(ui, indent, "Add", |ui| field_value_drag(ui, &mut self.add));
        edit_field(ui, indent, "Wrap", &mut self.wrap);
        edit_field(ui, indent, "Rhythm", &mut self.rhythm);
    }
}

#[derive(Serialize, Deserialize, Default)]
struct NoteRhythm {
    note: Note,
    rhythm: Rhythm,
}

impl EditField for NoteRhythm {
    fn field_value(&mut self, _ui: &mut egui::Ui) {}
    fn field_children(&mut self, ui: &mut egui::Ui, indent: usize) {
        edit_field(ui, indent, "Note", &mut self.note);
        edit_field(ui, indent, "Rhythm", &mut self.rhythm);
    }
}

#[derive(Serialize, Deserialize, Default)]
pub struct Select {
    notes: Vec<NoteRhythm>,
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
            notes.all_off();
            notes.note_on(next_note);
        }
    }
}
impl EditUi for Select {
    fn edit_ui(&mut self, ui: &mut egui::Ui, indent: usize) {
        edit_field_vec(ui, indent, "Notes", &mut self.notes);
    }
}

trait_enum!(Generator -> dyn GeneratorTrait, Chord, Random, Sequence, Select);

impl Default for Generator {
    fn default() -> Self {
        Generator::Random(Default::default())
    }
}
impl EditField for Generator {
    fn field_value(&mut self, ui: &mut egui::Ui) {
        self.enum_value_combo_box(ui);
    }
    fn field_children(&mut self, ui: &mut egui::Ui, indent: usize) {
        self.enum_children(ui, indent);
    }
}
