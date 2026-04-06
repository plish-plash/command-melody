use std::path::{Path, PathBuf};

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::{
    gui::*,
    instrument::{InstrumentNotes, InstrumentTrait},
    note::NoteContext,
    song::{SongConfig, sample_rate},
};

struct Sample(Vec<f32>);

impl Sample {
    fn load<P: AsRef<Path>>(filename: P, _sample_rate: u32) -> hound::Result<Self> {
        let reader = hound::WavReader::open(filename)?;
        // TODO resample if needed
        let spec = reader.spec();
        assert_eq!(spec.sample_format, hound::SampleFormat::Int);
        // assert_eq!(spec.sample_rate, sample_rate);
        assert_eq!(spec.bits_per_sample, 24);
        Ok(Sample(
            reader
                .into_samples::<i32>()
                .step_by(spec.channels as usize)
                .map(|s| (s.unwrap() as f32) / 8388608.0)
                .collect(),
        ))
    }
}

struct SampleState {
    sample: Sample,
    gain: f32,
    playing: bool,
    sample_index: usize,
}

impl SampleState {
    fn new(sample: Sample, gain: f32) -> Self {
        SampleState {
            sample,
            gain,
            playing: false,
            sample_index: 0,
        }
    }
}

#[derive(Default)]
pub struct SamplePlayer {
    path: String,
    error: Option<String>,
    samples: Vec<SampleState>,
}

impl SamplePlayer {
    fn load(&mut self) {
        fn load_samples(base_path: PathBuf) -> hound::Result<Vec<SampleState>> {
            let sample_rate = sample_rate();
            Ok(vec![
                SampleState::new(Sample::load(base_path.join("kick.wav"), sample_rate)?, 1.5),
                SampleState::new(Sample::load(base_path.join("snare.wav"), sample_rate)?, 1.9),
                SampleState::new(Sample::load(base_path.join("hh_closed.wav"), sample_rate)?, 1.2),
                SampleState::new(Sample::load(base_path.join("hh_open.wav"), sample_rate)?, 1.0),
                SampleState::new(Sample::load(base_path.join("rim.wav"), sample_rate)?, 2.0),
            ])
        }
        match load_samples(self.path.clone().into()) {
            Ok(samples) => {
                self.error = None;
                self.samples = samples;
            }
            Err(error) => {
                self.error = Some(error.to_string());
                self.samples.clear();
            }
        }
    }
}
impl Serialize for SamplePlayer {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(&self.path)
    }
}
impl<'de> Deserialize<'de> for SamplePlayer {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let path = String::deserialize(deserializer)?;
        let mut sample_player = SamplePlayer {
            path,
            error: None,
            samples: Vec::new(),
        };
        sample_player.load();
        Ok(sample_player)
    }
}
impl InstrumentTrait for SamplePlayer {
    fn step(&mut self, _config: &SongConfig, notes: &mut InstrumentNotes, _note_context: &NoteContext) {
        for note in notes.note_on_events.drain(..) {
            let note: i32 = note.into();
            if note >= 0 && note < self.samples.len() as i32 {
                let sample = &mut self.samples[note as usize];
                sample.playing = true;
                sample.sample_index = 0;
            }
        }
    }
    fn sample(&mut self, _sample_time: f32) -> f32 {
        let mut total = 0.0;
        for sample in self.samples.iter_mut() {
            if !sample.playing {
                continue;
            }
            total += sample.sample.0[sample.sample_index] * sample.gain;
            sample.sample_index += 1;
            if sample.sample_index >= sample.sample.0.len() {
                sample.playing = false;
            }
        }
        total
    }
}
impl EditField for SamplePlayer {
    fn field_value(&mut self, ui: &mut egui::Ui) {
        ui.add(egui::TextEdit::singleline(&mut self.path));
    }
    fn field_indicator(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            if ui.button("Load").clicked() {
                self.load();
            }
            if let Some(error) = self.error.as_ref() {
                ui.colored_label(egui::Color32::RED, error);
            } else {
                ui.label(format!("{} samples", self.samples.len()));
            }
        });
    }
}
impl EditUi for SamplePlayer {
    fn edit_ui(&mut self, ui: &mut egui::Ui, indent: usize) {
        edit_field(ui, indent, "Path", self);
    }
}
