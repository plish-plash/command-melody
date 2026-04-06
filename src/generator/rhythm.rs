use std::time::Instant;

use serde::{Deserialize, Serialize};

use crate::{enum_combo_box, gui::*, trait_enum};

pub trait RhythmTrait: Send {
    fn reset(&mut self);
    fn next(&mut self) -> bool;
}

#[derive(Serialize, Deserialize, Default)]
pub struct Always;

impl RhythmTrait for Always {
    fn reset(&mut self) {}
    fn next(&mut self) -> bool {
        true
    }
}
impl EditUi for Always {
    fn edit_ui(&mut self, _ui: &mut egui::Ui, _indent: usize) {}
}

#[derive(Serialize, Deserialize, Default)]
pub struct Never;

impl RhythmTrait for Never {
    fn reset(&mut self) {}
    fn next(&mut self) -> bool {
        false
    }
}
impl EditUi for Never {
    fn edit_ui(&mut self, _ui: &mut egui::Ui, _indent: usize) {}
}

#[derive(Serialize, Deserialize)]
pub struct Divide {
    divide: u32,
    rotate: u32,
    #[serde(skip)]
    counter: u32,
}

impl Default for Divide {
    fn default() -> Self {
        Divide {
            divide: 4,
            rotate: 0,
            counter: 0,
        }
    }
}
impl Divide {
    pub fn new(divide: u32) -> Self {
        Divide {
            divide,
            rotate: 0,
            counter: 0,
        }
    }
}
impl RhythmTrait for Divide {
    fn reset(&mut self) {
        self.counter = 0;
    }
    fn next(&mut self) -> bool {
        let on = self.counter == self.rotate;
        self.counter += 1;
        self.counter %= self.divide;
        on
    }
}
impl EditUi for Divide {
    fn edit_ui(&mut self, ui: &mut egui::Ui, indent: usize) {
        edit_field_custom(ui, indent, "Divide", |ui| field_value_drag(ui, &mut self.divide));
        edit_field_custom(ui, indent, "Rotate", |ui| field_value_drag(ui, &mut self.rotate));
        if self.divide < 1 {
            self.divide = 1;
        }
        if self.rotate >= self.divide {
            self.rotate = self.divide - 1;
        }
    }
}

#[derive(Serialize, Deserialize)]
pub struct Euclidean {
    length: u32,
    events: u32,
    rotate: u32,
    #[serde(skip)]
    counter: u32,
}

impl Default for Euclidean {
    fn default() -> Self {
        Euclidean {
            length: 4,
            events: 1,
            rotate: 0,
            counter: 0,
        }
    }
}
impl RhythmTrait for Euclidean {
    fn reset(&mut self) {
        self.counter = 0;
    }
    fn next(&mut self) -> bool {
        let interval = self.length.div_ceil(self.events);
        let counter = if self.counter >= self.rotate {
            self.counter - self.rotate
        } else {
            self.length + self.counter - self.rotate
        };
        let on = counter % interval == 0;
        self.counter += 1;
        self.counter %= self.length;
        on
    }
}
impl EditUi for Euclidean {
    fn edit_ui(&mut self, ui: &mut egui::Ui, indent: usize) {
        edit_field_custom(ui, indent, "Length", |ui| field_value_drag(ui, &mut self.length));
        edit_field_custom(ui, indent, "Events", |ui| field_value_drag(ui, &mut self.events));
        edit_field_custom(ui, indent, "Rotate", |ui| field_value_drag(ui, &mut self.rotate));
        if self.length < 1 {
            self.length = 1;
        }
        if self.events > self.length {
            self.events = self.length;
        }
        if self.rotate >= self.length {
            self.rotate = self.length - 1;
        }
    }
}

#[derive(Serialize, Deserialize, Debug, Default, Clone, Copy, PartialEq, Eq)]
enum BinaryOperation {
    #[default]
    Add,
    Multiply,
    LShift,
    RShift,
}

#[derive(Serialize, Deserialize)]
pub struct Binary {
    bits: u32,
    msb_first: bool,
    start: u32,
    operation: BinaryOperation,
    operand: u32,
    #[serde(skip)]
    value: Option<u32>,
    #[serde(skip)]
    current_bit: u32,
}

impl Default for Binary {
    fn default() -> Self {
        Binary {
            bits: 4,
            msb_first: true,
            start: 0b1000,
            operation: Default::default(),
            operand: 1,
            value: None,
            current_bit: 0,
        }
    }
}
impl RhythmTrait for Binary {
    fn reset(&mut self) {
        self.value = None;
        self.current_bit = 0;
    }
    fn next(&mut self) -> bool {
        let mut value = self.value.unwrap_or(self.start);
        let on = if self.msb_first {
            value & (1 << (self.bits - self.current_bit - 1)) != 0
        } else {
            value & (1 << self.current_bit) != 0
        };
        self.current_bit += 1;
        if self.current_bit >= self.bits {
            self.current_bit = 0;
            match self.operation {
                BinaryOperation::Add => value = value.wrapping_add(self.operand),
                BinaryOperation::Multiply => value = value.wrapping_mul(self.operand),
                BinaryOperation::LShift => value = value.rotate_left(self.operand),
                BinaryOperation::RShift => value = value.rotate_right(self.operand),
            }
            if self.bits < 32 {
                value &= (1 << self.bits) - 1;
            }
        }
        self.value = Some(value);
        on
    }
}
impl EditUi for Binary {
    fn edit_ui(&mut self, ui: &mut egui::Ui, indent: usize) {
        edit_field_custom(ui, indent, "Bits", |ui| field_value_drag(ui, &mut self.bits));
        edit_field_custom(ui, indent, "MSB First", |ui| {
            field_value_checkbox(ui, &mut self.msb_first)
        });
        edit_field_custom(ui, indent, "Start", |ui| field_value_drag_binary(ui, &mut self.start));
        edit_field_custom(ui, indent, "Operation", |ui| {
            enum_combo_box!(ui, self.operation, BinaryOperation, Add, Multiply, LShift, RShift)
        });
        edit_field_custom(ui, indent, "Operand", |ui| {
            field_value_drag_binary(ui, &mut self.operand)
        });
        self.bits = self.bits.clamp(1, 32);
    }
}

#[derive(Serialize, Deserialize)]
pub struct Chance {
    probs: Vec<f32>,
    #[serde(skip)]
    counter: usize,
}

impl Default for Chance {
    fn default() -> Self {
        Chance {
            probs: vec![0.5],
            counter: 0,
        }
    }
}
impl RhythmTrait for Chance {
    fn reset(&mut self) {
        self.counter = 0;
    }
    fn next(&mut self) -> bool {
        let on = fastrand::f32() < self.probs[self.counter];
        self.counter += 1;
        self.counter %= self.probs.len();
        on
    }
}
impl EditUi for Chance {
    fn edit_ui(&mut self, ui: &mut egui::Ui, indent: usize) {
        edit_field_vec(ui, indent, "Probabilities", &mut self.probs);
    }
}

#[derive(Serialize, Deserialize)]
#[serde(transparent)]
pub struct Chain(Vec<Rhythm>);

impl Default for Chain {
    fn default() -> Self {
        Chain(vec![Default::default()])
    }
}
impl RhythmTrait for Chain {
    fn reset(&mut self) {
        for rhythm in self.0.iter_mut() {
            rhythm.reset();
        }
    }
    fn next(&mut self) -> bool {
        for rhythm in self.0.iter_mut() {
            if !rhythm.next() {
                return false;
            }
        }
        true
    }
}
impl EditUi for Chain {
    fn edit_ui(&mut self, ui: &mut egui::Ui, indent: usize) {
        edit_field_vec(ui, indent, "Rhythms", &mut self.0);
    }
}

#[derive(Serialize, Deserialize)]
pub struct Cycle {
    rhythms: Vec<Rhythm>,
    cycle: Box<RhythmSkipFirst>,
    #[serde(skip)]
    index: usize,
}

impl Default for Cycle {
    fn default() -> Self {
        Cycle {
            rhythms: vec![Default::default()],
            cycle: Default::default(),
            index: 0,
        }
    }
}
impl RhythmTrait for Cycle {
    fn reset(&mut self) {
        for rhythm in self.rhythms.iter_mut() {
            rhythm.reset();
        }
        self.cycle.reset();
        self.index = 0;
    }
    fn next(&mut self) -> bool {
        if self.cycle.next() {
            self.index += 1;
            self.index %= self.rhythms.len();
        }
        self.rhythms[self.index].next()
    }
}
impl EditUi for Cycle {
    fn edit_ui(&mut self, ui: &mut egui::Ui, indent: usize) {
        edit_field_vec(ui, indent, "Rhythms", &mut self.rhythms);
        edit_field(ui, indent, "Cycle", self.cycle.as_mut());
    }
}

trait_enum!(RhythmEnum -> dyn RhythmTrait, Always, Never, Divide, Euclidean, Binary, Chance, Chain, Cycle);

impl Default for RhythmEnum {
    fn default() -> Self {
        RhythmEnum::Divide(Default::default())
    }
}

#[derive(Serialize, Deserialize, Default)]
#[serde(transparent)]
pub struct Rhythm {
    inner: RhythmEnum,
    #[serde(skip)]
    last_trigger_time: Option<Instant>,
}

impl Rhythm {
    pub fn always() -> Self {
        Rhythm {
            inner: RhythmEnum::Always(Always),
            last_trigger_time: None,
        }
    }
    pub fn divide(divide: u32) -> Self {
        Rhythm {
            inner: RhythmEnum::Divide(Divide::new(divide)),
            last_trigger_time: None,
        }
    }
}
impl RhythmTrait for Rhythm {
    fn reset(&mut self) {
        self.inner.reset();
    }
    fn next(&mut self) -> bool {
        if self.inner.next() {
            self.last_trigger_time = Some(Instant::now());
            true
        } else {
            false
        }
    }
}
impl EditField for Rhythm {
    fn field_value(&mut self, ui: &mut egui::Ui) {
        self.inner.enum_value_combo_box(ui);
    }
    fn field_indicator(&mut self, ui: &mut egui::Ui) {
        let size = egui::Vec2::new(64.0, ui.available_height());
        let (response, painter) = ui.allocate_painter(size, egui::Sense::empty());
        let time_since_trigger = self
            .last_trigger_time
            .map(|time| time.elapsed().as_secs_f32())
            .unwrap_or(1.0);
        let color = egui::Color32::YELLOW.lerp_to_gamma(egui::Color32::BLACK, (time_since_trigger * 4.0).min(1.0));
        painter.rect_filled(response.rect, 0, color);
    }
    fn field_children(&mut self, ui: &mut egui::Ui, indent: usize) {
        self.inner.enum_children(ui, indent);
    }
}

#[derive(Serialize, Deserialize, Default)]
#[serde(transparent)]
pub struct RhythmSkipFirst {
    inner: Rhythm,
    #[serde(skip)]
    after: bool,
}

impl From<Rhythm> for RhythmSkipFirst {
    fn from(value: Rhythm) -> Self {
        RhythmSkipFirst {
            inner: value,
            after: false,
        }
    }
}
impl RhythmTrait for RhythmSkipFirst {
    fn reset(&mut self) {
        self.inner.reset();
        self.after = false;
    }
    fn next(&mut self) -> bool {
        let value = self.inner.next() && self.after;
        self.after = true;
        value
    }
}
impl EditField for RhythmSkipFirst {
    fn field_value(&mut self, ui: &mut egui::Ui) {
        self.inner.field_value(ui);
    }
    fn field_indicator(&mut self, ui: &mut egui::Ui) {
        self.inner.field_indicator(ui);
    }
    fn field_children(&mut self, ui: &mut egui::Ui, indent: usize) {
        self.inner.field_children(ui, indent);
    }
}
