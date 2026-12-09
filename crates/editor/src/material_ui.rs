//! Panel materiálů a Monster mód. Nic zde nemění klíče ani transformace.

use bevy_egui::egui::{self, Color32, RichText, Slider, Ui, vec2};
use tms_core::{Face, Mapping, Session, Shape};

use crate::actions::{Action, Editor, View};

const ACCENT: Color32 = Color32::from_rgb(255, 150, 30);

fn material_name(session: &Session, id: &str) -> String {
    session
        .project
        .material(id)
        .map_or_else(|| "?".into(), |m| m.name.clone())
}

/// Aktivní materiál musí existovat; jinak se vezme první.
fn keep_active_valid(editor: &mut Editor) {
    let project = &editor.session.project;
    let valid = editor
        .materials
        .active
        .as_deref()
        .is_some_and(|id| project.material(id).is_some());
    if !valid {
        editor.materials.active = project.materials.first().map(|m| m.id.clone());
    }
}

pub fn material_tab(ui: &mut Ui, editor: &mut Editor) {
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
    assignment(ui, editor, &id);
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

/// Přiřazení celým kostkám a jednotlivé stěně.
fn assignment(ui: &mut Ui, editor: &mut Editor, id: &str) {
    ui.strong("Přiřazení");
    let count = editor.session.selection().len();
    if count == 0 {
        ui.weak("Označ objekty v seznamu vlevo (i celou skupinu).");
        return;
    }
    ui.label(format!("Označeno objektů: {count}"));
    let name = material_name(&editor.session, id);
    if ui.button(format!("Přiřadit „{name}“ označeným")).clicked() {
        editor.session.assign_material(id);
    }
    if ui
        .button("Bílý vzhled označeným")
        .on_hover_text("Odebere materiál kostky i všech stěn")
        .clicked()
    {
        editor.session.clear_materials();
    }

    let [object_id] = editor.session.selection() else {
        ui.weak("Pro přepsání jedné stěny označ jen jednu krychli.");
        return;
    };
    let object_id = object_id.clone();
    let Some(object) = editor.session.project.object(&object_id) else {
        return;
    };
    ui.add_space(4.0);
    if object.shape == Shape::Sphere {
        ui.weak("Koule nemá samostatné stěny; materiál platí pro celý povrch.");
        return;
    }
    ui.label(format!("Stěny kostky „{}“:", object.name));
    let mut picked = None;
    for face in Face::ALL {
        let current = object
            .face_material(face)
            .map_or_else(|| "bílá".into(), |m| material_name(&editor.session, m));
        let note = if object.face_materials.contains_key(&face) {
            " (přepsáno)"
        } else {
            ""
        };
        let selected = editor.materials.face == Some(face);
        if ui
            .selectable_label(selected, format!("{}: {current}{note}", face.label()))
            .clicked()
        {
            picked = Some(face);
        }
    }
    let overridden = editor
        .materials
        .face
        .is_some_and(|f| object.face_materials.contains_key(&f));
    if picked.is_some() {
        editor.materials.face = picked;
    }
    let face = editor.materials.face;
    ui.horizontal(|ui| {
        if ui
            .add_enabled(face.is_some(), egui::Button::new("Přepsat stěnu"))
            .on_hover_text("Na zvolenou stěnu dá aktivní materiál")
            .clicked()
            && let Some(face) = face
        {
            editor.session.set_face_material(&object_id, face, Some(id));
        }
        if ui
            .add_enabled(overridden, egui::Button::new("Odebrat přepsání"))
            .clicked()
            && let Some(face) = face
        {
            editor.session.set_face_material(&object_id, face, None);
        }
    });
}

fn live_buttons(ui: &mut Ui, session: &mut Session, id: &str) {
    let live = session.has_live(id);
    ui.horizontal_wrapped(|ui| {
        if ui
            .add_enabled(
                live,
                egui::Button::new("Použít jako výchozí hodnoty materiálu"),
            )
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
        ui.spacing_mut().slider_width = 190.0;
        ui.add(Slider::new(&mut value, def.min..=def.max).max_decimals(2));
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
    let Some(id) = editor.materials.active.clone() else {
        editor.queue.push(Action::SetView(View::Work));
        return;
    };
    let session = &mut editor.session;
    let Some(material) = session.project.material(&id) else {
        return;
    };
    let effect = material.effect;
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(&material.name)
                .size(26.0)
                .strong()
                .color(ACCENT),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button("Zpět do editoru (Esc)").clicked() {
                editor.queue.push(Action::SetView(View::Work));
            }
        });
    });

    ui.add_space(6.0);
    for def in effect.params() {
        let mut value = session.param(&id, def.key);
        let before = value;
        ui.horizontal(|ui| {
            ui.add_sized(
                vec2(150.0, 40.0),
                egui::Label::new(RichText::new(def.label).size(20.0)),
            );
            // Velký cíl pro rychlý zásah.
            ui.spacing_mut().slider_width = (ui.available_width() - 150.0).max(200.0);
            ui.spacing_mut().interact_size.y = 40.0;
            ui.spacing_mut().slider_rail_height = 14.0;
            ui.add(
                Slider::new(&mut value, def.min..=def.max)
                    .show_value(false)
                    .trailing_fill(true),
            );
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
        "Posuvníky jsou dočasné. Uložení projektu zapíše jen potvrzené výchozí hodnoty. \
         Mezerník spustí nebo pozastaví animaci kostek, Ctrl+S uloží.",
    );
    if let Some(status) = &editor.status
        && status.is_error
    {
        ui.colored_label(Color32::from_rgb(255, 110, 100), &status.text);
    }
}
