use std::{
    cell::RefCell,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU32, Ordering},
    },
};

use cpal::{
    FromSample, SizedSample, Stream,
    traits::{DeviceTrait, StreamTrait},
};
use midly::Smf;
use serde::{Deserialize, Serialize};

use crate::{
    generator::{
        Generator,
        rhythm::{Rhythm, RhythmSkipFirst, RhythmTrait},
    },
    gui::*,
    instrument::{ExportContext, Instrument, InstrumentNotes, InstrumentTrait},
    note::*,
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
    if ui.add(egui::Button::new("Play").selected(playing)).clicked() {
        PLAYING.store(!playing, Ordering::Relaxed);
    }
}

#[derive(Serialize, Deserialize)]
pub struct SongPart {
    name: String,
    length: usize,
}

impl Default for SongPart {
    fn default() -> Self {
        SongPart {
            name: String::new(),
            length: 1,
        }
    }
}
impl EditField for SongPart {
    fn field_value(&mut self, _ui: &mut egui::Ui) {}
    fn field_children(&mut self, ui: &mut egui::Ui, indent: usize) {
        edit_field_custom(ui, indent, "Name", |ui| field_value_text(ui, &mut self.name));
        edit_field_custom(ui, indent, "Length", |ui| field_value_drag(ui, &mut self.length));
    }
}

#[derive(Serialize, Deserialize)]
pub struct SongConfig {
    step_time: f32,
    scale: NoteScale,
    chords: Vec<ScaleChord>,
    chord_rhythm: RhythmSkipFirst,
    song_parts: Vec<SongPart>,
    pub looping: bool,
    #[serde(skip)]
    chord_index: usize,
    #[serde(skip)]
    part_counter: usize,
    #[serde(skip)]
    part_index: usize,
    #[serde(skip)]
    pub export_context: RefCell<Option<ExportContext>>,
    #[serde(skip)]
    export_finished: bool,
}

impl Default for SongConfig {
    fn default() -> Self {
        let chord_rhythm = Rhythm::divide(16).into();
        SongConfig {
            step_time: 0.5 / (Self::STEPS_PER_BEAT as f32),
            scale: Default::default(),
            chords: vec![Default::default()],
            chord_rhythm,
            song_parts: Vec::new(),
            looping: false,
            chord_index: 0,
            part_counter: 0,
            part_index: 0,
            export_context: RefCell::new(None),
            export_finished: false,
        }
    }
}
impl SongConfig {
    const STEPS_PER_BEAT: u32 = 4;
    fn reset(&mut self) {
        self.chord_rhythm.reset();
        self.chord_index = 0;
        self.part_index = 0;
    }
    fn step(&mut self) {
        let mut is_exporting = false;
        if let Some(export_context) = self.export_context.borrow_mut().as_mut() {
            is_exporting = true;
            export_context.step();
        }
        if self.chord_rhythm.next() {
            self.chord_index += 1;
            if self.chord_index >= self.chords.len() {
                self.chord_index = 0;
                self.part_counter += 1;
                while self.part_counter >= self.current_part().map(|part| part.length).unwrap_or(1) {
                    self.part_counter = 0;
                    self.part_index += 1;
                }
                if self.part_index >= self.song_parts.len() {
                    self.export_finished = true;
                    if !is_exporting && self.looping {
                        self.part_index = 0;
                    }
                }
            }
        }
    }
    pub fn scale(&self) -> &NoteScale {
        &self.scale
    }
    pub fn current_chord(&self) -> &ScaleChord {
        &self.chords[self.chord_index]
    }
    pub fn current_part(&self) -> Option<&SongPart> {
        self.song_parts.get(self.part_index)
    }
}
impl EditUi for SongConfig {
    fn edit_ui(&mut self, ui: &mut egui::Ui, indent: usize) {
        // TODO bpm
        edit_field(ui, indent, "Scale", &mut self.scale);
        edit_field_vec(ui, indent, "Chords", &mut self.chords);
        edit_field(ui, indent, "Chord Rhythm", &mut self.chord_rhythm);
        edit_field_vec(ui, indent, "Parts", &mut self.song_parts);
    }
}

pub trait ActiveDurationTrait {
    fn is_active(&self, config: &SongConfig) -> bool;
}

#[derive(Serialize, Deserialize, Default)]
pub struct Always;

impl ActiveDurationTrait for Always {
    fn is_active(&self, _config: &SongConfig) -> bool {
        true
    }
}
impl EditUi for Always {
    fn edit_ui(&mut self, _ui: &mut egui::Ui, _indent: usize) {}
}

#[derive(Serialize, Deserialize, Default)]
pub struct DuringSong;

impl ActiveDurationTrait for DuringSong {
    fn is_active(&self, config: &SongConfig) -> bool {
        config.current_part().is_some()
    }
}
impl EditUi for DuringSong {
    fn edit_ui(&mut self, _ui: &mut egui::Ui, _indent: usize) {}
}

#[derive(Serialize, Deserialize)]
pub struct DuringChord(usize);

impl Default for DuringChord {
    fn default() -> Self {
        DuringChord(1)
    }
}
impl ActiveDurationTrait for DuringChord {
    fn is_active(&self, config: &SongConfig) -> bool {
        config.chord_index + 1 == self.0
    }
}
impl EditUi for DuringChord {
    fn edit_ui(&mut self, ui: &mut egui::Ui, indent: usize) {
        edit_field_custom(ui, indent, "Chord", |ui| field_value_drag(ui, &mut self.0));
        if self.0 < 1 {
            self.0 = 1;
        }
    }
}

#[derive(Serialize, Deserialize, Default)]
pub struct DuringPart(String);

impl ActiveDurationTrait for DuringPart {
    fn is_active(&self, config: &SongConfig) -> bool {
        let current_part = config.current_part().map_or("", |part| &part.name);
        self.0.split(',').any(|s| s.trim() == current_part)
    }
}
impl EditUi for DuringPart {
    fn edit_ui(&mut self, ui: &mut egui::Ui, indent: usize) {
        edit_field_custom(ui, indent, "Part", |ui| field_value_text(ui, &mut self.0));
    }
}

trait_enum!(ActiveDuration -> dyn ActiveDurationTrait, Always, DuringSong, DuringChord, DuringPart);

impl Default for ActiveDuration {
    fn default() -> Self {
        ActiveDuration::Always(Always)
    }
}
impl EditField for ActiveDuration {
    fn field_value(&mut self, ui: &mut egui::Ui) {
        self.enum_value_combo_box(ui);
    }
    fn field_children(&mut self, ui: &mut egui::Ui, indent: usize) {
        self.enum_children(ui, indent);
    }
}

#[derive(Serialize, Deserialize, Default)]
pub struct NoteGenerator {
    mute: bool,
    name: StringField,
    active: ActiveDuration,
    generator: Generator,
    send: NoteSend,
    #[serde(skip)]
    notes: InstrumentNotes,
}

impl NoteGenerator {
    pub fn name(&self) -> &str {
        self.name.value()
    }
    pub fn current_notes_ui(&mut self, ui: &mut egui::Ui) {
        if ui.add(egui::Button::new("Mute").selected(self.mute)).clicked() {
            self.mute = !self.mute;
        }
        ui.label(self.notes.to_string());
    }
    fn all_notes_off(&mut self, config: &SongConfig, instruments: &mut [Instrument]) {
        if self.notes.all_off() {
            self.send.send_notes(config, instruments, &mut self.notes);
        }
    }
    fn step(&mut self, config: &SongConfig, instruments: &mut [Instrument]) {
        self.notes.clear_events();
        if self.mute || !self.active.is_active(config) {
            self.all_notes_off(config, instruments);
        } else {
            self.generator.next(&mut self.notes);
            self.send.send_notes(config, instruments, &mut self.notes);
        }
    }
}
impl EditUi for NoteGenerator {
    fn edit_ui(&mut self, ui: &mut egui::Ui, indent: usize) {
        edit_field(ui, indent, "Name", &mut self.name);
        edit_field(ui, indent, "Active", &mut self.active);
        edit_field(ui, indent, "Generator", &mut self.generator);
        edit_field(ui, indent, "Send", &mut self.send);
    }
}

#[derive(Serialize, Deserialize, Default)]
pub struct Song {
    pub config: SongConfig,
    pub instruments: Vec<Instrument>,
    pub generators: Vec<NoteGenerator>,
    #[serde(skip)]
    step_elapsed: f32,
}

impl Song {
    pub fn add_instrument(&mut self) -> usize {
        let index = self.instruments.len();
        self.instruments
            .push(Instrument::with_name(format!("Inst{}", index + 1)));
        index
    }
    pub fn add_generator(&mut self) -> usize {
        let index = self.generators.len();
        self.generators.push(NoteGenerator {
            name: format!("Part{}", index + 1).into(),
            ..Default::default()
        });
        index
    }
    fn all_notes_off(&mut self) {
        for generator in self.generators.iter_mut() {
            generator.all_notes_off(&self.config, &mut self.instruments);
        }
    }
    pub fn reset(&mut self) {
        self.all_notes_off();
        self.config.reset();
        for generator in self.generators.iter_mut() {
            generator.generator.reset();
        }
    }
    fn step(&mut self) {
        self.config.step();
        for generator in self.generators.iter_mut() {
            generator.step(&self.config, &mut self.instruments);
        }
    }
    pub fn export(&mut self) -> Smf<'static> {
        PLAYING.store(false, Ordering::Relaxed);
        self.reset();
        *self.config.export_context.borrow_mut() = Some(ExportContext::new(
            self.config.step_time,
            SongConfig::STEPS_PER_BEAT,
            self.instruments.len(),
        ));
        self.config.export_finished = false;
        while !self.config.export_finished {
            self.step();
        }
        self.all_notes_off();
        let export_context = self.config.export_context.borrow_mut().take().unwrap();
        let tracks = export_context.finish();
        let steps_per_beat = (SongConfig::STEPS_PER_BEAT as u16).into();
        Smf {
            header: midly::Header {
                format: midly::Format::Parallel,
                timing: midly::Timing::Metrical(steps_per_beat),
            },
            tracks,
        }
    }
    fn sample(&mut self, sample_time: f32, playing: bool) -> f32 {
        if playing {
            self.step_elapsed += sample_time;
            if self.step_elapsed >= self.config.step_time {
                self.step_elapsed -= self.config.step_time;
                self.step();
            }
        } else {
            self.all_notes_off();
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
