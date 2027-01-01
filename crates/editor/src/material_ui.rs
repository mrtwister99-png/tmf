//! Panel materiálů a Monster mód. Nic zde nemění klíče ani transformace.

use bevy_egui::egui::{self, Color32, RichText, Ui, vec2};
use tms_core::{Face, Mapping, Object, ParamSpec, Session};

use crate::actions::{Action, Editor, RenameTarget, View};
use crate::looks_ui::{effect_picker, looks_bar, preset_bar};
use crate::ui::{SliderSpec, rename_field, slider_row, start_rename};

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
    egui::CollapsingHeader::new("Vzhledy celé sestavy (Shift + 1–9)")
        .show(ui, |ui| looks_bar(ui, editor));
    ui.separator();
    keep_active_valid(editor);
    material_list(ui, editor);
    let import = egui::Button::new("📂 Přidat shadery ze souborů")
        .min_size(vec2(ui.available_width(), 26.0));
    if ui
        .add(import)
        .on_hover_text("Vybere i víc souborů .wgsl najednou a přidá je mezi efekty")
        .clicked()
    {
        editor.queue.push(Action::ImportShaders);
    }
    let Some(id) = editor.materials.active.clone() else {
        ui.add_space(6.0);
        ui.label("Zatím tu není žádný materiál. Vytvoř první tlačítkem „+ Nový materiál“.");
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
        .on_hover_text("Živé hraní po skupinách")
        .clicked()
    {
        editor.queue.push(Action::SetView(View::Monster));
    }
    let workshop = egui::Button::new(RichText::new("Otevřít v Shaderové dílně").size(16.0))
        .min_size(vec2(ui.available_width(), 30.0));
    if ui
        .add(workshop)
        .on_hover_text("Kód shaderu aktivního materiálu s živým náhledem")
        .clicked()
    {
        editor.queue.push(Action::OpenWorkshop);
    }

    ui.separator();
    assignment(ui, editor);
    ui.separator();
    material_editor(ui, editor, &id);
}

/// Řádek seznamu: co se o materiálu kreslí, bez půjčky na editor.
struct Row {
    id: String,
    name: String,
    color: [u8; 3],
    effect: String,
    used: usize,
    group: Option<String>,
}

fn rows(editor: &Editor) -> Vec<Row> {
    let session = &editor.session;
    session
        .project
        .materials
        .iter()
        .map(|material| Row {
            id: material.id.clone(),
            name: material.name.clone(),
            color: material.color,
            effect: session
                .project
                .effect_label(material.effect, material.shader.as_deref())
                .to_owned(),
            used: session.material_usage(&material.id).len(),
            group: material.group.clone(),
        })
        .collect()
}

/// Jeden materiál. Do skupiny se přesouvá pravým tlačítkem, aby řádek
/// zůstal v úzkém panelu čitelný.
fn material_row(
    ui: &mut Ui,
    row: &Row,
    active: bool,
    groups: &[(String, String)],
    clicked: &mut Option<String>,
    moved: &mut Option<(String, Option<String>)>,
) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(12.0, 12.0), egui::Sense::hover());
        let [r, g, b] = row.color;
        ui.painter()
            .rect_filled(rect, 2.0, Color32::from_rgb(r, g, b));
        let label = format!("{} \u{00b7} objektů: {}", row.name, row.used);
        let response = ui.selectable_label(active, label).on_hover_text(format!(
            "Efekt: {}\n\nPravým tlačítkem přesuneš materiál do skupiny.",
            row.effect
        ));
        if response.clicked() {
            *clicked = Some(row.id.clone());
        }
        response.context_menu(|ui| {
            ui.label("Přesunout do skupiny:");
            for (id, name) in groups {
                let here = row.group.as_deref() == Some(id.as_str());
                if ui.selectable_label(here, name).clicked() {
                    *moved = Some((row.id.clone(), Some(id.clone())));
                    ui.close();
                }
            }
            if ui
                .selectable_label(row.group.is_none(), "Bez skupiny")
                .clicked()
            {
                *moved = Some((row.id.clone(), None));
                ui.close();
            }
            if groups.is_empty() {
                ui.weak("Skupinu založíš tlačítkem „+ Skupina“ nahoře.");
            }
        });
    });
}

fn material_list(ui: &mut Ui, editor: &mut Editor) {
    ui.horizontal(|ui| {
        ui.heading("Materiály");
        if ui
            .button("+ Skupina")
            .on_hover_text("Přihrádka pro třídění dlouhého seznamu; na vzhled nemá vliv")
            .clicked()
            && let Err(message) = editor.session.add_material_group()
        {
            editor.error(message);
        }
    });
    let rows = rows(editor);
    let groups: Vec<(String, String)> = editor
        .session
        .project
        .material_groups
        .iter()
        .map(|g| (g.id.clone(), g.name.clone()))
        .collect();
    let active = editor.materials.active.clone();
    let mut clicked = None;
    let mut moved = None;
    let mut removed = None;
    let mut done = None;

    for (id, name) in &groups {
        let state = egui::collapsing_header::CollapsingState::load_with_default_open(
            ui.ctx(),
            ui.make_persistent_id(("skupina materiálů", id)),
            true,
        );
        let header = state.show_header(ui, |ui| {
            let target = RenameTarget::MaterialGroup(id.clone());
            if let Some(editing) = editor.rename.as_mut().filter(|r| r.target == target) {
                done = rename_field(ui, editing);
                return;
            }
            let count = rows
                .iter()
                .filter(|r| r.group.as_deref() == Some(id.as_str()))
                .count();
            let title = RichText::new(format!("{name} ({count})")).strong();
            if ui
                .selectable_label(false, title)
                .on_hover_text("Dvojklik přejmenuje")
                .double_clicked()
            {
                editor.rename = Some(start_rename(target, name));
            }
            if ui
                .small_button("✖")
                .on_hover_text("Zruší přihrádku; materiály v ní zůstanou, jen bez skupiny")
                .clicked()
            {
                removed = Some(id.clone());
            }
        });
        header.body(|ui| {
            let mut empty = true;
            for row in rows
                .iter()
                .filter(|r| r.group.as_deref() == Some(id.as_str()))
            {
                empty = false;
                let active = active.as_deref() == Some(row.id.as_str());
                material_row(ui, row, active, &groups, &mut clicked, &mut moved);
            }
            if empty {
                ui.weak("Prázdná. Materiál sem dáš pravým tlačítkem na jeho řádku.");
            }
        });
    }
    if !groups.is_empty() {
        ui.add_space(2.0);
        ui.weak("Bez skupiny:");
    }
    for row in rows.iter().filter(|r| r.group.is_none()) {
        let active = active.as_deref() == Some(row.id.as_str());
        material_row(ui, row, active, &groups, &mut clicked, &mut moved);
    }

    if let Some((material, group)) = moved {
        editor
            .session
            .set_material_group(&material, group.as_deref());
    }
    if let Some(id) = removed {
        editor.session.remove_material_group(&id);
    }
    if let Some(confirmed) = done
        && let Some(finished) = editor.rename.take()
        && confirmed
        && let RenameTarget::MaterialGroup(id) = &finished.target
    {
        editor.session.rename_material_group(id, &finished.text);
    }
    if clicked.is_some() {
        editor.materials.active = clicked;
        editor.materials.confirm_delete = None;
    }

    ui.horizontal(|ui| {
        let active = editor.materials.active.clone();
        let mut created = None;
        if ui.button("+ Nový materiál").clicked() {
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
            if ui.button("+ Nový materiál").clicked() {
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

    // Stěny se řídí tvarem prvního označeného objektu, který nějaké má; ostatní
    // tvary se tu přeskočí.
    let shape = selected
        .iter()
        .map(|o| o.shape)
        .find(|s| !s.faces().is_empty());
    let with_faces: Vec<&&Object> = selected.iter().filter(|o| Some(o.shape) == shape).collect();
    if let Some(shape) = shape {
        ui.add_space(2.0);
        ui.label("Stěny – každá může mít jiný materiál:");
        if with_faces.len() < selected.len() {
            ui.weak("Týká se jen objektů stejného tvaru.");
        }
        for &face in shape.faces() {
            ui.horizontal(|ui| {
                ui.add_sized(vec2(110.0, 20.0), egui::Label::new(shape.face_label(face)));
                let current = current_of(
                    with_faces
                        .iter()
                        .map(|o| o.face_materials.get(&face).map(String::as_str)),
                );
                let salt = format!("face-{}", face.shader_index());
                if let Some(chosen) = material_combo(ui, &salt, session, &current, "jako povrch") {
                    faces.push((face, chosen));
                }
            });
        }
    } else {
        ui.weak("Koule a sken nemají samostatné stěny; materiál platí pro celý povrch.");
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

/// Barvy, které deklaruje vlastní shader; mění se rovnou na materiálu.
fn shader_colors(ui: &mut Ui, session: &mut Session, id: &str) {
    let Some(material) = session.project.material(id) else {
        return;
    };
    let colors: Vec<(String, String, [u8; 3])> = session
        .project
        .color_specs(material)
        .into_iter()
        .map(|c| {
            let value = material.colors.get(&c.key).copied().unwrap_or(c.default);
            (c.key, c.label, value)
        })
        .collect();
    ui.horizontal_wrapped(|ui| {
        for (key, label, mut value) in colors {
            let before = value;
            ui.label(label);
            ui.color_edit_button_srgb(&mut value);
            if value != before {
                session.set_color(id, &key, value);
            }
        }
    });
}

fn param_spec(def: &ParamSpec) -> SliderSpec {
    SliderSpec::new(def.min..=def.max, def.min..=def.max, 0.01, def.step, 130.0)
}

fn material_editor(ui: &mut Ui, editor: &mut Editor, id: &str) {
    ui.strong("Pozice materiálu");
    let Some(material) = editor.session.project.material(id) else {
        return;
    };
    let (presets, current) = (material.presets.clone(), material.preset);
    let modified = editor.session.preset_modified(id);
    preset_bar(ui, editor, &presets, current, modified);
    let session = &mut editor.session;
    let effect = session
        .project
        .material(id)
        .map(|m| (m.effect, m.shader.as_deref()));
    if let Some(choice) = effect_picker(ui, session, effect) {
        choice.apply(session, id);
    }
    let Some(material) = session.project.material(id) else {
        return;
    };
    let custom = material.shader.is_some();
    let specs = session.project.param_specs(material);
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
        if mapping == Mapping::Assembly {
            ui.weak("Na koulích vzor vždy drží na povrchu a točí se s nimi.");
        }
        if !custom {
            ui.horizontal(|ui| {
                ui.label("Barva vzoru");
                ui.color_edit_button_srgb(&mut color);
                ui.label("Pozadí");
                ui.color_edit_button_srgb(&mut background);
            });
        }
    });
    if let Some(material) = session.project.material_mut(id) {
        material.name = name;
        material.mapping = mapping;
        material.color = color;
        material.background = background;
    }
    shader_colors(ui, session, id);

    ui.add_space(4.0);
    ui.label("Hodnoty materiálu");
    for def in &specs {
        let Some(material) = session.project.material(id) else {
            return;
        };
        let mut value = material.default_value(&def.key);
        let before = value;
        if def.unit.is_empty() {
            ui.label(&def.label);
        } else {
            ui.label(format!("{} [{}]", def.label, def.unit));
        }
        slider_row(ui, "", &mut value, &param_spec(def));
        if value != before {
            session.set_param(id, &def.key, value);
        }
    }
}
