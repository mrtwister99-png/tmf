//! Vzhledy 1–9: lišta pozic, akce nad nimi a klávesy horní číselné řady.

use bevy::prelude::{ButtonInput, KeyCode, Res, ResMut};
use bevy_egui::egui::text::{CCursor, CCursorRange};
use bevy_egui::egui::{self, Color32, Key, RichText, Ui};
use tms_core::look::LOOK_SLOTS;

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

/// V Monster módu vyvolá horní číselná řada vzhled. Čte se fyzická poloha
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
    for (slot, key) in (1..=LOOK_SLOTS).zip(DIGITS) {
        if keys.just_pressed(key) {
            editor.queue.push(Action::RecallLook(slot));
        }
    }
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

    // Musí být vidět, kam právě jdou úpravy.
    let target = active.and_then(|slot| {
        editor
            .session
            .project
            .look(slot)
            .map(|look| format!("{slot} · {}", look.name))
    });
    ui.horizontal_wrapped(|ui| match target {
        Some(target) => {
            ui.colored_label(ACCENT, format!("Úpravy se ukládají do: {target}"));
            if ui
                .small_button("Neukládat")
                .on_hover_text("Další úpravy budou jen ve scéně, vzhledy zůstanou")
                .clicked()
            {
                editor.queue.push(Action::DetachLook);
            }
        }
        None => {
            ui.weak("Úpravy jsou jen ve scéně. Po vyvolání vzhledu se ukládají do něj.");
        }
    });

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
