//! Monster mód: vlevo CÍL (kde hraju), vpravo EFEKT (co měním), uprostřed
//! projekční obraz.
//! Výběr cíle je nezávislý na výběru ve scéně. Skupina a objekt dostanou
//! místní kopii materiálu až při první skutečné změně.

use bevy_egui::egui::{self, Color32, RichText, Slider, Ui, vec2};
use tms_core::{Session, Target};

use crate::actions::{Action, Editor, View};
use crate::audio_ui;
use crate::looks_ui::{effect_grid, looks_bar, preset_bar};
use crate::ui::{stepped, wheel_value};

const ACCENT: Color32 = Color32::from_rgb(255, 150, 30);
const TARGET: Color32 = Color32::from_rgb(90, 210, 130);

pub fn targets_panel(ui: &mut Ui, editor: &mut Editor) {
    egui::ScrollArea::vertical()
        .id_salt("monster-targets")
        .auto_shrink([false, false])
        .show(ui, |ui| targets(ui, editor));
}

pub fn effects_panel(ui: &mut Ui, editor: &mut Editor) {
    egui::ScrollArea::vertical()
        .id_salt("monster-material")
        .auto_shrink([false, false])
        .show(ui, |ui| material(ui, editor));
}

/// Tlačítko jednoho cíle přes celou šířku sloupce.
fn target_button(ui: &mut Ui, editor: &mut Editor, target: Target, text: RichText) {
    let selected = editor.target.as_ref() == Some(&target);
    let size = vec2(ui.available_width(), 30.0);
    let button = egui::Button::selectable(selected, text)
        .truncate()
        .min_size(size);
    if ui.add_sized(size, button).clicked() {
        editor.target = Some(target);
    }
}

fn targets(ui: &mut Ui, editor: &mut Editor) {
    ui.label(RichText::new("CÍL — kde hraju").size(17.0).strong());
    ui.weak("Šipky: nahoru/dolů cíl, vlevo/vpravo efekt.");
    ui.weak("F1–F8 skupina, Shift+F1–F8 efekt, R nahrávka jízdy, P smyčka.");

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
    for (index, (id, name, count)) in groups.into_iter().enumerate() {
        let target = Target::Group(id);
        // Prvních osm skupin má svou klávesu, nahraná jízda svou značku.
        let key = if index < 8 {
            format!("F{} · ", index + 1)
        } else {
            String::new()
        };
        let mark = if editor.session.recording() == Some(&target) {
            " ●"
        } else if editor.session.ride_playing(&target) {
            " ▶"
        } else if editor.session.ride(&target).is_some() {
            " ⏸"
        } else {
            ""
        };
        let text = RichText::new(format!("{key}{name} ({count}){mark}"))
            .size(18.0)
            .strong();
        target_button(ui, editor, target, text);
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
    egui::CollapsingHeader::new("Sdílený materiál (změní se všude)").show(ui, |ui| {
        for (id, name, [r, g, b], places) in materials {
            let text =
                RichText::new(format!("{name} · míst: {places}")).color(Color32::from_rgb(r, g, b));
            target_button(ui, editor, Target::Material(id), text);
        }
    });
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
    if !exceptions.is_empty() {
        ui.weak(format!(
            "Stěny s vlastním materiálem zůstanou: {}",
            exceptions.join(", ")
        ));
        cover = ui
            .button("Na celé objekty včetně stěn")
            .on_hover_text("Přepíše výjimky stěn, jen uvnitř vybraného cíle")
            .clicked();
    }
    cover
}

/// Zajistí materiál cíle a provede s ním změnu. Zásah se zapíše i do
/// nahrávané jízdy, takže ji plní celý panel.
fn change(editor: &mut Editor, target: &Target, apply: impl FnOnce(&mut Session, &str)) {
    editor.change_target(target, apply);
}

/// Nahrávání a smyčka živé jízdy cíle.
fn ride_bar(ui: &mut Ui, editor: &mut Editor, target: &Target) {
    let recording = editor.session.recording() == Some(target);
    let playing = editor.session.ride_playing(target);
    let ride = editor
        .session
        .ride(target)
        .map(|r| (r.length_s, r.moves.len()));
    let position = editor.session.ride_time(target).unwrap_or(0.0);
    ui.horizontal(|ui| {
        let label = if recording {
            "■ Hotovo (R)"
        } else {
            "● Nahrát jízdu (R)"
        };
        let mut button = egui::Button::new(RichText::new(label).size(15.0));
        if recording {
            button = button.fill(Color32::from_rgb(170, 45, 45));
        }
        if ui
            .add_sized(vec2(160.0, 30.0), button)
            .on_hover_text("Nahraje, co teď s cílem uděláš, a pak to hraje pořád dokola")
            .clicked()
        {
            editor.queue.push(Action::ToggleRecord);
        }
        let Some((length, count)) = ride else {
            return;
        };
        let loop_label = if playing {
            "⏸ Smyčka (P)"
        } else {
            "▶ Smyčka (P)"
        };
        if ui
            .add_sized(
                vec2(120.0, 30.0),
                egui::Button::selectable(playing, loop_label),
            )
            .clicked()
        {
            editor.queue.push(Action::ToggleRideLoop);
        }
        if ui
            .small_button("✖")
            .on_hover_text("Smazat nahrávku cíle")
            .clicked()
        {
            editor.queue.push(Action::DeleteRide);
        }
        ui.weak(format!("{length:.1} s · {count} zásahů"));
    });
    if recording {
        ui.colored_label(
            Color32::from_rgb(255, 110, 100),
            format!("● NAHRÁVÁM {position:.1} s – cokoliv teď uděláš, se bude opakovat."),
        );
    } else if let Some((length, _)) = ride
        && playing
    {
        ui.add(
            egui::ProgressBar::new((position / length.max(0.1)) as f32)
                .desired_height(6.0)
                .fill(TARGET),
        );
    }
}

fn material(ui: &mut Ui, editor: &mut Editor) {
    ui.label(RichText::new("EFEKT — co měním").size(17.0).strong());
    ui.horizontal(|ui| {
        for (label, hint, enabled, action) in [
            ("Zpět", "Ctrl+Z", editor.session.can_undo(), Action::Undo),
            ("Znovu", "Ctrl+Y", editor.session.can_redo(), Action::Redo),
        ] {
            if ui
                .add_enabled(enabled, egui::Button::new(label))
                .on_hover_text(hint)
                .clicked()
            {
                editor.queue.push(action);
            }
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button("Zpět do scény (Esc)").clicked() {
                editor.queue.push(Action::SetView(View::Work));
            }
        });
    });
    ui.separator();
    // Měřáky hudby: při hraní má být na první pohled vidět, že se chytá beat.
    if editor.audio.listening() {
        audio_ui::meters(ui, editor, false);
        ui.separator();
    }
    let Some(target) = editor.target.clone() else {
        ui.label("V projektu není nic, na co hrát.");
        return;
    };
    ride_bar(ui, editor, &target);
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
    ui.add_space(4.0);
    let effect = lead.as_ref().map(|m| (m.effect, m.shader.as_deref()));
    if let Some(choice) = effect_grid(ui, &editor.session, effect) {
        change(editor, &target, |s, id| choice.apply(s, id));
        return;
    }
    ui.separator();
    ui.weak("Pozice – klávesy 1–9 nad písmeny");
    preset_bar(ui, editor, &presets, current, modified);
    ui.add_space(4.0);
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
            .width(200.0)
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
    ui.weak("Kolečko myši nad posuvníkem jde po krocích. Mezerník spustí nebo pozastaví animaci, Ctrl+S uloží projekt.");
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
            ui.label(RichText::new(&def.label).size(16.0));
            ui.weak(&def.unit);
        });
        ui.horizontal(|ui| {
            let arrow = |text: &str| egui::Button::new(RichText::new(text).size(18.0));
            let limits = def.min..=def.max;
            if ui.add_sized(vec2(36.0, 34.0), arrow("◀")).clicked() {
                value = stepped(value, -def.step, &limits);
            }
            // Velký cíl pro rychlý zásah.
            ui.spacing_mut().slider_width = (ui.available_width() - 110.0).max(120.0);
            ui.spacing_mut().interact_size.y = 34.0;
            ui.spacing_mut().slider_rail_height = 12.0;
            let mut slider = ui.add(
                Slider::new(&mut value, limits.clone())
                    .show_value(false)
                    .trailing_fill(true),
            );
            // Kolečko myši dělá totéž co šipky, jen bez trefování se do nich.
            wheel_value(ui, &mut slider, &mut value, &limits, def.step);
            if ui.add_sized(vec2(36.0, 34.0), arrow("▶")).clicked() {
                value = stepped(value, def.step, &limits);
            }
            ui.label(RichText::new(format!("{value:.2}")).size(17.0).monospace());
        });
        if value != before {
            change(editor, target, |s, id| s.set_param(id, &def.key, value));
        }
    }
}
