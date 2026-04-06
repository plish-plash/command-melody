pub mod poly;
pub mod sample;
mod waveform;

use midly::{
    MetaMessage, MidiMessage, Track, TrackEvent, TrackEventKind,
    num::{u7, u28},
};
use serde::{Deserialize, Serialize};

use self::{poly::PolyInstrument, sample::SamplePlayer};
use crate::{
    gui::*,
    note::{Note, NoteContext},
    song::SongConfig,
    trait_enum,
};

pub struct ExportContext {
    tracks: Vec<Track<'static>>,
    delta: u28,
}

impl ExportContext {
    pub fn new(step_time: f32, steps_per_beat: u32, track_count: usize) -> Self {
        let mut track = Track::new();
        let micros_per_beat = (step_time * 1e6) as u32 * steps_per_beat;
        track.push(TrackEvent {
            delta: 0.into(),
            kind: TrackEventKind::Meta(MetaMessage::Tempo(micros_per_beat.into())),
        });
        let mut tracks = vec![track];
        tracks.resize(track_count, Track::new());
        ExportContext {
            tracks,
            delta: 0.into(),
        }
    }
    pub fn push_event(&mut self, track: usize, event: TrackEventKind<'static>) {
        self.tracks[track].push(TrackEvent {
            delta: self.delta,
            kind: event,
        });
        self.delta = 0.into();
    }
    pub fn step(&mut self) {
        self.delta += 1.into();
    }
    pub fn finish(mut self) -> Vec<Track<'static>> {
        for track in self.tracks.iter_mut() {
            track.push(TrackEvent {
                delta: 0.into(),
                kind: TrackEventKind::Meta(MetaMessage::EndOfTrack),
            });
        }
        self.tracks
    }
}

#[derive(Default)]
pub struct InstrumentNotes {
    current_notes: Vec<Note>,
    note_on_events: Vec<Note>,
    note_off_events: Vec<Note>,
}

impl InstrumentNotes {
    pub fn note_on(&mut self, note: Note) {
        self.note_on_events.push(note);
        self.current_notes.push(note);
    }
    #[allow(unused)]
    pub fn note_off(&mut self, note: Note) {
        self.note_off_events.push(note);
        if let Some(index) = self.current_notes.iter().position(|n| *n == note) {
            self.current_notes.swap_remove(index);
        }
    }
    pub fn all_off(&mut self) -> bool {
        let has_notes = !self.current_notes.is_empty();
        for note in self.current_notes.drain(..) {
            self.note_off_events.push(note);
        }
        has_notes
    }
    pub fn clear_events(&mut self) {
        self.note_on_events.clear();
        self.note_off_events.clear();
    }
    pub fn export_midi_events(&self, config: &SongConfig, note_context: &NoteContext, track: usize) {
        const VELOCITY: u7 = u7::new(100);
        if let Some(export_context) = config.export_context.borrow_mut().as_mut() {
            for note in self.note_off_events.iter() {
                if let Ok(key) = note_context.resolve(config, *note).try_into() {
                    let message = MidiMessage::NoteOff { key, vel: VELOCITY };
                    export_context.push_event(
                        track,
                        TrackEventKind::Midi {
                            channel: 0.into(),
                            message,
                        },
                    );
                }
            }
            for note in self.note_on_events.iter() {
                if let Ok(key) = note_context.resolve(config, *note).try_into() {
                    let message = MidiMessage::NoteOn { key, vel: VELOCITY };
                    export_context.push_event(
                        track,
                        TrackEventKind::Midi {
                            channel: 0.into(),
                            message,
                        },
                    );
                }
            }
        }
    }
}
impl std::fmt::Display for InstrumentNotes {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?}", self.current_notes)
    }
}

pub trait InstrumentTrait {
    fn step(&mut self, config: &SongConfig, notes: &mut InstrumentNotes, note_context: &NoteContext);
    fn sample(&mut self, sample_time: f32) -> f32;
}

trait_enum!(InstrumentEnum -> dyn InstrumentTrait, SamplePlayer, PolyInstrument);

impl Default for InstrumentEnum {
    fn default() -> Self {
        InstrumentEnum::PolyInstrument(Default::default())
    }
}
impl EditField for InstrumentEnum {
    fn field_value(&mut self, ui: &mut egui::Ui) {
        self.enum_value_combo_box(ui);
    }
    fn field_children(&mut self, ui: &mut egui::Ui, indent: usize) {
        self.enum_children(ui, indent);
    }
}

#[derive(Serialize, Deserialize, Default)]
pub struct Instrument {
    name: StringField,
    inner: InstrumentEnum,
}
impl Instrument {
    pub fn with_name(name: String) -> Self {
        Instrument {
            name: name.into(),
            inner: Default::default(),
        }
    }
    pub fn name(&self) -> &str {
        self.name.value()
    }
    pub fn step_and_export(
        &mut self,
        config: &SongConfig,
        notes: &mut InstrumentNotes,
        note_context: &NoteContext,
        channel: usize,
    ) {
        notes.export_midi_events(config, note_context, channel);
        self.step(config, notes, note_context);
    }
}
impl InstrumentTrait for Instrument {
    fn step(&mut self, config: &SongConfig, notes: &mut InstrumentNotes, note_context: &NoteContext) {
        self.inner.step(config, notes, note_context);
    }
    fn sample(&mut self, sample_time: f32) -> f32 {
        self.inner.sample(sample_time)
    }
}
impl EditUi for Instrument {
    fn edit_ui(&mut self, ui: &mut egui::Ui, indent: usize) {
        edit_field(ui, indent, "Name", &mut self.name);
        edit_field(ui, indent, "Instrument", &mut self.inner);
    }
}
