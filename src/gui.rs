use crate::audio::is_recording;
use crate::config::{load_config, save_config, AppConfig};
use crate::{cmd_toggle, control, update};
use eframe::egui;
use std::path::{Path, PathBuf};
use std::process::Command;

const VERSION: &str = env!("CARGO_PKG_VERSION");

pub fn run(cfg_path: Option<&Path>) -> Result<(), String> {
    let path = cfg_path.map(PathBuf::from);
    let native_options = eframe::NativeOptions::default();
    eframe::run_native(
        "Tode Voice",
        native_options,
        Box::new(move |_cc| Ok(Box::new(Gui::new(path.clone())))),
    )
    .map_err(|e| format!("Failed to open GUI: {e}"))
}

struct Gui {
    cfg: AppConfig,
    cfg_path: Option<PathBuf>,
    tab: Tab,
    message: String,
    service: String,
    dict_key: String,
    dict_value: String,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Audio,
    Stt,
    Cleanup,
    Paste,
    Dictionary,
}

impl Gui {
    fn new(cfg_path: Option<PathBuf>) -> Self {
        let mut gui = Self {
            cfg: AppConfig::default(),
            cfg_path,
            tab: Tab::Audio,
            message: String::new(),
            service: "unknown".into(),
            dict_key: String::new(),
            dict_value: String::new(),
        };
        gui.refresh();
        gui
    }

    fn refresh(&mut self) {
        match load_config(self.cfg_path.as_deref()) {
            Ok(cfg) => self.cfg = cfg,
            Err(err) => self.message = err,
        }
        self.service = service_state();
    }

    fn action<F>(&mut self, label: &str, action: F)
    where
        F: FnOnce() -> Result<(), String>,
    {
        self.message = match action() {
            Ok(()) => label.to_string(),
            Err(err) => format!("{label}: {err}"),
        };
        self.service = service_state();
    }

    fn text(ui: &mut egui::Ui, label: &str, value: &mut String) {
        ui.label(label);
        ui.add(egui::TextEdit::singleline(value).desired_width(300.0));
        ui.end_row();
    }

    fn choice(ui: &mut egui::Ui, label: &str, value: &mut String, options: &[&str]) {
        ui.label(label);
        egui::ComboBox::from_id_salt(label)
            .selected_text(value.as_str())
            .show_ui(ui, |ui| {
                for option in options {
                    ui.selectable_value(value, (*option).to_string(), *option);
                }
            });
        ui.end_row();
    }

    fn config_panel(&mut self, ui: &mut egui::Ui) {
        egui::Grid::new("config-fields")
            .num_columns(2)
            .show(ui, |ui| match self.tab {
                Tab::Audio => {
                    Self::choice(
                        ui,
                        "Backend",
                        &mut self.cfg.audio.backend,
                        &["auto", "pw-record", "parecord", "arecord"],
                    );
                    ui.label("Sample rate");
                    ui.add(
                        egui::DragValue::new(&mut self.cfg.audio.sample_rate).range(8000..=192000),
                    );
                    ui.end_row();
                    Self::text(ui, "Device", &mut self.cfg.audio.device);
                    ui.label("Play chime");
                    ui.checkbox(&mut self.cfg.audio.play_chime, "Enabled");
                    ui.end_row();
                }
                Tab::Stt => {
                    Self::choice(
                        ui,
                        "Backend",
                        &mut self.cfg.stt.backend,
                        &["whisper-cpp", "faster-whisper", "openai-api"],
                    );
                    Self::text(ui, "Language", &mut self.cfg.stt.language);
                    Self::text(ui, "whisper.cpp binary", &mut self.cfg.stt.whisper_cpp_bin);
                    Self::text(ui, "whisper.cpp model", &mut self.cfg.stt.whisper_cpp_model);
                    Self::text(ui, "faster-whisper model", &mut self.cfg.stt.local_model);
                    Self::choice(
                        ui,
                        "Device",
                        &mut self.cfg.stt.device,
                        &["auto", "cpu", "cuda"],
                    );
                    Self::choice(
                        ui,
                        "Compute type",
                        &mut self.cfg.stt.compute_type,
                        &["int8", "float16", "float32"],
                    );
                    Self::text(ui, "API base URL", &mut self.cfg.stt.api_base_url);
                    Self::text(ui, "API key environment", &mut self.cfg.stt.api_key_env);
                    Self::text(ui, "API model", &mut self.cfg.stt.api_model);
                }
                Tab::Cleanup => {
                    Self::choice(
                        ui,
                        "Backend",
                        &mut self.cfg.cleanup.backend,
                        &["ollama", "openai-api", "none"],
                    );
                    Self::text(ui, "Ollama base URL", &mut self.cfg.cleanup.ollama_base_url);
                    Self::text(ui, "Ollama model", &mut self.cfg.cleanup.ollama_model);
                    Self::text(ui, "API base URL", &mut self.cfg.cleanup.api_base_url);
                    Self::text(ui, "API key environment", &mut self.cfg.cleanup.api_key_env);
                    Self::text(ui, "API model", &mut self.cfg.cleanup.api_model);
                    ui.label("System prompt");
                    ui.add(
                        egui::TextEdit::multiline(&mut self.cfg.cleanup.system_prompt)
                            .desired_rows(5)
                            .desired_width(300.0),
                    );
                    ui.end_row();
                }
                Tab::Paste => {
                    ui.label("Auto-paste");
                    ui.checkbox(&mut self.cfg.paste.auto_paste, "Enabled");
                    ui.end_row();
                    Self::choice(
                        ui,
                        "Tool",
                        &mut self.cfg.paste.tool,
                        &["auto", "ydotool", "wtype", "none"],
                    );
                    Self::choice(
                        ui,
                        "Shortcut",
                        &mut self.cfg.paste.paste_shortcut,
                        &["auto", "ctrl+v", "ctrl+shift+v"],
                    );
                    ui.label("Restore clipboard");
                    ui.checkbox(&mut self.cfg.paste.restore_clipboard, "Enabled");
                    ui.end_row();
                    ui.label("Notifications");
                    ui.checkbox(&mut self.cfg.paste.notify, "Enabled");
                    ui.end_row();
                    let mut classes = self.cfg.paste.terminal_classes.join(", ");
                    Self::text(ui, "Terminal classes", &mut classes);
                    self.cfg.paste.terminal_classes = classes
                        .split(',')
                        .map(str::trim)
                        .filter(|class| !class.is_empty())
                        .map(String::from)
                        .collect();
                }
                Tab::Dictionary => {}
            });
        if self.tab == Tab::Dictionary {
            ui.separator();
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut self.dict_key).hint_text("spoken phrase"));
                ui.label("→");
                ui.add(egui::TextEdit::singleline(&mut self.dict_value).hint_text("replacement"));
                if ui.button("Add").clicked() && !self.dict_key.trim().is_empty() {
                    self.cfg
                        .dictionary
                        .insert(self.dict_key.trim().to_string(), self.dict_value.clone());
                    self.dict_key.clear();
                    self.dict_value.clear();
                }
            });
            let mut remove = None;
            for (key, value) in &self.cfg.dictionary {
                ui.horizontal(|ui| {
                    ui.label(format!("{key} → {value}"));
                    if ui.small_button("Remove").clicked() {
                        remove = Some(key.clone());
                    }
                });
            }
            if let Some(key) = remove {
                self.cfg.dictionary.remove(&key);
            }
        }
    }
}

impl eframe::App for Gui {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        ctx.set_visuals(egui::Visuals::dark());
        ctx.request_repaint_after(std::time::Duration::from_secs(1));
        self.service = service_state();
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("Tode Voice");
            ui.horizontal(|ui| {
                ui.label(if is_recording().is_some() {
                    "● Recording"
                } else {
                    "○ Idle"
                });
                ui.separator();
                ui.label(format!("Service: {}", self.service));
                ui.separator();
                ui.label(format!("v{VERSION}"));
            });
            ui.horizontal_wrapped(|ui| {
                if ui.button("Toggle Dictation").clicked() {
                    let path = self.cfg_path.clone();
                    self.action("Dictation toggled", || cmd_toggle(path.as_deref(), false));
                }
                let service_action = if self.service == "active" {
                    "stop"
                } else {
                    "start"
                };
                if ui
                    .button(if service_action == "stop" {
                        "Stop Service"
                    } else {
                        "Start Service"
                    })
                    .clicked()
                {
                    self.action("Service command completed", || {
                        control::run_service(service_action)
                    });
                }
                if ui.button("Check/Install Update").clicked() {
                    self.action("Update check completed", || update::run_update(false));
                }
                if ui.button("Refresh Status").clicked() {
                    self.refresh();
                    self.message = "Status refreshed".into();
                }
            });
            if !self.message.is_empty() {
                ui.colored_label(egui::Color32::LIGHT_BLUE, &self.message);
            }
            ui.separator();
            ui.horizontal(|ui| {
                for (tab, name) in [
                    (Tab::Audio, "Audio"),
                    (Tab::Stt, "Speech to Text"),
                    (Tab::Cleanup, "Cleanup"),
                    (Tab::Paste, "Paste"),
                    (Tab::Dictionary, "Dictionary"),
                ] {
                    if ui.selectable_label(self.tab == tab, name).clicked() {
                        self.tab = tab;
                    }
                }
            });
            egui::ScrollArea::vertical().show(ui, |ui| self.config_panel(ui));
            ui.separator();
            if ui.button("Save Config").clicked() {
                let cfg = self.cfg.clone();
                let path = self.cfg_path.clone();
                self.action("Configuration saved", || {
                    save_config(&cfg, path.as_deref()).map(|_| ())
                });
            }
        });
    }
}

fn service_state() -> String {
    Command::new("systemctl")
        .args(["--user", "is-active", "tode-voice.service"])
        .output()
        .ok()
        .and_then(|out| String::from_utf8(out.stdout).ok())
        .map(|state| state.trim().to_string())
        .filter(|state| !state.is_empty())
        .unwrap_or_else(|| "inactive".into())
}
