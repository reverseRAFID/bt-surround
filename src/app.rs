use crate::calibrate::{self, CalState};
use crate::config::{Config, Role, Source};
use crate::devices::DeviceLists;
use crate::dsp::beep;
use crate::engine::Engine;
use eframe::egui;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub struct App {
    cfg: Config,
    devices: DeviceLists,
    engine: Option<Engine>,
    status: String,
    cal: Arc<Mutex<CalState>>,
    /// Set while we have switched the Windows default output to the source device.
    #[cfg(windows)]
    switched: Option<crate::winaudio::Defaults>,
}

impl App {
    pub fn new() -> App {
        let devices = DeviceLists::scan();
        let mut cfg = Config::load();
        devices.autodetect(&mut cfg);
        App {
            cfg,
            devices,
            engine: None,
            status: String::new(),
            cal: Arc::new(Mutex::new(CalState::Idle)),
            #[cfg(windows)]
            switched: None,
        }
    }

    fn start(&mut self) {
        self.engine = None; // release devices before reopening
        match Engine::start(&self.cfg) {
            Ok(e) => {
                self.status = e.info.clone();
                self.engine = Some(e);
                self.switch_to_source();
            }
            Err(e) => self.status = format!("Could not start: {e:#}"),
        }
    }

    fn stop(&mut self) {
        self.engine = None;
        self.status = "Stopped".into();
        self.restore_output();
    }

    /// Make the (virtual) source device the Windows default output, remembering what it was.
    #[cfg(windows)]
    fn switch_to_source(&mut self) {
        use crate::winaudio;
        let Some(src) = self.cfg.source.clone() else { return };
        if !self.cfg.auto_switch || !src.loopback || self.switched.is_some() {
            return;
        }
        let mut before = match winaudio::current_defaults() {
            Ok(d) => d,
            Err(e) => {
                self.status += &format!("\nCouldn't read the Windows output: {e:#}");
                return;
            }
        };
        // If Windows is already on the source (e.g. the app was killed last time), there is
        // nothing meaningful to go back to: fall back to the first real playback device.
        if before.multimedia.as_ref().is_some_and(|m| m.name == src.device) {
            before.multimedia = self.fallback_output();
        }
        if before.communications.as_ref().is_some_and(|c| c.name == src.device) {
            before.communications = before.multimedia.clone();
        }
        match winaudio::set_default_by_name(&src.device) {
            Ok(()) => {
                self.status += &format!("\nWindows output → {}", src.device);
                self.switched = Some(before);
            }
            Err(e) => self.status += &format!("\nCouldn't switch the Windows output: {e:#}"),
        }
    }

    /// A playback device to return to that isn't the source or one of our Bluetooth speakers.
    #[cfg(windows)]
    fn fallback_output(&self) -> Option<crate::winaudio::Endpoint> {
        let outs = crate::winaudio::outputs().ok()?;
        let is_ours = |n: &str| {
            self.cfg.source.as_ref().is_some_and(|s| s.device == n)
                || self.cfg.speakers.iter().any(|s| s.device.as_deref() == Some(n))
        };
        outs.into_iter().find(|e| !is_ours(&e.name))
    }

    /// Switch Windows back to the normal output (if we switched it).
    #[cfg(windows)]
    fn restore_output(&mut self) {
        let Some(before) = self.switched.take() else { return };
        let result = match &self.cfg.normal_output {
            Some(name) => crate::winaudio::set_default_by_name(name),
            None => crate::winaudio::restore(&before),
        };
        match result {
            Ok(()) => {
                let to = self.cfg.normal_output.clone().or(before.multimedia.map(|m| m.name));
                if let Some(to) = to {
                    self.status += &format!("\nWindows output → {to}");
                }
            }
            Err(e) => self.status += &format!("\nCouldn't switch the Windows output back: {e:#}"),
        }
    }

    #[cfg(not(windows))]
    fn switch_to_source(&mut self) {}
    #[cfg(not(windows))]
    fn restore_output(&mut self) {}

    fn restart_if_running(&mut self) {
        if self.engine.is_some() {
            self.start();
        }
    }

    fn role_index(&self, role: Role) -> Option<usize> {
        let mut it = self.cfg.speakers.iter().enumerate().filter(|(_, s)| s.role == role && s.device.is_some());
        let first = it.next().map(|(i, _)| i);
        if it.next().is_some() {
            None // ambiguous
        } else {
            first
        }
    }

    fn identify(&self, idx: usize) {
        let Some(engine) = &self.engine else { return };
        let rate = engine.shared.src_rate;
        let b = beep(rate, 0.6, 880.0, 0.5);
        let silent = vec![0.0; b.len()];
        let (l, r) = match self.cfg.speakers[idx].role {
            Role::Left => (b, silent),
            Role::Right => (silent, b),
            Role::Mono => (b.clone(), b),
        };
        engine.inject(l, r);
    }

    fn start_calibration(&mut self) {
        let Some(engine) = &self.engine else { return };
        let (Some(l), Some(r)) = (self.role_index(Role::Left), self.role_index(Role::Right)) else {
            *self.cal.lock().unwrap() =
                CalState::Done(Err("Calibration needs exactly one Left and one Right speaker".into()));
            return;
        };
        let shared = engine.shared.clone();
        let mic = self.cfg.mic.clone();
        let state = self.cal.clone();
        *state.lock().unwrap() = CalState::Running("Starting…".into());
        std::thread::spawn(move || {
            let res = calibrate::run(shared, mic, l, r, state.clone()).map_err(|e| format!("{e:#}"));
            *state.lock().unwrap() = CalState::Done(res);
        });
    }

    fn apply_calibration(&mut self, l_delay: f32, r_delay: f32) {
        if let (Some(l), Some(r)) = (self.role_index(Role::Left), self.role_index(Role::Right)) {
            self.cfg.speakers[l].delay_ms = l_delay;
            self.cfg.speakers[r].delay_ms = r_delay;
        }
    }
}

impl Drop for App {
    /// Closing the window: stop routing and give Windows its normal output back.
    fn drop(&mut self) {
        self.engine = None;
        self.restore_output();
    }
}

fn device_combo(ui: &mut egui::Ui, id: impl std::hash::Hash + std::fmt::Debug, value: &mut Option<String>, options: &[String]) -> bool {
    let before = value.clone();
    egui::ComboBox::from_id_salt(id)
        .width(360.0)
        .selected_text(value.clone().unwrap_or_else(|| "— none —".into()))
        .show_ui(ui, |ui| {
            ui.selectable_value(value, None, "— none —");
            for o in options {
                ui.selectable_value(value, Some(o.clone()), o);
            }
        });
    *value != before
}

impl eframe::App for App {
    fn ui(&mut self, root: &mut egui::Ui, _frame: &mut eframe::Frame) {
        root.ctx().request_repaint_after(Duration::from_millis(150));
        let before = self.cfg.clone();
        let mut restart = false;

        // Apply a finished calibration exactly once.
        let finished = match &mut *self.cal.lock().unwrap() {
            CalState::Done(Ok(r)) if !r.applied => {
                r.applied = true;
                Some(r.clone())
            }
            _ => None,
        };
        if let Some(r) = finished {
            self.apply_calibration(r.left_delay_ms, r.right_delay_ms);
        }

        egui::CentralPanel::default().show(root, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.heading("BT Surround — Stereo");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if self.engine.is_some() {
                            if ui.button("⏹ Stop").clicked() {
                                self.stop();
                            }
                        } else if ui.button("▶ Start").clicked() {
                            self.start();
                        }
                    });
                });
                if let Some(err) = self.engine.as_ref().and_then(|e| e.error()) {
                    ui.colored_label(egui::Color32::LIGHT_RED, format!("{err} — press Stop, then Start"));
                }
                ui.label(egui::RichText::new(&self.status).small().weak());
                ui.separator();

                // ---- 1. Source --------------------------------------------------------------
                ui.strong("1. Audio source");
                let sources = self.devices.sources();
                let before_src = self.cfg.source.clone();
                egui::ComboBox::from_id_salt("source")
                    .width(460.0)
                    .selected_text(self.cfg.source.as_ref().map(Source::label).unwrap_or_else(|| "— choose —".into()))
                    .show_ui(ui, |ui| {
                        for s in sources {
                            let label = s.label();
                            ui.selectable_value(&mut self.cfg.source, Some(s), label);
                        }
                    });
                restart |= self.cfg.source != before_src;

                let loopback = self.cfg.source.as_ref().is_some_and(|s| s.loopback);
                ui.add_enabled_ui(loopback, |ui| {
                    ui.checkbox(
                        &mut self.cfg.auto_switch,
                        "Switch Windows output automatically (to the source on Start, back on Stop)",
                    );
                    ui.add_enabled_ui(self.cfg.auto_switch, |ui| {
                        ui.horizontal(|ui| {
                            ui.label("Back to");
                            let src = self.cfg.source.as_ref().map(|s| s.device.clone());
                            let choices: Vec<String> =
                                self.devices.outputs.iter().filter(|o| Some(*o) != src.as_ref()).cloned().collect();
                            egui::ComboBox::from_id_salt("normal_output")
                                .width(330.0)
                                .selected_text(
                                    self.cfg
                                        .normal_output
                                        .clone()
                                        .unwrap_or_else(|| "whatever was playing before Start".into()),
                                )
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(
                                        &mut self.cfg.normal_output,
                                        None,
                                        "whatever was playing before Start",
                                    );
                                    for c in choices {
                                        ui.selectable_value(&mut self.cfg.normal_output, Some(c.clone()), c);
                                    }
                                });
                        });
                    });
                });
                egui::CollapsingHeader::new("How does the source work?").show(ui, |ui| {
                    ui.label(
                        "Windows can't split one sound into different speakers, so apps play into a \
                         virtual sound device and this app reads from it.\n\
                         • BT Surround driver (recommended): select \"BT Surround Speakers\" in the Windows \
                         tray; the app picks it automatically.\n\
                         • Steam Streaming Speakers: pick it here as \"[loopback of output]\" and set it as \
                         the Windows default output.\n\
                         • VB-Cable: pick \"CABLE Output [recording device]\" here and set \"CABLE Input\" \
                         as the Windows default output.\n\
                         Don't make a Bluetooth speaker the Windows default — the app sends sound to them.",
                    );
                    if ui.button("Open Windows sound settings").clicked() {
                        let _ = std::process::Command::new("explorer.exe").arg("ms-settings:sound").spawn();
                    }
                });
                if ui.button("⟳ Rescan devices").clicked() {
                    self.devices = DeviceLists::scan();
                }
                ui.separator();

                // ---- 2. Speakers ------------------------------------------------------------
                ui.horizontal(|ui| {
                    ui.strong("2. Speakers");
                    if ui.button("⇄ Swap left/right").clicked() {
                        for s in &mut self.cfg.speakers {
                            s.role = match s.role {
                                Role::Left => Role::Right,
                                Role::Right => Role::Left,
                                Role::Mono => Role::Mono,
                            };
                        }
                    }
                });
                let outputs = self.devices.outputs.clone();
                for i in 0..self.cfg.speakers.len() {
                    ui.group(|ui| {
                        ui.horizontal(|ui| {
                            ui.label(format!("Speaker {}", (b'A' + i as u8) as char));
                            restart |= device_combo(ui, ("spk", i), &mut self.cfg.speakers[i].device, &outputs);
                        });
                        let sp = &mut self.cfg.speakers[i];
                        ui.horizontal(|ui| {
                            ui.label("Role");
                            for r in Role::ALL {
                                ui.selectable_value(&mut sp.role, r, r.label());
                            }
                        });
                        ui.add(egui::Slider::new(&mut sp.volume, 0.0..=1.5).text("volume"));
                        ui.add(egui::Slider::new(&mut sp.delay_ms, 0.0..=1000.0).step_by(1.0).suffix(" ms").text("delay"));
                        let mut identify = false;
                        ui.horizontal(|ui| {
                            identify = ui.add_enabled(self.engine.is_some(), egui::Button::new("🔊 Identify")).clicked();
                            if let Some(e) = &self.engine {
                                let s = &e.shared.speakers[i];
                                if s.active.load(Relaxed) {
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "buffer {:.0} ms · clock trim {:+.0} ppm · underruns {}",
                                            s.fill_ms.load(),
                                            s.drift_ppm.load(),
                                            s.underruns.load(Relaxed)
                                        ))
                                        .small()
                                        .weak(),
                                    );
                                }
                            }
                        });
                        if identify {
                            self.identify(i);
                        }
                    });
                }
                if self.cfg.speakers.iter().filter_map(|s| s.device.as_ref()).any(|d| {
                    self.cfg.source.as_ref().is_some_and(|s| s.loopback && &s.device == d)
                }) {
                    ui.colored_label(egui::Color32::YELLOW, "A speaker is also the source — that would loop.");
                }
                ui.separator();

                // ---- 3. Calibration ---------------------------------------------------------
                ui.strong("3. Auto-calibrate sync");
                ui.label(
                    "Put your PC's mic at the listening spot, between both speakers. Each speaker plays \
                     a short chirp and the app sets the delays so both sound at the same moment.",
                );
                ui.horizontal(|ui| {
                    ui.label("Mic");
                    let inputs = self.devices.inputs.clone();
                    device_combo(ui, "mic", &mut self.cfg.mic, &inputs);
                });
                let cal = self.cal.lock().unwrap().clone();
                let running = matches!(cal, CalState::Running(_));
                if ui
                    .add_enabled(self.engine.is_some() && !running, egui::Button::new("🎯 Calibrate"))
                    .on_disabled_hover_text("Start the router first")
                    .clicked()
                {
                    self.start_calibration();
                }
                match cal {
                    CalState::Idle => {}
                    CalState::Running(s) => {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label(s);
                        });
                    }
                    CalState::Done(Ok(r)) => {
                        ui.colored_label(
                            egui::Color32::LIGHT_GREEN,
                            format!(
                                "Done. Right speaker was {:+.1} ms vs left (spread between rounds {:.1} ms, \
                                 signal strength {:.0}×). Delays set to L {:.0} ms / R {:.0} ms. \
                                 Run again to verify — it should read ≈ 0.",
                                r.right_late_ms, r.spread_ms, r.confidence, r.left_delay_ms, r.right_delay_ms
                            ),
                        );
                    }
                    CalState::Done(Err(e)) => {
                        ui.colored_label(egui::Color32::LIGHT_RED, e);
                    }
                }
                ui.separator();

                egui::CollapsingHeader::new("Advanced").show(ui, |ui| {
                    ui.add(
                        egui::Slider::new(&mut self.cfg.safety_ms, 20.0..=300.0)
                            .suffix(" ms")
                            .text("safety buffer"),
                    )
                    .on_hover_text("Raise if you hear crackles / underruns keep increasing.");
                });
            });
        });

        if restart {
            self.restart_if_running();
        }
        if self.cfg != before {
            if let Some(e) = &self.engine {
                e.apply_live(&self.cfg);
            }
            self.cfg.save();
        }
    }
}
