use std::{
    ops::Deref,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU32, Ordering},
    },
};

use cpal::{
    FromSample, SizedSample, Stream,
    traits::{DeviceTrait, StreamTrait},
};
use serde::{Deserialize, Serialize};

use crate::{
    generator::{
        Generator,
        rhythm::{Rhythm, RhythmSkipFirst, RhythmTrait},
    },
    gui::*,
    note::*,
    synthesizer::{VoiceSynthesizer, VoiceSynthesizerTrait, sample::SamplePlayer},
    trait_enum,
};

type Error = Box<dyn std::error::Error>;

static SAMPLE_RATE: AtomicU32 = AtomicU32::new(0);
static PLAYING: AtomicBool = AtomicBool::new(true);

pub fn sample_rate() -> u32 {
    SAMPLE_RATE.load(Ordering::Relaxed)
}
pub(crate) fn set_sample_rate(sample_rate: u32) {
    SAMPLE_RATE.store(sample_rate, Ordering::Relaxed);
}
pub fn play_button(ui: &mut egui::Ui) {
    let playing = PLAYING.load(Ordering::Relaxed);
    let text = if playing { "Pause" } else { "Play" };
    if ui.button(text).clicked() {
        PLAYING.store(!playing, Ordering::Relaxed);
    }
}

#[derive(Serialize, Deserialize)]
pub struct SongConfig {
    step_time: f32,
    scale: NoteScale,
    chords: Vec<ScaleChord>,
    chord_rhythm: RhythmSkipFirst,
    #[serde(skip)]
    chord_index: usize,
}

impl Default for SongConfig {
    fn default() -> Self {
        let chord_rhythm = Rhythm::divide(16).into();
        SongConfig {
            step_time: 0.5 / 4.0,
            scale: Default::default(),
            chords: vec![Default::default()],
            chord_rhythm,
            chord_index: 0,
        }
    }
}
impl SongConfig {
    fn reset(&mut self) {
        self.chord_rhythm.reset();
        self.chord_index = 0;
    }
    fn step(&mut self) {
        if self.chord_rhythm.next() {
            self.chord_index += 1;
            self.chord_index %= self.chords.len();
        }
    }
    pub fn scale(&self) -> &NoteScale {
        &self.scale
    }
    pub fn current_chord(&self) -> &ScaleChord {
        &self.chords[self.chord_index]
    }
}
impl EditUi for SongConfig {
    fn edit_ui(&mut self, ui: &mut egui::Ui, indent: usize) {
        // TODO bpm
        edit_field(ui, indent, "Scale", &mut self.scale);
        edit_field_vec(ui, indent, "Chords", &mut self.chords);
        edit_field(ui, indent, "Chord Rhythm", &mut self.chord_rhythm);
    }
}

#[derive(Default)]
pub struct InstrumentNotes {
    pub(crate) note_on_events: Vec<Note>,
    pub(crate) note_off_events: Vec<Note>,
}

impl InstrumentNotes {
    pub fn note_on(&mut self, note: Note) {
        self.note_on_events.push(note);
    }
    pub fn note_off(&mut self, note: Note) {
        self.note_off_events.push(note);
    }
    fn clear(&mut self) {
        self.note_on_events.clear();
        self.note_off_events.clear();
    }
}

pub trait InstrumentTrait {
    fn step(&mut self, info: &SongConfig, notes: &mut InstrumentNotes, note_mode: NoteMode);
    fn sample(&mut self, sample_time: f32) -> f32;
}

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
    fn step(&mut self, info: &SongConfig, notes: &mut InstrumentNotes, note_mode: NoteMode) {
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
                    let frequency = note_mode.to_midi(info, note).frequency();
                    voice.note_on(note, frequency, true);
                    standby_index = None;
                    break;
                } else if voice.is_standby() && standby_index.is_none() {
                    standby_index = Some(index);
                }
            }
            if let Some(index) = standby_index {
                let frequency = note_mode.to_midi(info, note).frequency();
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
    pub fn name(&self) -> &str {
        self.name.value()
    }
}
impl InstrumentTrait for Instrument {
    fn step(&mut self, info: &SongConfig, notes: &mut InstrumentNotes, note_mode: NoteMode) {
        self.inner.step(info, notes, note_mode);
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

#[derive(Serialize, Deserialize, Default)]
pub struct SongPart {
    name: StringField,
    generator: Generator,
    send: NoteSend,
    #[serde(skip)]
    notes: InstrumentNotes,
}

impl SongPart {
    pub fn name(&self) -> &str {
        self.name.value()
    }
    fn step(&mut self, info: &SongConfig, instruments: &mut [Instrument]) {
        self.notes.clear();
        self.generator.next(&mut self.notes);
        self.send.send_notes(info, instruments, &mut self.notes);
    }
}
impl EditUi for SongPart {
    fn edit_ui(&mut self, ui: &mut egui::Ui, indent: usize) {
        edit_field(ui, indent, "Name", &mut self.name);
        edit_field(ui, indent, "Generator", &mut self.generator);
        edit_field(ui, indent, "Send", &mut self.send);
    }
}

#[derive(Serialize, Deserialize, Default)]
pub struct Song {
    pub config: SongConfig,
    pub instruments: Vec<Instrument>,
    pub parts: Vec<SongPart>,
    #[serde(skip)]
    step_elapsed: f32,
}

impl Song {
    pub fn add_instrument(&mut self) -> usize {
        let index = self.instruments.len();
        self.instruments.push(Instrument {
            name: format!("Inst{}", index + 1).into(),
            ..Default::default()
        });
        index
    }
    pub fn add_part(&mut self) -> usize {
        let index = self.parts.len();
        self.parts.push(SongPart {
            name: format!("Part{}", index + 1).into(),
            ..Default::default()
        });
        index
    }
    pub fn reset(&mut self) {
        self.config.reset();
        for part in self.parts.iter_mut() {
            part.generator.reset();
        }
    }
    fn sample(&mut self, sample_time: f32, playing: bool) -> f32 {
        if playing {
            self.step_elapsed += sample_time;
            if self.step_elapsed >= self.config.step_time {
                self.step_elapsed -= self.config.step_time;
                self.config.step();
                for part in self.parts.iter_mut() {
                    part.step(&self.config, &mut self.instruments);
                }
            }
        }
        let mut sample = 0.0;
        for instrument in self.instruments.iter_mut() {
            sample += instrument.sample(sample_time);
        }
        sample
    }
}

/// Creates and plays the audio output stream.
pub fn build_audio_stream<T>(
    device: cpal::Device,
    config: cpal::StreamConfig,
    song: Arc<Mutex<Song>>,
) -> Result<Stream, Error>
where
    T: SizedSample + FromSample<f32>,
{
    const GAIN: f32 = 0.25;
    let channels = config.channels as usize;
    let sample_time = 1.0 / (config.sample_rate as f32);
    let audio_callback = move |data: &mut [T], _: &cpal::OutputCallbackInfo| {
        let mut song = song.lock().unwrap();
        let playing = PLAYING.load(Ordering::Relaxed);
        for frame in data.chunks_mut(channels) {
            let output_sample: T = T::from_sample(song.sample(sample_time, playing) * GAIN);
            for frame_sample in frame.iter_mut() {
                *frame_sample = output_sample;
            }
        }
    };

    let stream = device.build_output_stream(
        &config,
        audio_callback,
        |err| {
            eprintln!("An error occurred on the audio stream: {}", err);
        },
        None,
    )?;
    stream.play()?;
    Ok(stream)
}
