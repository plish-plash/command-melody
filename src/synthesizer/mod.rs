pub mod sample;
mod waveform;

use serde::{Deserialize, Serialize};

use self::waveform::Waveform;
use crate::{gui::*, trait_enum};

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
