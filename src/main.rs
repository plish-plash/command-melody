#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")] // hide console window on Windows in release

mod generator;
mod gui;
mod instrument;
mod note;
mod song;

use std::{
    fs::File,
    io::BufReader,
    ops::Deref,
    sync::{Arc, Mutex},
};

use cpal::{
    SampleFormat,
    traits::{DeviceTrait, HostTrait},
};

use crate::{
    gui::EditUi,
    song::{Song, build_audio_stream, play_button, set_sample_rate},
};

#[macro_export]
macro_rules! trait_enum {
    ($enum:ident -> $trait:ty $(, $variant:ident)+) => {
        #[derive(Serialize, Deserialize)]
        pub enum $enum {
            $($variant($variant),)+
        }
        impl std::ops::Deref for $enum {
            type Target = $trait;
            fn deref(&self) -> &Self::Target {
                match self {
                    $($enum::$variant(inner) => inner,)+
                }
            }
        }
        impl std::ops::DerefMut for $enum {
            fn deref_mut(&mut self) -> &mut Self::Target {
                match self {
                    $($enum::$variant(inner) => inner,)+
                }
            }
        }
        impl std::cmp::PartialEq for $enum {
            fn eq(&self, rhs: &Self) -> bool {
                match self {
                    $($enum::$variant(_) => matches!(rhs, $enum::$variant(_)),)+
                }
            }
        }
        impl $enum {
            pub fn enum_value_combo_box(&mut self, ui: &mut egui::Ui) {
                let text = match self {
                    $($enum::$variant(_) => stringify!($variant),)+
                };
                egui::ComboBox::from_id_salt(ui.next_auto_id())
                    .selected_text(text)
                    .show_ui(ui, |ui| {
                        $(ui.selectable_value(self, $enum::$variant(Default::default()), stringify!($variant));)+
                    });
            }
            pub fn enum_children(&mut self, ui: &mut egui::Ui, indent: usize) {
                match self {
                    $($enum::$variant(inner) => $crate::gui::EditUi::edit_ui(inner, ui, indent),)+
                }
            }
        }
    };
}

#[derive(Clone, Copy)]
enum Tab {
    Config,
    Instrument(usize),
    Generator(usize),
}

struct TabViewer {
    song: Arc<Mutex<Song>>,
    add_tabs: Vec<Tab>,
    remove_tabs: Vec<Tab>,
}

impl egui_dock::TabViewer for TabViewer {
    type Tab = Tab;
    fn title(&mut self, tab: &mut Self::Tab) -> egui::WidgetText {
        let song = self.song.lock().unwrap();
        match tab {
            Tab::Config => "Config".into(),
            Tab::Instrument(index) => song.instruments[*index].name().into(),
            Tab::Generator(index) => song.generators[*index].name().into(),
        }
    }
    fn ui(&mut self, ui: &mut egui::Ui, tab: &mut Self::Tab) {
        let mut song = self.song.lock().unwrap();
        match tab {
            Tab::Config => App::config_ui(ui, &mut song),
            Tab::Instrument(index) => App::instrument_ui(ui, &mut song, *index),
            Tab::Generator(index) => App::generator_ui(ui, &mut song, *index),
        }
    }
    fn add_popup(&mut self, ui: &mut egui::Ui, _surface: egui_dock::SurfaceIndex, _node: egui_dock::NodeIndex) {
        let button = |text| egui::Button::selectable(false, text).min_size(egui::Vec2::new(120.0, 18.0));
        if ui.add(button("Instrument")).clicked() {
            let mut song = self.song.lock().unwrap();
            let index = song.add_instrument();
            self.add_tabs.push(Tab::Instrument(index));
        }
        if ui.add(button("Generator")).clicked() {
            let mut song = self.song.lock().unwrap();
            let index = song.add_generator();
            self.add_tabs.push(Tab::Generator(index));
        }
    }
    fn on_close(&mut self, tab: &mut Self::Tab) -> egui_dock::tab_viewer::OnCloseResponse {
        self.remove_tabs.push(*tab);
        egui_dock::tab_viewer::OnCloseResponse::Close
    }
    fn is_closeable(&self, tab: &Self::Tab) -> bool {
        !matches!(tab, Tab::Config)
    }
    fn allowed_in_windows(&self, _tab: &mut Self::Tab) -> bool {
        false
    }
    fn scroll_bars(&self, _tab: &Self::Tab) -> [bool; 2] {
        [false, true]
    }
}

struct App {
    tree: egui_dock::DockState<Tab>,
    viewer: TabViewer,
}

impl App {
    pub fn new(_cc: &eframe::CreationContext<'_>, song: Arc<Mutex<Song>>) -> Self {
        let mut tabs = Vec::new();
        {
            let song = song.lock().unwrap();
            tabs.push(Tab::Config);
            for index in 0..song.instruments.len() {
                tabs.push(Tab::Instrument(index));
            }
            for index in 0..song.generators.len() {
                tabs.push(Tab::Generator(index));
            }
        }
        App {
            tree: egui_dock::DockState::new(tabs),
            viewer: TabViewer {
                song,
                add_tabs: Vec::new(),
                remove_tabs: Vec::new(),
            },
        }
    }
    fn config_ui(ui: &mut egui::Ui, song: &mut Song) {
        ui.horizontal(|ui| {
            play_button(ui);
            if ui.button("Restart").clicked() {
                song.reset();
            }
            if ui
                .add(egui::Button::new("Loop").selected(song.config.looping))
                .clicked()
            {
                song.config.looping = !song.config.looping;
            }
            ui.separator();
            if ui.button("Export MIDI").clicked() {
                const PATH: &str = "export.mid";
                let smf = song.export();
                if let Err(error) = smf.save(PATH) {
                    eprintln!("Error writing {}: {}", PATH, error);
                }
            }
        });
        ui.separator();
        gui::field_grid().show(ui, |ui| {
            song.config.edit_ui(ui, 0);
        });
    }
    fn instrument_ui(ui: &mut egui::Ui, song: &mut Song, index: usize) {
        gui::field_grid().show(ui, |ui| {
            song.instruments[index].edit_ui(ui, 0);
        });
    }
    fn generator_ui(ui: &mut egui::Ui, song: &mut Song, index: usize) {
        let generator = &mut song.generators[index];
        generator.current_notes_ui(ui);
        ui.separator();
        gui::field_grid().show(ui, |ui| {
            generator.edit_ui(ui, 0);
        });
    }
}
impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        for add_tab in self.viewer.add_tabs.drain(..) {
            self.tree.push_to_first_leaf(add_tab);
        }
        if !self.viewer.remove_tabs.is_empty() {
            let mut song = self.viewer.song.lock().unwrap();
            for remove_tab in self.viewer.remove_tabs.drain(..) {
                let mut update_index = None;
                match remove_tab {
                    Tab::Config => {}
                    Tab::Instrument(index) => {
                        song.instruments.swap_remove(index);
                        if index < song.instruments.len() {
                            update_index = Some((song.instruments.len(), index));
                        }
                    }
                    Tab::Generator(index) => {
                        song.generators.swap_remove(index);
                        if index < song.generators.len() {
                            update_index = Some((song.generators.len(), index));
                        }
                    }
                }
                if let Some((old_index, new_index)) = update_index {
                    for (_, tab) in self.tree.iter_all_tabs_mut() {
                        match tab {
                            Tab::Config => {}
                            Tab::Instrument(index) => {
                                if matches!(remove_tab, Tab::Instrument(_)) && *index == old_index {
                                    *index = new_index;
                                }
                            }
                            Tab::Generator(index) => {
                                if matches!(remove_tab, Tab::Generator(_)) && *index == old_index {
                                    *index = new_index;
                                }
                            }
                        }
                    }
                }
            }
        }
        egui_dock::DockArea::new(&mut self.tree)
            .show_add_popup(true)
            .show_add_buttons(true)
            .tab_context_menus(false)
            .show_leaf_close_all_buttons(false)
            .show_leaf_collapse_buttons(false)
            .show(ctx, &mut self.viewer);
        ctx.request_repaint();
    }
}

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().collect();
    let song_path = if args.len() < 2 {
        "song.ron".to_string()
    } else if args.len() == 2 {
        args[1].clone()
    } else {
        panic!("Incorrect number of arguments (expected 0 or 1).");
    };

    let host = cpal::default_host();
    let device = host.default_output_device().expect("No output device available");
    let mut supported_configs = device
        .supported_output_configs()
        .unwrap()
        .filter(|c| c.channels() == 2) // Prefer stereo
        .filter(|c| c.sample_format() == SampleFormat::F32);
    let config = supported_configs
        .next()
        .expect("No supported config")
        .with_max_sample_rate();
    set_sample_rate(config.sample_rate());

    println!("Using audio device: {}", device.description().unwrap());
    println!(
        "Using config: SampleRate({}), Channels({}), Format({})",
        config.sample_rate(),
        config.channels(),
        config.sample_format()
    );

    let song = match File::open(&song_path) {
        Ok(file) => match ron::de::from_reader(BufReader::new(file)) {
            Ok(song) => song,
            Err(error) => {
                panic!("Error reading {}: {}", song_path, error);
            }
        },
        Err(_) => {
            // File doesn't exist, check that it can be created.
            match std::fs::write(&song_path, []) {
                Ok(()) => Song::default(),
                Err(error) => {
                    panic!("Error writing {}: {}", song_path, error);
                }
            }
        }
    };
    let song = Arc::new(Mutex::new(song));

    let _stream = match config.sample_format() {
        cpal::SampleFormat::F32 => build_audio_stream::<f32>(device, config.into(), song.clone()),
        cpal::SampleFormat::I16 => build_audio_stream::<i16>(device, config.into(), song.clone()),
        cpal::SampleFormat::U16 => build_audio_stream::<u16>(device, config.into(), song.clone()),
        other => panic!("Unsupported sample format {other}"),
    }
    .unwrap();

    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([800.0, 600.0])
            .with_min_inner_size([400.0, 300.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Command Melody",
        native_options,
        Box::new(|cc| Ok(Box::new(App::new(cc, song.clone())))),
    )?;

    let song = song.lock().unwrap();
    let song_data = ron::to_string(song.deref()).unwrap();
    if let Err(error) = std::fs::write(&song_path, &song_data) {
        panic!("Error writing {}: {}", song_path, error);
    }
    Ok(())
}
