use std::ops::RangeInclusive;

use serde::{Deserialize, Serialize};

#[macro_export]
macro_rules! enum_combo_box {
    ($ui:expr, $value:expr, $enum:ident $(, $variant:ident)+) => {
        egui::ComboBox::from_id_salt($ui.next_auto_id())
            .selected_text(format!("{:?}", $value))
            .show_ui($ui, |ui| {
                $(ui.selectable_value(&mut $value, $enum::$variant, stringify!($variant));)+
            })
    };
}

/// Display UI to edit the properties of this object.
pub trait EditUi {
    fn edit_ui(&mut self, ui: &mut egui::Ui, indent: usize);
}
/// UI components to edit this object as a field.
pub trait EditField {
    fn field_value(&mut self, ui: &mut egui::Ui);
    fn field_indicator(&mut self, _ui: &mut egui::Ui) {}
    fn field_children(&mut self, _ui: &mut egui::Ui, _indent: usize) {}
}

impl EditField for f32 {
    fn field_value(&mut self, ui: &mut egui::Ui) {
        field_value_slider(ui, self, 0.0..=1.0);
    }
}
impl EditField for String {
    fn field_value(&mut self, ui: &mut egui::Ui) {
        field_value_text(ui, self);
    }
}

#[derive(Serialize, Deserialize, Default, Clone)]
#[serde(from = "String", into = "String")]
pub struct StringField {
    value: String,
    edit: String,
}

impl From<String> for StringField {
    fn from(value: String) -> Self {
        StringField {
            value: value.clone(),
            edit: value,
        }
    }
}
impl From<StringField> for String {
    fn from(value: StringField) -> Self {
        value.value
    }
}
impl StringField {
    pub fn value(&self) -> &str {
        &self.value
    }
}
impl EditField for StringField {
    fn field_value(&mut self, ui: &mut egui::Ui) {
        if field_value_text(ui, &mut self.edit).lost_focus() {
            let edit = self.edit.trim();
            if edit.is_empty() {
                self.edit = self.value.clone();
            } else {
                self.value = edit.to_string();
                self.edit = edit.to_string();
            }
        }
    }
}

pub fn edit_field(ui: &mut egui::Ui, indent: usize, name: &str, field: &mut impl EditField) {
    ui.horizontal(|ui| {
        if indent > 0 {
            ui.add_space(indent as f32 * ui.style().spacing.indent);
        }
        ui.label(name);
    });
    field.field_value(ui);
    field.field_indicator(ui);
    ui.end_row();
    field.field_children(ui, indent + 1);
}
pub fn edit_field_custom<R, F>(ui: &mut egui::Ui, indent: usize, name: &str, f: F)
where
    F: FnOnce(&mut egui::Ui) -> R,
{
    ui.horizontal(|ui| {
        if indent > 0 {
            ui.add_space(indent as f32 * ui.style().spacing.indent);
        }
        ui.label(name);
    });
    f(ui);
    ui.end_row();
}
pub fn edit_field_vec<T: EditField + Default>(ui: &mut egui::Ui, indent: usize, name: &str, vec: &mut Vec<T>) {
    edit_field_custom(ui, indent, name, |ui| {
        ui.horizontal(|ui| {
            if ui.button("\u{2795}").clicked() {
                // Add
                vec.push(T::default());
            }
            if ui.button("\u{2796}").clicked() && vec.len() > 1 {
                // Remove
                vec.pop();
            }
        });
    });
    for (index, value) in vec.iter_mut().enumerate() {
        edit_field(ui, indent + 1, &(index + 1).to_string(), value);
    }
}

pub fn field_value_checkbox(ui: &mut egui::Ui, value: &mut bool) -> egui::Response {
    ui.add(egui::Checkbox::without_text(value))
}
pub fn field_value_drag<T: egui::emath::Numeric>(ui: &mut egui::Ui, value: &mut T) -> egui::Response {
    ui.add(egui::DragValue::new(value).speed(0.1))
}
pub fn field_value_drag_binary<T: egui::emath::Numeric>(ui: &mut egui::Ui, value: &mut T) -> egui::Response {
    ui.add(egui::DragValue::new(value).binary(1, true).speed(0.1))
}
pub fn field_value_slider<T: egui::emath::Numeric>(
    ui: &mut egui::Ui,
    value: &mut T,
    range: RangeInclusive<T>,
) -> egui::Response {
    ui.add(egui::Slider::new(value, range))
}
pub fn field_value_text(ui: &mut egui::Ui, value: &mut String) -> egui::Response {
    ui.add(egui::TextEdit::singleline(value))
}

pub fn field_grid() -> egui::Grid {
    egui::Grid::new("grid").num_columns(3).spacing([8.0, 8.0]).striped(true)
}
