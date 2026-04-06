use std::ops::Deref;

use serde::{Deserialize, Serialize};

use crate::{
    gui::*,
    instrument::{InstrumentNotes, InstrumentTrait, waveform::Waveform},
    note::{Note, NoteContext},
    song::SongConfig,
    trait_enum,
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum InstrumentVoiceState {
    Standby,
    NoteOn(Note),
    NoteOff,
}

struct InstrumentVoice {
    state: InstrumentVoiceState,
    frequency: f32,
    phase: f32,
    time_on: f32,
    time_off: f32,
}

impl InstrumentVoice {
    const fn new() -> Self {
        InstrumentVoice {
            state: InstrumentVoiceState::Standby,
            frequency: 0.0,
            phase: 0.0,
            time_on: 0.0,
            time_off: 0.0,
        }
    }
    fn is_standby(&self) -> bool {
        self.state == InstrumentVoiceState::Standby
    }
    fn is_playing(&self, note: Note) -> bool {
        self.state == InstrumentVoiceState::NoteOn(note)
    }
    fn note_on(&mut self, note: Note, frequency: f32, restart: bool) {
        self.state = InstrumentVoiceState::NoteOn(note);
        self.frequency = frequency;
        if !restart {
            self.phase = 0.0;
        }
        self.time_on = 0.0;
        self.time_off = 0.0;
    }
    fn note_off(&mut self) {
        self.state = InstrumentVoiceState::NoteOff;
    }
    fn sample(&mut self, synth: &dyn VoiceSynthesizerTrait, sample_time: f32) -> f32 {
        if self.is_standby() {
            return 0.0;
        }
        let sample = synth.sample(self.phase, self.time_on, self.time_off);
        match self.state {
            InstrumentVoiceState::Standby => (),
            InstrumentVoiceState::NoteOn(_) => self.time_on += sample_time,
            InstrumentVoiceState::NoteOff => {
                self.time_off += sample_time;
                if !synth.is_tail(self.time_on, self.time_off) {
                    self.state = InstrumentVoiceState::Standby;
                }
            }
        }
        self.phase += self.frequency * sample_time;
        self.phase = self.phase.fract();
        sample
    }
}

struct InstrumentVoices([InstrumentVoice; 8]);

impl Default for InstrumentVoices {
    fn default() -> Self {
        InstrumentVoices([const { InstrumentVoice::new() }; 8])
    }
}

#[derive(Serialize, Deserialize, Default)]
pub struct PolyInstrument {
    synth: VoiceSynthesizer,
    #[serde(skip)]
    voices: InstrumentVoices,
}

impl InstrumentTrait for PolyInstrument {
    fn step(&mut self, config: &SongConfig, notes: &mut InstrumentNotes, note_context: &NoteContext) {
        for note in notes.note_off_events.drain(..) {
            for voice in self.voices.0.iter_mut() {
                if voice.is_playing(note) {
                    voice.note_off();
                    break;
                }
            }
        }
        for note in notes.note_on_events.drain(..) {
            let mut standby_index = None;
            for (index, voice) in self.voices.0.iter_mut().enumerate() {
                if voice.is_playing(note) {
                    let frequency = note_context.resolve(config, note).frequency();
                    voice.note_on(note, frequency, true);
                    standby_index = None;
                    break;
                } else if voice.is_standby() && standby_index.is_none() {
                    standby_index = Some(index);
                }
            }
            if let Some(index) = standby_index {
                let frequency = note_context.resolve(config, note).frequency();
                self.voices.0[index].note_on(note, frequency, false);
            }
        }
    }
    fn sample(&mut self, sample_time: f32) -> f32 {
        let mut sample = 0.0;
        for voice in self.voices.0.iter_mut() {
            sample += voice.sample(self.synth.deref(), sample_time);
        }
        sample
    }
}
impl EditUi for PolyInstrument {
    fn edit_ui(&mut self, ui: &mut egui::Ui, indent: usize) {
        edit_field(ui, indent, "Synth", &mut self.synth);
    }
}

pub trait VoiceSynthesizerTrait: Send {
    fn sample(&self, phase: f32, time_on: f32, time_off: f32) -> f32;
    fn is_tail(&self, time_on: f32, time_off: f32) -> bool;
}

#[derive(Serialize, Deserialize)]
pub struct Decay {
    gain: f32,
    decay_time: f32,
    waveform: Waveform,
}

impl Default for Decay {
    fn default() -> Self {
        Decay {
            gain: 0.5,
            decay_time: 1.0,
            waveform: Default::default(),
        }
    }
}
impl VoiceSynthesizerTrait for Decay {
    fn sample(&self, phase: f32, time_on: f32, time_off: f32) -> f32 {
        let time = time_on + time_off;
        if time >= self.decay_time {
            return 0.0;
        }
        let envelope = 1.0 - (time / self.decay_time);
        let sample = self.waveform.sample(phase, envelope);
        sample * envelope * self.gain
    }
    fn is_tail(&self, time_on: f32, time_off: f32) -> bool {
        time_on + time_off < self.decay_time
    }
}
impl EditUi for Decay {
    fn edit_ui(&mut self, ui: &mut egui::Ui, indent: usize) {
        edit_field_custom(ui, indent, "Gain", |ui| {
            field_value_slider(ui, &mut self.gain, 0.0..=1.0)
        });
        edit_field_custom(ui, indent, "Decay Time", |ui| {
            field_value_slider(ui, &mut self.decay_time, 0.0..=2.0)
        });
        edit_field(ui, indent, "Waveform", &mut self.waveform);
    }
}

#[derive(Serialize, Deserialize)]
pub struct SustainRelease {
    gain: f32,
    release_time: f32,
    waveform: Waveform,
}

impl Default for SustainRelease {
    fn default() -> Self {
        SustainRelease {
            gain: 0.5,
            release_time: 1.0,
            waveform: Default::default(),
        }
    }
}
impl VoiceSynthesizerTrait for SustainRelease {
    fn sample(&self, phase: f32, _time_on: f32, time_off: f32) -> f32 {
        if time_off >= self.release_time {
            return 0.0;
        }
        let envelope = 1.0 - (time_off / self.release_time);
        let sample = self.waveform.sample(phase, envelope);
        sample * envelope * self.gain
    }
    fn is_tail(&self, _time_on: f32, time_off: f32) -> bool {
        time_off < self.release_time
    }
}
impl EditUi for SustainRelease {
    fn edit_ui(&mut self, ui: &mut egui::Ui, indent: usize) {
        edit_field_custom(ui, indent, "Gain", |ui| {
            field_value_slider(ui, &mut self.gain, 0.0..=1.0)
        });
        edit_field_custom(ui, indent, "Release Time", |ui| {
            field_value_slider(ui, &mut self.release_time, 0.0..=2.0)
        });
        edit_field(ui, indent, "Waveform", &mut self.waveform);
    }
}

trait_enum!(VoiceSynthesizer -> dyn VoiceSynthesizerTrait, Decay, SustainRelease);

impl Default for VoiceSynthesizer {
    fn default() -> Self {
        VoiceSynthesizer::Decay(Default::default())
    }
}
impl EditField for VoiceSynthesizer {
    fn field_value(&mut self, ui: &mut egui::Ui) {
        self.enum_value_combo_box(ui);
    }
    fn field_children(&mut self, ui: &mut egui::Ui, indent: usize) {
        self.enum_children(ui, indent);
    }
}
