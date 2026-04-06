use std::{ops::Range, str::FromStr};

use midly::num::u7;
use serde::{Deserialize, Serialize};

use crate::{
    enum_combo_box,
    gui::*,
    instrument::{Instrument, InstrumentNotes},
    song::SongConfig,
    trait_enum,
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct MidiNote(u32);

impl MidiNote {
    pub fn name(&self) -> &'static str {
        match self.0 % 12 {
            0 => "C",
            1 => "Db",
            2 => "D",
            3 => "Eb",
            4 => "E",
            5 => "F",
            6 => "Gb",
            7 => "G",
            8 => "Ab",
            9 => "A",
            10 => "Bb",
            11 => "B",
            _ => unreachable!(),
        }
    }
    pub fn frequency(&self) -> f32 {
        440.0 * (2.0_f32).powf((self.0 as f32 - 69.0) / 12.0)
    }
    fn add_octave(&self, octave: i32) -> Self {
        MidiNote(self.0.wrapping_add_signed(octave * 12))
    }
}
impl FromStr for MidiNote {
    type Err = &'static str;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let (note, octave) = if s.ends_with(|ch: char| ch.is_ascii_digit()) {
            let (note, octave) = s.split_at(s.len() - 1);
            (note, octave.parse().unwrap())
        } else {
            (s, 5)
        };
        let note = match note {
            "C" => 0,
            "C#" | "Db" => 1,
            "D" => 2,
            "D#" | "Eb" => 3,
            "E" => 4,
            "F" => 5,
            "F#" | "Gb" => 6,
            "G" => 7,
            "G#" | "Ab" => 8,
            "A" => -3,
            "A#" | "Bb" => -2,
            "B" => -1,
            _ => return Err("invalid note name"),
        };
        Ok(MidiNote(((octave * 12) + note) as u32))
    }
}
impl TryFrom<MidiNote> for u7 {
    type Error = ();
    fn try_from(value: MidiNote) -> Result<Self, Self::Error> {
        u7::try_from(value.0.try_into().map_err(|_| ())?).ok_or(())
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
enum ScaleMode {
    Major,
    Minor,
}

impl ScaleMode {
    const MAJOR_INTERVALS: [i32; 7] = [0, 2, 4, 5, 7, 9, 11];
    const MINOR_INTERVALS: [i32; 7] = [0, 2, 3, 5, 7, 8, 10];
    fn semitones(&self, i: i32) -> i32 {
        let mut octave = i / 7;
        let mut index = i % 7;
        if i < 0 {
            octave -= 1;
            if index < 0 {
                index += 7;
            }
        }
        let intervals = match self {
            ScaleMode::Major => &Self::MAJOR_INTERVALS,
            ScaleMode::Minor => &Self::MINOR_INTERVALS,
        };
        (octave * 12) + intervals[index as usize]
    }
}

#[derive(Serialize, Deserialize)]
pub struct NoteScale {
    root: i32,
    mode: ScaleMode,
}

impl Default for NoteScale {
    fn default() -> Self {
        Self {
            root: 60,
            mode: ScaleMode::Major,
        }
    }
}
impl NoteScale {
    fn to_midi(&self, note: i32) -> MidiNote {
        MidiNote((self.root + self.mode.semitones(note)) as u32)
    }
}
impl EditField for NoteScale {
    fn field_value(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(self.to_midi(0).name()); // TODO make editable
            enum_combo_box!(ui, self.mode, ScaleMode, Major, Minor);
        });
    }
}

#[derive(Serialize, Deserialize)]
pub struct ScaleChord {
    root: i32,
    size: usize,
}

impl Default for ScaleChord {
    fn default() -> Self {
        ScaleChord { root: 0, size: 3 }
    }
}
impl ScaleChord {
    fn to_midi(&self, scale: &NoteScale, note: i32) -> MidiNote {
        let size = self.size as i32;
        let mut octave = note / size;
        let mut index = note % size;
        if note < 0 {
            octave -= 1;
            if index < 0 {
                index += size;
            }
        }
        scale.to_midi(self.root + (index * 2)).add_octave(octave)
    }
}
impl EditField for ScaleChord {
    fn field_value(&mut self, _ui: &mut egui::Ui) {}
    fn field_children(&mut self, ui: &mut egui::Ui, indent: usize) {
        edit_field_custom(ui, indent + 1, "Root", |ui| field_value_drag(ui, &mut self.root));
        edit_field_custom(ui, indent + 1, "Size", |ui| {
            field_value_slider(ui, &mut self.size, 1..=8)
        });
    }
}

#[derive(Serialize, Deserialize, Default, Clone, Copy, PartialEq, Eq)]
#[serde(transparent)]
pub struct Note(i32);

impl From<i32> for Note {
    fn from(value: i32) -> Self {
        Note(value)
    }
}
impl From<Note> for i32 {
    fn from(value: Note) -> Self {
        value.0
    }
}
impl std::fmt::Debug for Note {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}
impl EditField for Note {
    fn field_value(&mut self, ui: &mut egui::Ui) {
        field_value_drag(ui, &mut self.0);
    }
}

#[derive(Serialize, Deserialize)]
#[serde(transparent)]
pub struct NoteRange(Range<i32>);

impl NoteRange {
    pub fn random_note(&self) -> Note {
        if self.0.is_empty() {
            Note(self.0.start)
        } else {
            Note(fastrand::i32(self.0.clone()))
        }
    }
    #[allow(unused)]
    pub fn clamp(&self, value: i32) -> i32 {
        value.clamp(self.0.start, self.0.end)
    }
    pub fn wrap(&self, value: i32) -> i32 {
        let range = self.0.end - self.0.start;
        if range > 0 {
            self.0.start + ((value - self.0.start) % range)
        } else {
            self.0.start
        }
    }
}
impl From<Range<i32>> for NoteRange {
    fn from(value: Range<i32>) -> Self {
        NoteRange(value)
    }
}
impl EditField for NoteRange {
    fn field_value(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.add(egui::DragValue::new(&mut self.0.start));
            ui.label(" to ");
            ui.add(egui::DragValue::new(&mut self.0.end));
        });
    }
}

#[derive(Serialize, Deserialize, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum NoteMode {
    #[default]
    Semitone,
    Scale,
    Chord,
}

#[derive(Serialize, Deserialize, Default)]
pub struct NoteContext {
    mode: NoteMode,
    octave: i32,
}

impl NoteContext {
    pub fn resolve(&self, config: &SongConfig, note: Note) -> MidiNote {
        let midi_note = match self.mode {
            NoteMode::Semitone => MidiNote((config.scale().root + note.0) as u32),
            NoteMode::Scale => config.scale().to_midi(note.0),
            NoteMode::Chord => config.current_chord().to_midi(config.scale(), note.0),
        };
        midi_note.add_octave(self.octave)
    }
}

pub trait NoteSendTrait {
    fn send_notes(&mut self, config: &SongConfig, instruments: &mut [Instrument], notes: &mut InstrumentNotes);
}

#[derive(Serialize, Deserialize, Default)]
pub struct NoSend;

impl NoteSendTrait for NoSend {
    fn send_notes(&mut self, _config: &SongConfig, _instruments: &mut [Instrument], _notes: &mut InstrumentNotes) {}
}
impl EditUi for NoSend {
    fn edit_ui(&mut self, _ui: &mut egui::Ui, _indent: usize) {}
}

#[derive(Serialize, Deserialize, Default)]
pub struct InstrumentSend {
    instrument: String,
    context: NoteContext,
}

impl NoteSendTrait for InstrumentSend {
    fn send_notes(&mut self, config: &SongConfig, instruments: &mut [Instrument], notes: &mut InstrumentNotes) {
        if let Some(index) = instruments.iter_mut().position(|inst| inst.name() == self.instrument) {
            instruments[index].step_and_export(config, notes, &self.context, index);
        }
    }
}
impl EditUi for InstrumentSend {
    fn edit_ui(&mut self, ui: &mut egui::Ui, indent: usize) {
        edit_field_custom(ui, indent, "Instrument", |ui| {
            field_value_text(ui, &mut self.instrument)
        });
        edit_field_custom(ui, indent, "Note Mode", |ui| {
            enum_combo_box!(ui, self.context.mode, NoteMode, Semitone, Scale, Chord)
        });
        edit_field_custom(ui, indent, "Octave", |ui| {
            field_value_drag(ui, &mut self.context.octave)
        });
    }
}

trait_enum!(NoteSend -> dyn NoteSendTrait, NoSend, InstrumentSend);

impl Default for NoteSend {
    fn default() -> Self {
        NoteSend::NoSend(NoSend)
    }
}
impl EditField for NoteSend {
    fn field_value(&mut self, ui: &mut egui::Ui) {
        self.enum_value_combo_box(ui);
    }
    fn field_children(&mut self, ui: &mut egui::Ui, indent: usize) {
        self.enum_children(ui, indent);
    }
}
