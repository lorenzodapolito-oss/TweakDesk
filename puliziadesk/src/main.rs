//! PuliziaDesk: pulizia di Windows e avvio automatico (la sezione «Pulizia e avvio» di
//! TweakDesk, come programma a sé).

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod engine;
mod panel;
mod startup;
mod sys;
mod targets;
mod theme;

use eframe::egui::{self, RichText};
use std::path::{Path, PathBuf};

const APP_TITLE: &str = "PuliziaDesk";
const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Cartella del programma: ci finiscono le copie di sicurezza delle voci di avvio eliminate.
pub fn app_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .or_else(|| std::env::current_dir().ok())
        .unwrap_or_else(|| PathBuf::from("."))
}

struct App {
    panel: panel::CleanPanel,
}

impl eframe::App for App {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        theme::BG.to_normalized_gamma_f32()
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::Panel::top("title").show(ui, |ui| {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("{APP_TITLE} di Lorenzo D'Apolito"))
                        .size(24.0)
                        .strong()
                        .color(theme::PRIMARY),
                );
                ui.label(RichText::new(format!("v{APP_VERSION}")).color(theme::MUTED));
            });
            ui.add_space(4.0);
        });
        self.panel.show(ui);
    }
}

/// Un avvio fallito non deve sparire in silenzio: il programma non ha console, quindi si
/// scrive un file e si mostra un avviso.
fn report_fatal(what: &str, detail: &str) {
    let text = format!("{APP_TITLE} v{APP_VERSION}\n{what}\n\n{detail}");
    let _ = std::fs::write(app_dir().join("PuliziaDesk-errore.txt"), &text);
    rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Error)
        .set_title("PuliziaDesk non riesce ad avviarsi")
        .set_description(&text)
        .show();
}

/// Prima DirectX/Vulkan (wgpu: funziona anche senza driver video), poi OpenGL.
fn run() -> eframe::Result {
    let mut last = Ok(());
    for renderer in [eframe::Renderer::Wgpu, eframe::Renderer::Glow] {
        let options = eframe::NativeOptions {
            renderer,
            viewport: egui::ViewportBuilder::default()
                .with_title(format!("{APP_TITLE} di Lorenzo D'Apolito v{APP_VERSION}"))
                .with_inner_size([1000.0, 720.0])
                .with_min_inner_size([700.0, 460.0])
                .with_icon(egui::IconData {
                    rgba: include_bytes!("../assets/icon.rgba").to_vec(),
                    width: 128,
                    height: 128,
                }),
            ..Default::default()
        };
        last = eframe::run_native(
            APP_TITLE,
            options,
            Box::new(|cc| {
                theme::apply(&cc.egui_ctx);
                Ok(Box::new(App {
                    panel: panel::CleanPanel::new(),
                }))
            }),
        );
        if last.is_ok() {
            break;
        }
    }
    last
}

fn main() {
    std::panic::set_hook(Box::new(|info| {
        report_fatal("Errore imprevisto.", &info.to_string());
    }));
    if let Err(e) = run() {
        report_fatal(
            "La finestra non si apre: non è disponibile né DirectX/Vulkan né OpenGL.",
            &e.to_string(),
        );
    }
}
