//! Pozice materiálu a vzhledy celé sestavy (1–9) a klávesy horní číselné řady.

use bevy::prelude::{ButtonInput, KeyCode, Res, ResMut};
use bevy_egui::egui::text::{CCursor, CCursorRange};
use bevy_egui::egui::{self, Color32, Key, RichText, Ui};
use tms_core::look::LOOK_SLOTS;
use tms_core::{Effect, Preset, Session};

use crate::actions::{Action, Editor, View};

const ACCENT: Color32 = Color32::from_rgb(255, 150, 30);

/// Rozepsané přejmenování vzhledu.
pub struct LookRename {
    slot: u8,
    text: String,
    focus: bool,
}

/// Stav lišty vzhledů; neukládá se.
#[derive(Default)]
pub struct LookPanel {
    /// Pozice, na kterou míří tlačítka Zachytit, Aktualizovat atd.
    pub selected: u8,
    pub rename: Option<LookRename>,
    pub confirm_delete: Option<u8>,
}

/// V Monster módu přepne horní číselná řada pozici materiálu, který ovládají
/// posuvníky; se Shiftem vyvolá vzhled celé sestavy. Čte se fyzická poloha
/// klávesy, takže nezáleží na rozložení (česká `+ěščřžýáí` = 1–9), Shiftu ani
/// Num Locku; numerický blok jsou jiné klávesy. Držení akci neopakuje.
pub fn look_keys(keys: Res<ButtonInput<KeyCode>>, mut editor: ResMut<Editor>) {
    // Při psaní názvu nebo čísla klávesy patří poli.
    if editor.view != View::Monster || editor.typing || editor.confirm.is_some() {
        return;
    }
    // Zkratky s Ctrl/Alt (i AltGr) sem nepatří.
    if keys.any_pressed([
        KeyCode::ControlLeft,
        KeyCode::ControlRight,
        KeyCode::AltLeft,
        KeyCode::AltRight,
        KeyCode::SuperLeft,
        KeyCode::SuperRight,
    ]) {
        return;
    }
    const DIGITS: [KeyCode; LOOK_SLOTS as usize] = [
        KeyCode::Digit1,
        KeyCode::Digit2,
        KeyCode::Digit3,
        KeyCode::Digit4,
        KeyCode::Digit5,
        KeyCode::Digit6,
        KeyCode::Digit7,
        KeyCode::Digit8,
        KeyCode::Digit9,
    ];
    let shift = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    for (slot, key) in (1..=LOOK_SLOTS).zip(DIGITS) {
        if keys.just_pressed(key) {
            editor.queue.push(if shift {
                Action::RecallLook(slot)
            } else {
                Action::RecallPreset(slot)
            });
        }
    }
}

/// Devět pozic ovládaného materiálu. Klik na obsazenou ji vyvolá, klik na
/// prázdnou do ní uloží; obsazenou přepíše jen „Aktualizovat“.
pub fn preset_bar(
    ui: &mut Ui,
    editor: &mut Editor,
    presets: &[Preset],
    current: Option<u8>,
    modified: bool,
) {
    let project = &editor.session.project;
    ui.horizontal_wrapped(|ui| {
        for slot in 1..=LOOK_SLOTS {
            let preset = presets.iter().find(|p| p.slot == slot);
            let text = match preset {
                Some(preset) => {
                    let [r, g, b] = preset.color;
                    let label = project.effect_label(preset.effect, preset.shader.as_deref());
                    RichText::new(format!("{slot} · {label}"))
                        .color(Color32::from_rgb(r, g, b))
                        .strong()
                }
                None => RichText::new(format!("{slot} · prázdná")).weak(),
            };
            let hint = if preset.is_some() {
                "Vyvolat uloženou pozici (klávesa v Monster módu)"
            } else {
                "Uložit sem současnou podobu"
            };
            let button = egui::Button::selectable(current == Some(slot), text);
            if ui.add(button).on_hover_text(hint).clicked() {
                editor.queue.push(if preset.is_some() {
                    Action::RecallPreset(slot)
                } else {
                    Action::SavePreset(slot)
                });
            }
        }
    });
    ui.horizontal_wrapped(|ui| match current {
        Some(slot) => {
            if modified {
                ui.colored_label(ACCENT, format!("Pozice {slot} upravená, neuložená."));
            } else {
                ui.weak(format!("Odpovídá pozici {slot}."));
            }
            if ui
                .add_enabled(
                    modified,
                    egui::Button::new(format!("Aktualizovat pozici {slot}")),
                )
                .on_hover_text("Teprve tohle uloženou pozici přepíše")
                .clicked()
            {
                editor.queue.push(Action::SavePreset(slot));
            }
            if ui.small_button(format!("Smazat pozici {slot}")).clicked() {
                editor.queue.push(Action::DeletePreset(slot));
            }
        }
        None => {
            ui.weak("Klik na prázdnou pozici = Uložit. Klik na obsazenou = vyvolat.");
        }
    });
}

/// Co uživatel vybral v řádku efektů.
#[derive(Clone, Debug, PartialEq)]
pub enum EffectChoice {
    Builtin(Effect),
    Shader(String),
}

impl EffectChoice {
    pub fn apply(&self, session: &mut Session, id: &str) {
        match self {
            Self::Builtin(effect) => session.set_effect(id, *effect),
            Self::Shader(shader) => session.set_shader(id, shader),
        }
    }
}

/// Všechny efekty, mezi kterými jde listovat: vestavěné a shadery projektu.
pub fn effect_choices(session: &Session) -> Vec<(EffectChoice, String)> {
    let builtin = Effect::ALL
        .iter()
        .map(|e| (EffectChoice::Builtin(*e), e.label().to_owned()));
    let shaders = session
        .project
        .shaders
        .iter()
        .map(|s| (EffectChoice::Shader(s.id.clone()), s.name.clone()));
    builtin.chain(shaders).collect()
}

impl EffectChoice {
    /// Je tohle právě nasazený efekt?
    pub fn is(&self, current: Option<(Effect, Option<&str>)>) -> bool {
        current.is_some_and(|(effect, shader)| match self {
            Self::Builtin(option) => effect == *option && shader.is_none(),
            Self::Shader(id) => shader == Some(id.as_str()),
        })
    }
}

/// Velká tlačítka ve dvou sloupcích pro živé hraní.
pub fn effect_grid(
    ui: &mut Ui,
    session: &Session,
    current: Option<(Effect, Option<&str>)>,
) -> Option<EffectChoice> {
    let mut chosen = None;
    let width = (ui.available_width() - ui.spacing().item_spacing.x) / 2.0;
    let choices = effect_choices(session);
    egui::Grid::new("effect-grid").show(ui, |ui| {
        for (index, (option, label)) in choices.into_iter().enumerate() {
            let active = option.is(current);
            let text = RichText::new(label).size(17.0).strong();
            let button = egui::Button::selectable(active, text)
                .frame_when_inactive(true)
                .truncate()
                .min_size(egui::vec2(width, 34.0));
            if ui.add_sized(egui::vec2(width, 34.0), button).clicked() && !active {
                chosen = Some(option);
            }
            if index % 2 == 1 {
                ui.end_row();
            }
        }
    });
    chosen
}

/// Vestavěné efekty a vlastní shadery projektu.
pub fn effect_picker(
    ui: &mut Ui,
    session: &Session,
    current: Option<(Effect, Option<&str>)>,
) -> Option<EffectChoice> {
    let mut chosen = None;
    ui.horizontal_wrapped(|ui| {
        ui.label("Efekt:");
        for option in Effect::ALL {
            let text = RichText::new(option.label()).size(16.0).strong();
            let active = current.is_some_and(|(e, _)| e == option);
            if ui.selectable_label(active, text).clicked() && !active {
                chosen = Some(EffectChoice::Builtin(option));
            }
        }
        for shader in &session.project.shaders {
            let text = RichText::new(&shader.name).size(16.0).strong();
            let active = current.is_some_and(|(_, s)| s == Some(shader.id.as_str()));
            if ui.selectable_label(active, text).clicked() && !active {
                chosen = Some(EffectChoice::Shader(shader.id.clone()));
            }
        }
    });
    chosen
}

pub fn looks_bar(ui: &mut Ui, editor: &mut Editor) {
    if !(1..=LOOK_SLOTS).contains(&editor.looks.selected) {
        editor.looks.selected = 1;
    }
    let active = editor.session.active_look();

    ui.horizontal_wrapped(|ui| {
        for slot in 1..=LOOK_SLOTS {
            let look = editor.session.project.look(slot);
            let mut text = match look {
                Some(look) => RichText::new(format!("{slot} · {}", look.name)).strong(),
                None => RichText::new(format!("{slot} · prázdná")).weak(),
            };
            if editor.looks.selected == slot {
                text = text.underline();
            }
            let is_active = active == Some(slot);
            let button = egui::Button::selectable(is_active, text);
            let hint = if look.is_some() {
                "Vyvolat vzhled (stejně jako klávesa v Monster módu)"
            } else {
                "Prázdná pozice – vybere ji pro zachycení"
            };
            if ui.add(button).on_hover_text(hint).clicked() {
                editor.looks.selected = slot;
                editor.looks.confirm_delete = None;
                // Kliknutí i klávesa vedou na stejnou akci.
                if look.is_some() {
                    editor.queue.push(Action::RecallLook(slot));
                }
            }
        }
    });

    // Posuvníky vzhled nepřepisují; musí být vidět, jestli se od něj liší.
    let shown = active.and_then(|slot| {
        editor
            .session
            .project
            .look(slot)
            .map(|look| format!("„{}“ (pozice {slot})", look.name))
    });
    let modified = editor.session.look_modified();
    match shown {
        Some(shown) if modified => {
            ui.colored_label(ACCENT, format!("Vzhled {shown} je upravený a neuložený."));
        }
        Some(shown) => {
            ui.weak(format!("Vyvolaný vzhled {shown}."));
        }
        None => {
            ui.weak("Vzhled se přepíše jen tlačítkem Aktualizovat.");
        }
    }

    let selected = editor.looks.selected;
    let exists = editor.session.project.look(selected).is_some();
    ui.horizontal_wrapped(|ui| {
        ui.weak(format!("Pozice {selected}:"));
        if ui
            .button("Zachytit nový")
            .on_hover_text("Uloží, co je vidět, do této pozice; je-li obsazená, do první volné")
            .clicked()
        {
            editor.queue.push(Action::CaptureLook);
        }
        if ui
            .add_enabled(exists, egui::Button::new("Vyvolat"))
            .clicked()
        {
            editor.queue.push(Action::RecallLook(selected));
        }
        if ui
            .add_enabled(exists, egui::Button::new("Aktualizovat"))
            .on_hover_text("Přepíše vzhled tím, co je právě vidět")
            .clicked()
        {
            editor.queue.push(Action::UpdateLook(selected));
        }
        if let Some(rename) = editor.looks.rename.as_mut() {
            let length = rename.text.chars().count();
            let mut output = egui::TextEdit::singleline(&mut rename.text)
                .desired_width(140.0)
                .show(ui);
            let response = output.response;
            if rename.focus {
                // Celý název označený, takže psaní ho rovnou nahradí.
                response.request_focus();
                output.state.cursor.set_char_range(Some(CCursorRange::two(
                    CCursor::new(0),
                    CCursor::new(length),
                )));
                output.state.store(ui.ctx(), response.id);
                rename.focus = false;
            } else if response.lost_focus() {
                let cancelled = ui.input(|i| i.key_pressed(Key::Escape));
                let slot = rename.slot;
                let name = std::mem::take(&mut rename.text);
                if !cancelled {
                    editor.session.rename_look(slot, &name);
                }
                editor.looks.rename = None;
            }
        } else if ui
            .add_enabled(exists, egui::Button::new("Přejmenovat"))
            .clicked()
        {
            editor.looks.rename = editor
                .session
                .project
                .look(selected)
                .map(|look| LookRename {
                    slot: selected,
                    text: look.name.clone(),
                    focus: true,
                });
        }
        let confirming = editor.looks.confirm_delete == Some(selected);
        let label = if confirming {
            RichText::new("Opravdu smazat?").color(ACCENT)
        } else {
            RichText::new("Smazat")
        };
        if ui
            .add_enabled(exists, egui::Button::new(label))
            .on_hover_text("Ostatní vzhledy si nechají svá čísla")
            .clicked()
        {
            if confirming {
                editor.queue.push(Action::DeleteLook(selected));
                editor.looks.confirm_delete = None;
            } else {
                editor.looks.confirm_delete = Some(selected);
            }
        }
    });
}
