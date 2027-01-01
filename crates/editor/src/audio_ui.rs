//! Panel Hudba: výběr vstupu, žánr, zesílení a měřáky. Bez měřáků se to na
//! párty ladit nedá – s nimi je za dvě vteřiny vidět, jestli se chytá kick.

use bevy_egui::egui::{self, Color32, RichText, Sense, Ui, vec2};
use tms_core::audio::Genre;

use crate::actions::Editor;
use crate::audio::Input;
use crate::ui::wheel_slider;

const BASS: Color32 = Color32::from_rgb(255, 130, 40);
const MID: Color32 = Color32::from_rgb(110, 200, 255);
const TREB: Color32 = Color32::from_rgb(195, 255, 150);
const LEVEL: Color32 = Color32::from_rgb(150, 150, 160);
const BEAT: Color32 = Color32::from_rgb(255, 210, 60);

/// Sbalitelný oddíl v pravém panelu první fáze.
pub fn panel(ui: &mut Ui, editor: &mut Editor) {
    let id = ui.make_persistent_id("hudba");
    let state =
        egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, false);
    state
        .show_header(ui, |ui| {
            ui.strong(RichText::new("Hudba").size(16.0));
            let audio = &editor.audio;
            if audio.listening() {
                let bpm = audio.state().bpm;
                let text = if bpm > 0.0 {
                    format!("{bpm:.0} BPM")
                } else {
                    "poslouchá".into()
                };
                ui.colored_label(BEAT, text);
            } else if audio.error.is_some() {
                ui.colored_label(Color32::from_rgb(255, 110, 100), "chyba");
            }
        })
        .body(|ui| body(ui, editor));
}

fn body(ui: &mut Ui, editor: &mut Editor) {
    if editor.audio.devices.is_empty() {
        editor.audio.refresh();
    }
    ui.horizontal(|ui| {
        let mut chosen = editor.audio.input.clone();
        egui::ComboBox::from_id_salt("audio-input")
            .width(200.0)
            .selected_text(chosen.label())
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut chosen, Input::Off, Input::Off.label());
                ui.selectable_value(&mut chosen, Input::Loopback, Input::Loopback.label());
                ui.selectable_value(&mut chosen, Input::Demo, Input::Demo.label());
                if !editor.audio.devices.is_empty() {
                    ui.separator();
                    for name in &editor.audio.devices {
                        let device = Input::Device(name.clone());
                        ui.selectable_value(&mut chosen, device, name);
                    }
                }
            });
        if ui
            .small_button("↻")
            .on_hover_text("Znovu najít vstupy")
            .clicked()
        {
            editor.audio.refresh();
        }
        if chosen != editor.audio.input {
            editor.audio.set_input(chosen);
        }
    });
    if let Some(error) = &editor.audio.error {
        ui.colored_label(Color32::from_rgb(255, 110, 100), error);
    }

    ui.horizontal(|ui| {
        let mut genre = editor.audio.genre();
        egui::ComboBox::from_id_salt("audio-genre")
            .width(130.0)
            .selected_text(genre.label())
            .show_ui(ui, |ui| {
                for option in Genre::ALL {
                    ui.selectable_value(&mut genre, option, option.label());
                }
            });
        if genre != editor.audio.genre() {
            editor.audio.set_genre(genre);
        }
        let (low, high) = genre.bpm();
        ui.weak(format!("{low:.0}–{high:.0} BPM"));
    });

    if editor.audio.input == Input::Demo {
        wheel_slider(
            ui,
            &mut editor.audio.demo_bpm,
            60.0..=240.0,
            1.0,
            "tempo dema",
        );
    } else {
        wheel_slider(ui, &mut editor.audio.gain, 0.2..=8.0, 0.1, "zesílení");
    }

    if editor.audio.listening() && editor.audio.input != Input::Demo {
        let peak = editor.audio.peak();
        let db = 20.0 * peak.max(1e-6).log10();
        ui.horizontal(|ui| {
            ui.weak(format!("vstup {db:.0} dB"));
            if db < -45.0 {
                ui.colored_label(
                    Color32::from_rgb(255, 190, 80),
                    "skoro nic nejde – přidej hlasitost nebo zesílení",
                );
            }
        });
    }
    meters(ui, editor, true);
    ui.weak(
        "Shadery vidí hudbu jako s.bass, s.kick, s.beat… Vypnutý vstup je nula, takže vzor stojí.",
    );
}

/// Měřáky. `full` přidá i hlasitost, fázi taktu a energii.
pub fn meters(ui: &mut Ui, editor: &Editor, full: bool) {
    let state = editor.audio.state();
    bar(ui, "bass", state.bass, BASS);
    bar(ui, "mid", state.mid, MID);
    bar(ui, "treb", state.treb, TREB);
    if full {
        bar(ui, "level", state.level, LEVEL);
        bar(ui, "flux", state.flux, MID);
    }
    ui.horizontal(|ui| {
        dot(ui, state.kick);
        let bpm = if state.bpm > 0.0 {
            format!("{:.0} BPM", state.bpm)
        } else {
            "—".into()
        };
        ui.label(bpm);
        if full {
            ui.weak(format!(
                "takt {:.2} · energie {:.2}",
                state.bar * 4.0,
                state.energy
            ));
        }
    });
}

/// Vodorovný sloupec 0 až 1.
fn bar(ui: &mut Ui, label: &str, value: f32, color: Color32) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.add_sized(
            vec2(32.0, 12.0),
            egui::Label::new(RichText::new(label).size(11.0)),
        );
        let width = ui.available_width().clamp(40.0, 190.0);
        let (rect, _) = ui.allocate_exact_size(vec2(width, 10.0), Sense::hover());
        let painter = ui.painter();
        painter.rect_filled(rect, 2.0, Color32::from_black_alpha(140));
        let mut filled = rect;
        filled.set_width(rect.width() * value.clamp(0.0, 1.0));
        painter.rect_filled(filled, 2.0, color);
    });
}

/// Tečka, která bliká na kick.
fn dot(ui: &mut Ui, kick: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
    let glow = kick.clamp(0.0, 1.0);
    let color = Color32::from_rgb(
        (60.0 + 195.0 * glow) as u8,
        (60.0 + 150.0 * glow) as u8,
        (70.0 + 20.0 * glow) as u8,
    );
    ui.painter()
        .circle_filled(rect.center(), 4.0 + 3.0 * glow, color);
}
