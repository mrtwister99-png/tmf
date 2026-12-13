//! Panel materiálů a Monster mód. Nic zde nemění klíče ani transformace.

use bevy_egui::egui::{self, Color32, RichText, Slider, Ui, vec2};
use tms_core::material::ParamDef;
use tms_core::{Face, Mapping, Object, Session, Shape};

use crate::actions::{Action, Editor, View};
use crate::looks_ui::looks_bar;
use crate::ui::{SliderSpec, slider_row};

const ACCENT: Color32 = Color32::from_rgb(255, 150, 30);

fn material_name(session: &Session, id: &str) -> String {
    session
        .project
        .material(id)
        .map_or_else(|| "?".into(), |m| m.name.clone())
}

/// Aktivní materiál musí existovat; jinak se vezme první.
fn keep_active_valid(editor: &mut Editor) {
    let session = &editor.session;
    let valid = editor
        .materials
        .active
        .as_deref()
        .is_some_and(|id| session.shown_material(id).is_some());
    if !valid {
        editor.materials.active = session.shown_materials().first().map(|m| m.id.clone());
    }
}

pub fn material_tab(ui: &mut Ui, editor: &mut Editor) {
    ui.heading("Vzhledy");
    looks_bar(ui, editor);
    ui.separator();
    if editor.session.stage().is_some() {
        ui.colored_label(
            ACCENT,
            "Zobrazuje se vyvolaný vzhled. Pro úpravy materiálů scény se vrať na scénu.",
        );
        if ui.button("Zpět na scénu").clicked() {
            editor.queue.push(Action::DismissLook);
        }
        return;
    }
    keep_active_valid(editor);
    material_list(ui, editor);
    let Some(id) = editor.materials.active.clone() else {
        ui.add_space(6.0);
        ui.label("Zatím tu není žádný materiál. Vytvoř první tlačítkem „+ Nové pruhy“.");
        if !editor.session.selection().is_empty() && ui.button("Bílý vzhled označeným").clicked()
        {
            editor.session.clear_materials();
        }
        return;
    };

    ui.add_space(4.0);
    let monster = egui::Button::new(RichText::new("▶ Monster mód").size(17.0).strong())
        .min_size(vec2(ui.available_width(), 32.0));
    if ui
        .add(monster)
        .on_hover_text("Živé hraní s aktivním materiálem")
        .clicked()
    {
        editor.queue.push(Action::SetView(View::Monster));
    }

    ui.separator();
    assignment(ui, editor);
    ui.separator();
    material_editor(ui, editor, &id);
}

fn material_list(ui: &mut Ui, editor: &mut Editor) {
    ui.heading("Materiály");
    let mut clicked = None;
    for material in &editor.session.project.materials {
        let used = editor.session.material_usage(&material.id).len();
        let label = format!("{} · objektů: {used}", material.name);
        let active = editor.materials.active.as_deref() == Some(material.id.as_str());
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(12.0, 12.0), egui::Sense::hover());
            let [r, g, b] = material.color;
            ui.painter()
                .rect_filled(rect, 2.0, Color32::from_rgb(r, g, b));
            if ui
                .selectable_label(active, label)
                .on_hover_text(format!("Efekt: {}", material.effect.label()))
                .clicked()
            {
                clicked = Some(material.id.clone());
            }
        });
    }
    if clicked.is_some() {
        editor.materials.active = clicked;
        editor.materials.confirm_delete = None;
    }

    ui.horizontal(|ui| {
        let active = editor.materials.active.clone();
        let mut created = None;
        if ui.button("+ Nové pruhy").clicked() {
            created = Some(editor.session.add_material());
        }
        if let Some(id) = &active {
            if ui
                .button("Duplikovat")
                .on_hover_text("Nezávislá kopie bez přiřazení")
                .clicked()
            {
                created = Some(editor.session.duplicate_material(id));
            }
            let confirming = editor.materials.confirm_delete.as_deref() == Some(id.as_str());
            let label = if confirming {
                "Opravdu smazat?"
            } else {
                "Smazat"
            };
            if ui
                .button(label)
                .on_hover_text("Plochy s tímto materiálem ho ztratí")
                .clicked()
            {
                if confirming {
                    editor.session.remove_material(id);
                    editor.materials.confirm_delete = None;
                } else {
                    editor.materials.confirm_delete = Some(id.clone());
                }
            }
        }
        match created {
            Some(Ok(id)) => editor.materials.active = Some(id),
            Some(Err(message)) => editor.error(message),
            None => {}
        }
    });
}

/// Co je v rozbalovacím seznamu zvoleno u více objektů.
enum Current<'a> {
    Same(Option<&'a str>),
    Mixed,
}

fn current_of<'a>(values: impl Iterator<Item = Option<&'a str>>) -> Current<'a> {
    let mut iter = values;
    let Some(first) = iter.next() else {
        return Current::Same(None);
    };
    if iter.all(|v| v == first) {
        Current::Same(first)
    } else {
        Current::Mixed
    }
}

/// Volba v seznamu materiálů.
enum Chosen {
    Nothing,
    Material(String),
    New,
}

/// Rozbalovací seznam materiálů. `none_label` je text volby „bez materiálu“.
fn material_combo(
    ui: &mut Ui,
    salt: &str,
    session: &Session,
    current: &Current,
    none_label: &str,
) -> Option<Chosen> {
    let text = match current {
        Current::Mixed => "různé".to_owned(),
        Current::Same(None) => none_label.to_owned(),
        Current::Same(Some(id)) => material_name(session, id),
    };
    let mut result = None;
    egui::ComboBox::from_id_salt(salt)
        .selected_text(text)
        .width(150.0)
        .show_ui(ui, |ui| {
            let none_active = matches!(current, Current::Same(None));
            if ui.selectable_label(none_active, none_label).clicked() {
                result = Some(Chosen::Nothing);
            }
            for material in &session.project.materials {
                let active = matches!(current, Current::Same(Some(id)) if *id == material.id);
                let [r, g, b] = material.color;
                let label = RichText::new(&material.name).color(Color32::from_rgb(r, g, b));
                if ui.selectable_label(active, label).clicked() {
                    result = Some(Chosen::Material(material.id.clone()));
                }
            }
            ui.separator();
            if ui.button("+ Nové pruhy").clicked() {
                result = Some(Chosen::New);
            }
        });
    result
}

/// Přiřazení materiálu celému povrchu a každé stěně zvlášť.
fn assignment(ui: &mut Ui, editor: &mut Editor) {
    ui.strong("Přiřazení");
    let count = editor.session.selection().len();
    if count == 0 {
        ui.weak("Označ objekty v seznamu vlevo (i celou skupinu).");
        return;
    }
    ui.label(format!("Označeno objektů: {count}"));
    let session = &editor.session;
    let selected: Vec<&Object> = session.selected_objects().collect();

    // Změny se sbírají a provedou až po vykreslení.
    let mut surface = None;
    let mut faces: Vec<(Face, Chosen)> = Vec::new();

    ui.horizontal(|ui| {
        ui.add_sized(vec2(110.0, 20.0), egui::Label::new("Celý povrch"));
        let current = current_of(selected.iter().map(|o| o.material.as_deref()));
        if let Some(chosen) = material_combo(ui, "surface", session, &current, "bílá") {
            surface = Some(chosen);
        }
    });

    let cubes: Vec<&&Object> = selected.iter().filter(|o| o.shape == Shape::Cube).collect();
    if cubes.is_empty() {
        ui.weak("Koule nemá samostatné stěny; materiál platí pro celý povrch.");
    } else {
        ui.add_space(2.0);
        ui.label("Stěny – každá může mít jiný materiál:");
        for face in Face::ALL {
            ui.horizontal(|ui| {
                ui.add_sized(vec2(110.0, 20.0), egui::Label::new(face.label()));
                let current = current_of(
                    cubes
                        .iter()
                        .map(|o| o.face_materials.get(&face).map(String::as_str)),
                );
                let salt = format!("face-{}", face.shader_index());
                if let Some(chosen) = material_combo(ui, &salt, session, &current, "jako povrch") {
                    faces.push((face, chosen));
                }
            });
        }
    }

    let mut new_material = None;
    let editor_session = &mut editor.session;
    let mut resolve = |chosen: Chosen, session: &mut Session| -> Option<Option<String>> {
        match chosen {
            Chosen::Nothing => Some(None),
            Chosen::Material(id) => Some(Some(id)),
            Chosen::New => match session.add_material() {
                Ok(id) => {
                    new_material = Some(id.clone());
                    Some(Some(id))
                }
                Err(message) => {
                    warn_text(&message);
                    None
                }
            },
        }
    };
    if let Some(chosen) = surface
        && let Some(id) = resolve(chosen, editor_session)
    {
        editor_session.set_surface_material(id.as_deref());
    }
    for (face, chosen) in faces {
        if let Some(id) = resolve(chosen, editor_session) {
            editor_session.set_selection_face(face, id.as_deref());
        }
    }
    if let Some(id) = new_material {
        editor.materials.active = Some(id);
    }

    ui.add_space(2.0);
    if ui
        .button("Bílý vzhled označeným")
        .on_hover_text("Odebere materiál kostky i všech stěn")
        .clicked()
    {
        editor.session.clear_materials();
    }
}

fn warn_text(message: &str) {
    bevy::log::warn!("{message}");
}

fn param_spec(def: &ParamDef) -> SliderSpec {
    SliderSpec::new(def.min..=def.max, def.min..=def.max, 0.01, def.step, 130.0)
}

fn live_buttons(ui: &mut Ui, session: &mut Session, id: &str) {
    let live = session.has_live(id);
    let on_look = session.stage().is_some();
    ui.horizontal_wrapped(|ui| {
        if ui
            .add_enabled(
                live && !on_look,
                egui::Button::new("Použít jako výchozí hodnoty materiálu"),
            )
            .on_disabled_hover_text("Nad vyvolaným vzhledem použij Aktualizovat.")
            .clicked()
        {
            session.apply_live(id);
        }
        if ui
            .add_enabled(live, egui::Button::new("Vrátit živé změny"))
            .clicked()
        {
            session.revert_live(id);
        }
    });
}

fn material_editor(ui: &mut Ui, editor: &mut Editor, id: &str) {
    let session = &mut editor.session;
    let Some(material) = session.project.material(id) else {
        return;
    };
    let effect = material.effect;
    let (mut name, mut mapping) = (material.name.clone(), material.mapping);
    let (mut color, mut background) = (material.color, material.background);

    ui.label(
        RichText::new(format!("Upravuješ: {name}"))
            .size(16.0)
            .color(ACCENT),
    );
    let usage = session.material_usage(id);
    if usage.is_empty() {
        ui.weak("Zatím není nikde použitý.");
    }
    for (object, whole, faces) in usage {
        let mut places = Vec::new();
        if whole {
            places.push("celý povrch".to_owned());
        }
        places.extend(faces.iter().map(|f| f.label().to_owned()));
        ui.weak(format!("• {object}: {}", places.join(", ")));
    }

    ui.push_id(id, |ui| {
        ui.horizontal(|ui| {
            ui.label("Název");
            let response = ui.text_edit_singleline(&mut name);
            if response.lost_focus() && name.trim().is_empty() {
                name = "Bez názvu".into();
            }
        });
        ui.horizontal(|ui| {
            ui.label("Mapování");
            for option in [Mapping::Object, Mapping::Assembly] {
                ui.radio_value(&mut mapping, option, option.label());
            }
        });
        ui.horizontal(|ui| {
            ui.label("Barva pruhu");
            ui.color_edit_button_srgb(&mut color);
            ui.label("Pozadí");
            ui.color_edit_button_srgb(&mut background);
        });
    });
    if let Some(material) = session.project.material_mut(id) {
        material.name = name;
        material.mapping = mapping;
        material.color = color;
        material.background = background;
    }

    ui.add_space(4.0);
    ui.label("Uložené výchozí hodnoty");
    for def in effect.params() {
        let Some(material) = session.project.material(id) else {
            return;
        };
        let mut value = material.default_value(def.key);
        let before = value;
        ui.label(format!("{} [{}]", def.label, def.unit));
        slider_row(ui, "", &mut value, &param_spec(def));
        if value != before {
            session.set_default_param(id, def.key, value);
        }
    }
    if session.has_live(id) {
        ui.colored_label(
            ACCENT,
            "Běží živé změny z Monster módu; do souboru se neukládají.",
        );
        live_buttons(ui, session, id);
    }
}

/// Monster mód: název aktivního materiálu a jeho živé parametry.
pub fn monster_panel(ui: &mut Ui, editor: &mut Editor) {
    keep_active_valid(editor);
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.strong("VZHLED CELÉ SESTAVY");
        ui.weak("klávesy 1–9 nad písmeny");
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button("Zpět do editoru (Esc)").clicked() {
                editor.queue.push(Action::SetView(View::Work));
            }
        });
    });
    looks_bar(ui, editor);
    ui.separator();

    let Some(id) = editor.materials.active.clone() else {
        ui.label("Žádný materiál k živému ovládání.");
        return;
    };
    let session = &mut editor.session;
    let Some(material) = session.shown_material(&id) else {
        return;
    };
    let effect = material.effect;
    let title = material.name.clone();

    let mut chosen = None;
    ui.horizontal_wrapped(|ui| {
        ui.weak("Posuvníky ovládají materiál:");
        ui.label(RichText::new(title).size(22.0).strong().color(ACCENT));
        if session.shown_materials().len() > 1 {
            for other in session.shown_materials() {
                let [r, g, b] = other.color;
                let live = if session.has_live(&other.id) {
                    " •"
                } else {
                    ""
                };
                let text = RichText::new(format!(" {}{live} ", other.name))
                    .size(16.0)
                    .color(Color32::from_rgb(r, g, b));
                let active = other.id == id;
                if ui
                    .add(egui::Button::selectable(active, text))
                    .on_hover_text("Ovládat posuvníky tento materiál")
                    .clicked()
                {
                    chosen = Some(other.id.clone());
                }
            }
        }
    });
    if let Some(chosen) = chosen {
        editor.materials.active = Some(chosen);
        return;
    }

    ui.add_space(6.0);
    for def in effect.params() {
        let mut value = session.param(&id, def.key);
        let before = value;
        ui.horizontal(|ui| {
            ui.add_sized(
                vec2(150.0, 40.0),
                egui::Label::new(RichText::new(def.label).size(20.0)),
            );
            let arrow = |text: &str| egui::Button::new(RichText::new(text).size(20.0));
            if ui.add_sized(vec2(40.0, 40.0), arrow("◀")).clicked() {
                value = (((value - def.step) * 1000.0).round() / 1000.0).max(def.min);
            }
            // Velký cíl pro rychlý zásah.
            ui.spacing_mut().slider_width = (ui.available_width() - 260.0).max(200.0);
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
            ui.weak(def.unit);
        });
        if value != before {
            session.set_live(&id, def.key, value);
        }
    }

    ui.add_space(6.0);
    live_buttons(ui, session, &id);
    ui.weak(
        "Posuvníky jsou dočasné; vzhled se jimi nezmění, dokud nedáš Aktualizovat. \
         Mezerník spustí nebo pozastaví animaci, Ctrl+S uloží projekt.",
    );
    if let Some(status) = &editor.status
        && status.is_error
    {
        ui.colored_label(Color32::from_rgb(255, 110, 100), &status.text);
    }
}
