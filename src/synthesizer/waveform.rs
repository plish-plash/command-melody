use serde::{Deserialize, Serialize};

use crate::{gui::*, trait_enum};

pub trait WaveformTrait {
    fn sample(&self, phase: f32, modulate: f32) -> f32;
}

#[derive(Serialize, Deserialize, Default)]
pub struct Sine;

impl WaveformTrait for Sine {
    fn sample(&self, phase: f32, _modulate: f32) -> f32 {
        use std::f32::consts::PI;
        (phase * 2.0 * PI).sin()
    }
}
impl EditUi for Sine {
    fn edit_ui(&mut self, _ui: &mut egui::Ui, _indent: usize) {}
}

#[derive(Serialize, Deserialize, Default)]
pub struct Triangle;

impl WaveformTrait for Triangle {
    fn sample(&self, phase: f32, _modulate: f32) -> f32 {
        if phase < 0.25 {
            phase * 4.0
        } else if phase < 0.75 {
            1.0 - ((phase - 0.25) * 4.0)
        } else {
            ((phase - 0.75) * 4.0) - 1.0
        }
    }
}
impl EditUi for Triangle {
    fn edit_ui(&mut self, _ui: &mut egui::Ui, _indent: usize) {}
}

#[derive(Serialize, Deserialize, Default)]
pub struct Sawtooth;

impl WaveformTrait for Sawtooth {
    fn sample(&self, phase: f32, _modulate: f32) -> f32 {
        if phase < 0.5 {
            phase * 2.0
        } else {
            ((phase - 0.5) * 2.0) - 1.0
        }
    }
}
impl EditUi for Sawtooth {
    fn edit_ui(&mut self, _ui: &mut egui::Ui, _indent: usize) {}
}

#[derive(Serialize, Deserialize)]
pub struct Harmonics {
    waveform: Box<Waveform>,
    count: usize,
    even: f32,
    odd: f32,
    falloff: f32,
}

impl Default for Harmonics {
    fn default() -> Self {
        Harmonics {
            waveform: Box::new(Waveform::Sine(Sine)),
            count: 8,
            even: 0.5,
            odd: 0.5,
            falloff: 1.0,
        }
    }
}
impl Harmonics {
    fn sample_harmonic(&self, phase: f32, modulate: f32, harmonic: usize) -> f32 {
        self.waveform.sample((phase * (harmonic + 1) as f32).fract(), modulate)
    }
}
impl WaveformTrait for Harmonics {
    fn sample(&self, phase: f32, modulate: f32) -> f32 {
        let mut value = 0.0;
        for harmonic in 0..=self.count {
            let falloff = 1.0 - ((harmonic as f32 / self.count as f32) * self.falloff);
            let gain = if harmonic == 0 {
                1.0
            } else if harmonic % 2 == 0 {
                self.odd * modulate
            } else {
                self.even * modulate
            };
            value += self.sample_harmonic(phase, modulate, harmonic) * gain * falloff;
        }
        value
    }
}
impl EditUi for Harmonics {
    fn edit_ui(&mut self, ui: &mut egui::Ui, indent: usize) {
        edit_field(ui, indent, "Waveform", self.waveform.as_mut());
        edit_field_custom(ui, indent, "Count", |ui| field_value_drag(ui, &mut self.count));
        edit_field(ui, indent, "Even", &mut self.even);
        edit_field(ui, indent, "Odd", &mut self.odd);
        edit_field(ui, indent, "Falloff", &mut self.falloff);
    }
}

#[derive(Serialize, Deserialize)]
pub struct Blend {
    waveform1: Box<Waveform>,
    waveform2: Box<Waveform>,
}

impl Default for Blend {
    fn default() -> Self {
        Blend {
            waveform1: Box::new(Waveform::Sawtooth(Sawtooth)),
            waveform2: Box::new(Waveform::Sine(Sine)),
        }
    }
}
impl WaveformTrait for Blend {
    fn sample(&self, phase: f32, modulate: f32) -> f32 {
        let w1 = self.waveform1.sample(phase, modulate) * modulate;
        let w2 = self.waveform2.sample(phase, 1.0 - modulate) * (1.0 - modulate);
        w1 + w2
    }
}
impl EditUi for Blend {
    fn edit_ui(&mut self, ui: &mut egui::Ui, indent: usize) {
        edit_field(ui, indent, "Waveform1", self.waveform1.as_mut());
        edit_field(ui, indent, "Waveform2", self.waveform2.as_mut());
    }
}

trait_enum!(Waveform -> dyn WaveformTrait, Sine, Triangle, Sawtooth, Harmonics, Blend);

impl Default for Waveform {
    fn default() -> Self {
        Waveform::Triangle(Default::default())
    }
}
impl EditField for Waveform {
    fn field_value(&mut self, ui: &mut egui::Ui) {
        self.enum_value_combo_box(ui);
    }
    fn field_indicator(&mut self, ui: &mut egui::Ui) {
        const PLOT_POINTS: usize = 32;
        let size = egui::Vec2::new(128.0, ui.available_height());
        let (response, painter) = ui.allocate_painter(size, egui::Sense::empty());
        painter.rect_filled(response.rect, 0, egui::Color32::BLACK);
        let mut points = Vec::with_capacity(PLOT_POINTS);
        for i in 0..PLOT_POINTS {
            let phase = i as f32 / (PLOT_POINTS - 1) as f32;
            let sample = ((self.sample(phase, 1.0) * 0.9) + 1.0) / 2.0;
            points.push(response.rect.min + (egui::Vec2::new(phase, sample) * size));
        }
        painter.line(points, egui::Stroke::new(1.0, egui::Color32::RED));
    }
    fn field_children(&mut self, ui: &mut egui::Ui, indent: usize) {
        self.enum_children(ui, indent);
    }
}
