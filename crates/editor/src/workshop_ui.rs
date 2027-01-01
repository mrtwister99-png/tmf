//! Shaderová dílna: zdrojový kód, náhled na kostce a ovládání parametrů.
//! Nic odtud nemění scénu, dokud uživatel nedá „Použít na materiál“.

use bevy_egui::egui::text::LayoutJob;
use bevy_egui::egui::{
    self, Color32, Key, Modifiers, Panel, RichText, Sense, Slider, TextBuffer, TextStyle,
    TextureId, Ui, vec2,
};
use tms_core::Mapping;
use tms_core::shader::TEMPLATES;

use crate::actions::{Action, Editor, View, Workshop};

const ACCENT: Color32 = Color32::from_rgb(255, 150, 30);
const ERROR: Color32 = Color32::from_rgb(255, 110, 100);
const OK: Color32 = Color32::from_rgb(90, 210, 130);

pub fn draw(ctx: &egui::Context, root: &mut Ui, editor: &mut Editor, preview: TextureId) {
    shortcuts(ctx, editor);
    let Some(workshop) = editor.workshop.as_mut() else {
        editor.view = View::Work;
        return;
    };
    let material = editor
        .session
        .project
        .material(&workshop.draft.material)
        .map_or_else(|| "?".to_owned(), |m| m.name.clone());
    let places = editor.session.material_places(&workshop.draft.material);
    let mut actions = Vec::new();
    let target = workshop
        .target
        .as_ref()
        .map(|t| editor.session.target_name(t));
    let apply_label = target.as_ref().map_or_else(
        || "✔ Použít na materiál".to_owned(),
        |name| format!("✔ Použít na „{name}“"),
    );

    Panel::top("workshop-bar").show(root, |ui| {
        header(ui, workshop, &material, &apply_label, &mut actions);
    });
    Panel::right("workshop-preview")
        .exact_size(520.0)
        .show(root, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                preview_column(ui, workshop, preview);
                ui.separator();
                if let Some(target) = &target {
                    ui.colored_label(ACCENT, format!("Použije se jen na „{target}“."));
                    ui.weak("Ostatní výskyty materiálu a stěny s vlastním materiálem zůstanou.");
                }
                ui.strong(format!("Materiál „{material}“ je přiřazený:"));
                if places.is_empty() {
                    ui.weak("nikde");
                }
                for place in &places {
                    ui.weak(format!("• {}", place.label));
                }
            });
        });
    Panel::bottom("workshop-messages")
        .exact_size(96.0)
        .show(root, |ui| messages(ui, workshop));
    egui::CentralPanel::default().show(root, |ui| code_editor(ui, workshop));

    dialogs(ctx, editor);
    editor.queue.extend(actions);
}

fn shortcuts(ctx: &egui::Context, editor: &mut Editor) {
    let Some(workshop) = editor.workshop.as_ref() else {
        return;
    };
    if editor.confirm.is_some() || workshop.confirm_leave || workshop.choose_place.is_some() {
        return;
    }
    if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Enter)) {
        editor.queue.push(Action::TryDraft);
    }
    // V poli s kódem Esc jen ukončí psaní.
    if !ctx.text_edit_focused() && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
        editor.queue.push(Action::CloseWorkshop);
    }
}

fn header(
    ui: &mut Ui,
    workshop: &mut Workshop,
    material: &str,
    apply_label: &str,
    actions: &mut Vec<Action>,
) {
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.heading("Shaderová dílna");
        ui.label(format!("· materiál „{material}“"));
        ui.separator();
        ui.label("Název shaderu");
        ui.add(egui::TextEdit::singleline(&mut workshop.draft.name).desired_width(220.0));
        if workshop.draft.is_changed() {
            ui.colored_label(ACCENT, "• nepoužitý návrh");
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button("Zpět do editoru").clicked() {
                actions.push(Action::CloseWorkshop);
            }
        });
    });
    ui.horizontal(|ui| {
        ui.menu_button("Nový ze šablony", |ui| {
            for (index, (name, _)) in TEMPLATES.iter().enumerate() {
                if ui.button(*name).clicked() {
                    workshop.draft.use_template(index);
                    workshop.note = format!("Šablona {name}. Scéna se zatím nezměnila.");
                    ui.close();
                }
            }
        });
        if ui
            .button("📂 Otevřít soubor")
            .on_hover_text("Načte kód shaderu ze souboru .wgsl nebo .txt")
            .clicked()
        {
            actions.push(Action::OpenShaderFile);
        }
        if ui
            .button("📂 Přidat soubory do efektů")
            .on_hover_text(
                "Vybere i víc souborů najednou a každý přidá do efektů projektu.                  Kód v editoru ani scéna se nemění.",
            )
            .clicked()
        {
            actions.push(Action::ImportShaders);
        }
        if ui
            .button("Duplikovat")
            .on_hover_text("Další úpravy půjdou do nového shaderu")
            .clicked()
        {
            workshop.draft.make_copy();
            workshop.note = format!("Vlastní kopie „{}“.", workshop.draft.name);
        }
        ui.separator();
        let try_button = egui::Button::new(RichText::new("▶ Vyzkoušet").size(16.0).strong());
        if ui
            .add(try_button)
            .on_hover_text("Ctrl+Enter – přeloží jen pro náhled")
            .clicked()
        {
            actions.push(Action::TryDraft);
        }
        let current = workshop.draft.preview_is_current();
        let apply = egui::Button::new(RichText::new(apply_label).size(16.0).strong());
        if ui
            .add_enabled(current, apply)
            .on_disabled_hover_text("Kód se od náhledu liší. Nejdřív dej Vyzkoušet.")
            .clicked()
        {
            actions.push(Action::ApplyDraft);
        }
        let add = egui::Button::new(RichText::new("➕ Přidat efekt").size(16.0).strong());
        if ui
            .add_enabled(current, add)
            .on_hover_text("Přidá shader do seznamu efektů; na scéně nic nezmění")
            .on_disabled_hover_text("Kód se od náhledu liší. Nejdřív dej Vyzkoušet.")
            .clicked()
        {
            actions.push(Action::AddEffect);
        }
    });
    ui.add_space(4.0);
}

fn preview_column(ui: &mut Ui, workshop: &mut Workshop, preview: TextureId) {
    if workshop.draft.preview_is_current() {
        ui.colored_label(OK, "Náhled = kód v editoru");
    } else {
        ui.colored_label(ACCENT, "Náhled ukazuje starší verzi kódu – dej Vyzkoušet");
    }
    let width = ui.available_width();
    let image = egui::Image::new((preview, vec2(width, width * 0.75))).sense(Sense::drag());
    let response = ui.add(image).on_hover_text("Tažením otočíš kostku");
    if response.dragged() {
        let delta = response.drag_delta();
        workshop.yaw -= delta.x * 0.01;
        workshop.pitch = (workshop.pitch - delta.y * 0.01).clamp(-1.4, 1.4);
    }
    ui.horizontal(|ui| {
        let label = if workshop.playing {
            "⏸ Pozastavit"
        } else {
            "▶ Spustit náhled"
        };
        if ui.button(label).clicked() {
            workshop.playing = !workshop.playing;
        }
        ui.separator();
        ui.label("Mapování");
        for option in [Mapping::Object, Mapping::Assembly] {
            ui.radio_value(&mut workshop.draft.mapping, option, option.label());
        }
    });

    ui.separator();
    ui.strong("Parametry (deklarované v kódu)");
    let draft = &mut workshop.draft;
    ui.spacing_mut().slider_width = 260.0;
    for spec in &draft.compiled.numbers {
        let value = draft.values.entry(spec.key.clone()).or_insert(spec.default);
        let limits = spec.min..=spec.max;
        let mut slider = ui.add(
            Slider::new(value, limits.clone())
                .text(&spec.label)
                .max_decimals(3),
        );
        crate::ui::wheel_value(ui, &mut slider, value, &limits, spec.step);
    }
    for spec in &draft.compiled.colors {
        let value = draft.colors.entry(spec.key.clone()).or_insert(spec.default);
        ui.horizontal(|ui| {
            ui.color_edit_button_srgb(value);
            ui.label(&spec.label);
        });
    }
    if draft.compiled.numbers.is_empty() && draft.compiled.colors.is_empty() {
        ui.weak("Kód žádné nedeklaruje. Příklad: //! param rozestup \"Rozestup pásů\" 0.1 1 0.3");
    }
}

fn messages(ui: &mut Ui, workshop: &Workshop) {
    egui::ScrollArea::vertical().show(ui, |ui| {
        if let Some(error) = &workshop.draft.error {
            let text = RichText::new(format!("Chyba – {error}"))
                .color(ERROR)
                .monospace();
            ui.label(text);
            ui.weak("Řádek je místo, kde si překladač chyby všiml; hledej i kousek před ním.");
        }
        if !workshop.note.is_empty() {
            ui.label(&workshop.note);
        }
        ui.weak(
            "Ctrl+Enter vyzkouší. K dispozici: s.pos, s.uv, s.face, s.radius, s.time, s.phase, s.local, s.world, s.up, \
             band(poloha, šířka), hash(vec3). Cykly nejsou povolené.",
        );
    });
}

fn code_editor(ui: &mut Ui, workshop: &mut Workshop) {
    let font = TextStyle::Monospace.resolve(ui.style());
    let error_line = workshop.draft.error.as_ref().and_then(|e| e.line);
    egui::ScrollArea::both()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.horizontal_top(|ui| {
                let mut numbers = LayoutJob::default();
                let count = workshop.draft.text.split('\n').count();
                for line in 1..=count {
                    let color = if error_line == Some(line) {
                        ERROR
                    } else {
                        ui.visuals().weak_text_color()
                    };
                    let format = egui::TextFormat::simple(font.clone(), color);
                    let mark = if error_line == Some(line) { "▶" } else { " " };
                    let end = if line == count { "" } else { "\n" };
                    numbers.append(&format!("{mark}{line:>3}{end}"), 0.0, format);
                }
                ui.vertical(|ui| {
                    // Stejné odsazení shora, jaké má textové pole.
                    ui.add_space(2.0);
                    ui.add(egui::Label::new(numbers).extend());
                });
                let mono = font.clone();
                let mut layouter = |ui: &Ui, text: &dyn TextBuffer, _wrap: f32| {
                    let job = LayoutJob::simple(
                        text.as_str().to_owned(),
                        mono.clone(),
                        ui.visuals().text_color(),
                        f32::INFINITY,
                    );
                    ui.painter().layout_job(job)
                };
                ui.add(
                    egui::TextEdit::multiline(&mut workshop.draft.text)
                        .id_salt("shader-code")
                        .code_editor()
                        .desired_rows(30)
                        .desired_width(f32::INFINITY)
                        .layouter(&mut layouter),
                );
            });
        });
}

fn dialogs(ctx: &egui::Context, editor: &mut Editor) {
    let Some(workshop) = editor.workshop.as_mut() else {
        return;
    };
    if workshop.confirm_leave {
        let mut leave = false;
        egui::Modal::new("workshop-leave".into()).show(ctx, |ui| {
            ui.heading("Nepoužitý návrh shaderu");
            ui.label("Návrh není použitý na materiál a odchodem se ztratí.");
            ui.label("Scéna zůstane, jak je.");
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button("Vrátit se do dílny").clicked() {
                    workshop.confirm_leave = false;
                }
                if ui.button("Zahodit změny").clicked() {
                    leave = true;
                }
            });
        });
        if leave {
            editor.view = workshop.back;
            editor.workshop = None;
        }
        return;
    }

    let Some(places) = workshop.choose_place.clone() else {
        return;
    };
    let material = workshop.draft.material.clone();
    let session = &mut editor.session;
    egui::Modal::new("workshop-shared".into()).show(ctx, |ui| {
        ui.heading("Materiál je sdílený");
        ui.label(format!(
            "Stejný materiál je na {} místech. Kam shader použít?",
            places.len()
        ));
        ui.add_space(6.0);
        if ui
            .button(format!("Všude (na {} místech)", places.len()))
            .clicked()
        {
            workshop.apply(session, &material);
        }
        ui.add_space(4.0);
        ui.label("Nebo jen na jedno místo – vznikne samostatná kopie materiálu:");
        for place in &places {
            if ui.button(format!("Jen {}", place.label)).clicked() {
                match session.split_material(&material, place) {
                    Ok(copy) => {
                        workshop.apply(session, &copy);
                        editor.materials.active = Some(copy);
                    }
                    Err(message) => {
                        workshop.note = message;
                        workshop.choose_place = None;
                    }
                }
            }
        }
        ui.add_space(6.0);
        if ui.button("Zrušit").clicked() {
            workshop.choose_place = None;
        }
    });
}
