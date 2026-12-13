//! Monster mód: vlevo CÍL (kde hraju), vpravo MATERIÁL / EFEKT (co měním).
//! Výběr cíle je nezávislý na výběru ve scéně. Skupina a objekt dostanou
//! místní kopii materiálu až při první skutečné změně.

use bevy_egui::egui::{self, Color32, RichText, Slider, Ui, vec2};
use tms_core::{Session, Target};

use crate::actions::{Action, Editor, View};
use crate::looks_ui::{effect_picker, looks_bar, preset_bar};

const ACCENT: Color32 = Color32::from_rgb(255, 150, 30);
const TARGET: Color32 = Color32::from_rgb(90, 210, 130);

pub fn panel(ui: &mut Ui, editor: &mut Editor) {
    editor.ensure_target();
    let height = ui.available_height();
    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            ui.set_width(300.0);
            egui::ScrollArea::vertical()
                .id_salt("monster-targets")
                .max_height(height)
                .show(ui, |ui| targets(ui, editor));
        });
        ui.separator();
        ui.vertical(|ui| {
            egui::ScrollArea::vertical()
                .id_salt("monster-material")
                .max_height(height)
                .auto_shrink([false, false])
                .show(ui, |ui| material(ui, editor));
        });
    });
}

/// Tlačítko jednoho cíle přes celou šířku sloupce.
fn target_button(ui: &mut Ui, editor: &mut Editor, target: Target, text: RichText) {
    let selected = editor.target.as_ref() == Some(&target);
    let button = egui::Button::selectable(selected, text).min_size(vec2(280.0, 28.0));
    if ui.add(button).clicked() {
        editor.target = Some(target);
    }
}

fn targets(ui: &mut Ui, editor: &mut Editor) {
    ui.label(RichText::new("CÍL — kde hraju").size(17.0).strong());

    let groups: Vec<(String, String, usize)> = editor
        .session
        .project
        .groups
        .iter()
        .map(|g| (g.id.clone(), g.name.clone(), g.members.len()))
        .collect();
    ui.weak("Skupiny");
    if groups.is_empty() {
        ui.weak("Žádná – vytvoř ji ve fázi Scéna a animace.");
    }
    for (id, name, count) in groups {
        let text = RichText::new(format!("{name} ({count})"))
            .size(18.0)
            .strong();
        target_button(ui, editor, Target::Group(id), text);
    }

    ui.add_space(4.0);
    ui.weak("Objekty");
    let objects: Vec<(String, String)> = editor
        .session
        .project
        .objects
        .iter()
        .map(|o| (o.id.clone(), o.name.clone()))
        .collect();
    for (id, name) in objects {
        target_button(
            ui,
            editor,
            Target::Object(id),
            RichText::new(name).size(15.0),
        );
    }

    ui.add_space(4.0);
    ui.weak("Sdílený materiál (změní se všude)");
    let materials: Vec<(String, String, [u8; 3], usize)> = editor
        .session
        .project
        .materials
        .iter()
        .map(|m| {
            let places = editor.session.material_places(&m.id).len();
            (m.id.clone(), m.name.clone(), m.color, places)
        })
        .filter(|(.., places)| *places > 0)
        .collect();
    for (id, name, [r, g, b], places) in materials {
        let text =
            RichText::new(format!("{name} · míst: {places}")).color(Color32::from_rgb(r, g, b));
        target_button(ui, editor, Target::Material(id), text);
    }
}

/// Řádek nad ovládáním: co přesně se bude měnit.
fn scope(ui: &mut Ui, session: &mut Session, target: &Target) -> bool {
    let mut cover = false;
    let name = session.target_name(target);
    if let Target::Material(id) = target {
        let places: Vec<String> = session
            .material_places(id)
            .into_iter()
            .map(|p| p.label)
            .collect();
        ui.colored_label(
            ACCENT,
            format!(
                "SDÍLENÝ materiál „{name}“ – změní se všude: {}",
                places.join(" · ")
            ),
        );
        ui.weak("Tohle je záměrná úprava všech výskytů.");
        ui.horizontal(|ui| {
            ui.add_enabled(false, egui::Button::new("Na celé objekty včetně stěn"));
        });
        return cover;
    }
    let members: Vec<String> = session
        .target_members(target)
        .iter()
        .filter_map(|id| session.project.object(id))
        .map(|o| o.name.clone())
        .collect();
    let kind = if matches!(target, Target::Group(_)) {
        "skupina"
    } else {
        "objekt"
    };
    ui.colored_label(
        TARGET,
        format!("Jen {kind} „{name}“: {}", members.join(", ")),
    );
    ui.weak(if session.target_is_mixed(target) {
        "Členové mají různé materiály; první změna je sjednotí podle prvního."
    } else if session.target_material(target).is_none() {
        "Cíl zatím nemá materiál."
    } else if session.target_is_private(target) {
        "Cíl má vlastní materiál; změny se nikam jinam nepropíšou."
    } else {
        "Materiál používá i něco mimo cíl – první změna vytvoří místní kopii jen pro cíl."
    });
    let exceptions = session.face_exceptions(target);
    ui.horizontal(|ui| {
        cover = ui
            .add_enabled(
                !exceptions.is_empty(),
                egui::Button::new("Na celé objekty včetně stěn"),
            )
            .on_hover_text("Přepíše výjimky stěn, jen uvnitř vybraného cíle")
            .clicked();
        ui.weak(if exceptions.is_empty() {
            "Žádné stěny s vlastním materiálem.".to_owned()
        } else {
            format!(
                "Stěny s vlastním materiálem zůstanou: {}",
                exceptions.join(", ")
            )
        });
    });
    cover
}

/// Zajistí materiál cíle a provede s ním změnu.
fn change(editor: &mut Editor, target: &Target, apply: impl FnOnce(&mut Session, &str)) {
    match editor.session.isolate(target) {
        Ok(id) => apply(&mut editor.session, &id),
        Err(message) => editor.error(message),
    }
}

fn material(ui: &mut Ui, editor: &mut Editor) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new("MATERIÁL / EFEKT — co měním")
                .size(17.0)
                .strong(),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button("Zpět do scény (Esc)").clicked() {
                editor.queue.push(Action::SetView(View::Work));
            }
        });
    });
    let Some(target) = editor.target.clone() else {
        ui.label("V projektu není nic, na co hrát.");
        return;
    };
    if scope(ui, &mut editor.session, &target) {
        match editor.session.cover_faces(&target) {
            Ok(_) => editor.status = None,
            Err(message) => editor.error(message),
        }
    }

    let lead = editor
        .session
        .target_material(&target)
        .and_then(|id| editor.session.project.material(&id))
        .cloned();
    let presets = editor.session.target_presets(&target);
    let private = editor.session.target_is_private(&target);
    let (current, modified) = match &lead {
        Some(m) if private => (m.preset, editor.session.preset_modified(&m.id)),
        _ => (None, false),
    };
    ui.separator();
    ui.weak("Pozice – klávesy 1–9 nad písmeny");
    preset_bar(ui, editor, &presets, current, modified);

    ui.add_space(4.0);
    let effect = lead.as_ref().map(|m| (m.effect, m.shader.as_deref()));
    if let Some(choice) = effect_picker(ui, &editor.session, effect) {
        change(editor, &target, |s, id| choice.apply(s, id));
        return;
    }
    let Some(lead) = lead else {
        ui.weak("Cíl je zatím bílý. Vyber efekt.");
        return;
    };

    ui.horizontal(|ui| {
        if ui
            .button("Otevřít v Shaderové dílně")
            .on_hover_text("Kód shaderu pro právě ovládaný cíl")
            .clicked()
        {
            editor.queue.push(Action::OpenWorkshop);
        }
        let mut adopted = None;
        egui::ComboBox::from_id_salt("adopt")
            .selected_text("Převzít vzhled z materiálu…")
            .width(230.0)
            .show_ui(ui, |ui| {
                for other in &editor.session.project.materials {
                    if other.id != lead.id && ui.selectable_label(false, &other.name).clicked() {
                        adopted = Some(other.id.clone());
                    }
                }
            });
        if let Some(source) = adopted
            && let Err(message) = editor.session.adopt_material(&target, &source)
        {
            editor.error(message);
        }
    });

    colors(ui, editor, &target, &lead);
    sliders(ui, editor, &target, &lead);

    egui::CollapsingHeader::new("Vzhledy celé sestavy (Shift + 1–9)")
        .show(ui, |ui| looks_bar(ui, editor));
    ui.weak("Mezerník spustí nebo pozastaví animaci, Ctrl+S uloží projekt.");
    if let Some(status) = &editor.status {
        let color = if status.is_error {
            Color32::from_rgb(255, 110, 100)
        } else {
            ui.visuals().weak_text_color()
        };
        ui.colored_label(color, &status.text);
    }
}

fn colors(ui: &mut Ui, editor: &mut Editor, target: &Target, lead: &tms_core::Material) {
    let specs = editor.session.project.color_specs(lead);
    ui.horizontal_wrapped(|ui| {
        if lead.shader.is_some() {
            for spec in specs {
                let mut value = lead.colors.get(&spec.key).copied().unwrap_or(spec.default);
                let before = value;
                ui.label(&spec.label);
                ui.color_edit_button_srgb(&mut value);
                if value != before {
                    change(editor, target, |s, id| s.set_color(id, &spec.key, value));
                }
            }
            return;
        }
        let (mut color, mut background) = (lead.color, lead.background);
        ui.label("Barva vzoru");
        ui.color_edit_button_srgb(&mut color);
        ui.label("Pozadí");
        ui.color_edit_button_srgb(&mut background);
        if (color, background) != (lead.color, lead.background) {
            change(editor, target, |s, id| {
                if let Some(material) = s.project.material_mut(id) {
                    material.color = color;
                    material.background = background;
                }
            });
        }
    });
}

fn sliders(ui: &mut Ui, editor: &mut Editor, target: &Target, lead: &tms_core::Material) {
    for def in editor.session.project.param_specs(lead) {
        let mut value = lead.default_value(&def.key);
        let before = value;
        ui.horizontal(|ui| {
            ui.add_sized(
                vec2(190.0, 36.0),
                egui::Label::new(RichText::new(&def.label).size(19.0)),
            );
            let arrow = |text: &str| egui::Button::new(RichText::new(text).size(20.0));
            if ui.add_sized(vec2(40.0, 40.0), arrow("◀")).clicked() {
                value = (((value - def.step) * 1000.0).round() / 1000.0).max(def.min);
            }
            // Velký cíl pro rychlý zásah.
            ui.spacing_mut().slider_width = (ui.available_width() - 200.0).max(160.0);
            ui.spacing_mut().interact_size.y = 40.0;
            ui.spacing_mut().slider_rail_height = 14.0;
            ui.add(
                Slider::new(&mut value, def.min..=def.max)
                    .show_value(false)
                    .trailing_fill(true),
            );
            if ui.add_sized(vec2(40.0, 40.0), arrow("▶")).clicked() {
                value = (((value + def.step) * 1000.0).round() / 1000.0).min(def.max);
            }
            ui.label(RichText::new(format!("{value:.2}")).size(20.0).monospace());
            ui.weak(&def.unit);
        });
        if value != before {
            change(editor, target, |s, id| s.set_param(id, &def.key, value));
        }
    }
}
