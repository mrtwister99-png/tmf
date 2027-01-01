//! Shaderdex: přehled všech efektů s živou ukázkou. U vybraného je vidět
//! projekce na kouli a na krabici a vedle nich samotný shader na ploše,
//! takže jde poznat, co je co, bez nasazování na materiál.

use bevy_egui::egui::{self, Color32, RichText, Sense, TextureId, Ui, vec2};

use crate::actions::Editor;
use crate::looks_ui::{EffectChoice, effect_choices};

/// Co Shaderdex ukazuje. Ukázka se kreslí jen při rozbaleném panelu.
#[derive(Default)]
pub struct Dex {
    /// Vybraný efekt; `None` = zatím nic.
    pub shown: Option<EffectChoice>,
    /// Panel je rozbalený, takže má smysl kreslit ukázku.
    pub open: bool,
    /// Čas a fáze ukázky. Běží nezávisle na časové ose projektu, aby byl
    /// vzor v pohybu i při zastavené animaci.
    pub time: f64,
    pub phase: f64,
}

impl Dex {
    pub fn tick(&mut self, dt: f64) {
        if !self.open || dt.is_nan() || dt <= 0.0 {
            return;
        }
        self.time = (self.time + dt).rem_euclid(1024.0);
        self.phase = (self.phase + dt).rem_euclid(1024.0);
    }
}

/// Panel nad materiály. `preview` je obraz kamery náhledu.
pub fn panel(ui: &mut Ui, editor: &mut Editor, preview: TextureId) {
    let id = ui.make_persistent_id("shaderdex");
    let state =
        egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, false);
    let count = editor.session.project.shaders.len();
    let header = state.show_header(ui, |ui| {
        ui.strong(RichText::new("Shaderdex").size(16.0));
        ui.weak(format!("vlastních: {count}"));
    });
    let mut open = false;
    header.body(|ui| {
        open = true;
        body(ui, editor, preview);
    });
    editor.dex.open = open;
}

fn body(ui: &mut Ui, editor: &mut Editor, preview: TextureId) {
    let choices = effect_choices(&editor.session);
    // Vybraný efekt nemusí existovat: shader se mohl smazat.
    let known = editor
        .dex
        .shown
        .as_ref()
        .is_some_and(|shown| choices.iter().any(|(option, _)| option == shown));
    if !known {
        editor.dex.shown = None;
    }
    let label = editor
        .dex
        .shown
        .as_ref()
        .and_then(|shown| choices.iter().find(|(o, _)| o == shown))
        .map(|(_, label)| label.clone());
    match label {
        Some(label) => {
            // Tvary stojí v řadě, takže se z obrazu 4 : 3 ukáže jen prostředek.
            let width = ui.available_width();
            let image = egui::Image::new((preview, vec2(width, width * 0.375)))
                .uv(egui::Rect::from_min_max(
                    egui::pos2(0.0, 0.25),
                    egui::pos2(1.0, 0.75),
                ))
                .corner_radius(3.0)
                .sense(Sense::hover());
            ui.add(image)
                .on_hover_text("Koule, krabice a plocha se stejným shaderem");
            ui.label(
                RichText::new(label)
                    .strong()
                    .color(Color32::from_rgb(255, 150, 30)),
            );
            ui.weak("Koule · krabice · samotný shader na ploše. Hodnoty jsou výchozí z kódu.");
        }
        None => {
            ui.weak("Vyber efekt v seznamu a ukáže se na kouli, na krabici a na ploše.");
        }
    }

    let active = editor.materials.active.clone();
    if let Some(shown) = editor.dex.shown.clone()
        && let Some(id) = &active
    {
        let name = editor
            .session
            .project
            .material(id)
            .map_or_else(|| "?".to_owned(), |m| m.name.clone());
        if ui
            .button(format!("Dát materiálu „{name}“"))
            .on_hover_text("Nasadí vybraný efekt na materiál, se kterým se právě pracuje")
            .clicked()
        {
            shown.apply(&mut editor.session, id);
        }
    }

    ui.add_space(2.0);
    let mut picked = None;
    egui::ScrollArea::vertical()
        .id_salt("shaderdex-seznam")
        .max_height(200.0)
        .show(ui, |ui| {
            for (option, label) in &choices {
                let here = editor.dex.shown.as_ref() == Some(option);
                let used = matches!(option, EffectChoice::Shader(_));
                let text = if used {
                    RichText::new(label).strong()
                } else {
                    RichText::new(label)
                };
                if ui
                    .selectable_label(here, text)
                    .on_hover_text(if used {
                        "Shader projektu"
                    } else {
                        "Vestavěný efekt"
                    })
                    .clicked()
                {
                    picked = Some(option.clone());
                }
            }
        });
    if let Some(picked) = picked {
        editor.dex.shown = Some(picked);
        editor.dex.time = 0.0;
        editor.dex.phase = 0.0;
    }
}
