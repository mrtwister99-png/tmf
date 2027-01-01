//! Rozhraní v egui. Mění stav přes [`Session`]; operace se soubory, přehrávání
//! a klíče řadí jako [`Action`], aby proběhly až po zpracování všech polí.

use bevy::prelude::{Local, Res, ResMut, Result, UVec2};
use bevy_egui::egui::text::{CCursor, CCursorRange};
use bevy_egui::egui::{
    self, Align2, Color32, DragValue, FontId, Key, KeyboardShortcut, Modifiers, Panel, Pos2, Rect,
    RichText, Sense, Slider, SliderClamping, Stroke, TextureId, Ui, vec2,
};
use bevy_egui::{EguiContexts, EguiTextureHandle};
use tms_core::camera::{Fly, Ray, WORK_FOV_Y_DEG, fly, lift, look, ray_mesh, ray_object, view_ray};
use tms_core::project::{
    MAX_DURATION_S, MAX_FOV_DEG, MAX_LENS_SHIFT, MAX_POSITION, MAX_ROTATION_DEG, MAX_SCALE,
    MIN_DURATION_S, MIN_FOV_DEG, MIN_SCALE,
};
use tms_core::{Mode, Object, Session, Shape};

use crate::actions::{Action, Editor, Rename, RenameTarget, View, allowed};
use crate::align_ui;
use crate::audio_ui;
use crate::dex_ui;
use crate::material_ui::material_tab;
use crate::monster_ui;
use crate::output::{self, Display};
use crate::scan_mask_editor::Textures;
use crate::scan_ui;
use crate::scene::Views;
use crate::shape_ui;
use crate::workshop_ui;

const ACCENT: Color32 = Color32::from_rgb(255, 150, 30);
const KEY_COLOR: Color32 = Color32::from_rgb(255, 210, 60);

/// Boční panely Monster módu. Jsou ze všech fází s obrazem projektoru
/// nejširší, takže určují místo pro obraz ve všech (viz [`projector_image`]).
const STAGE_LEFT: f32 = 270.0;
const STAGE_RIGHT: f32 = 400.0;

pub fn draw(
    mut contexts: EguiContexts,
    mut editor: ResMut<Editor>,
    mut views: ResMut<Views>,
    mut textures: Local<Option<(TextureId, TextureId, TextureId)>>,
    images: Res<bevy::prelude::Assets<bevy::prelude::Image>>,
    mut scan_textures: Local<Textures>,
) -> Result {
    let (work_texture, projector_texture, preview_texture) = *textures.get_or_insert_with(|| {
        (
            contexts.add_image(EguiTextureHandle::Strong(views.work.clone())),
            contexts.add_image(EguiTextureHandle::Strong(views.projector.clone())),
            contexts.add_image(EguiTextureHandle::Strong(views.preview.clone())),
        )
    });
    let ctx = contexts.ctx_mut()?;
    let editor = &mut *editor;
    editor.typing = ctx.text_edit_focused();

    if !matches!(editor.view, View::Workshop | View::Scan) {
        shortcuts(ctx, editor);
    }

    let mut root = Ui::new(
        ctx.clone(),
        "root".into(),
        egui::UiBuilder::new()
            .layer_id(egui::LayerId::background())
            .max_rect(ctx.viewport_rect()),
    );

    let resolution = images
        .get(&views.projector)
        .map_or(UVec2::ONE, |i| i.size());

    // Dílna má vlastní lištu; odchází se z ní jen tlačítkem Zpět.
    if editor.view == View::Workshop {
        workshop_ui::draw(ctx, &mut root, editor, preview_texture);
        confirm_dialog(ctx, editor);
        record_history(ctx, editor);
        return Ok(());
    }

    if editor.view == View::Scan {
        scan_ui::draw(ctx, &mut root, editor, &mut scan_textures, preview_texture);
        confirm_dialog(ctx, editor);
        record_history(ctx, editor);
        return Ok(());
    }

    // Horní lišta je ve všech pohledech, aby šlo mezi nimi přepínat.
    Panel::top("toolbar").show(&mut root, |ui| toolbar(ui, editor));

    if editor.view == View::Monster {
        editor.ensure_target();
        Panel::left("monster-targets")
            .exact_size(STAGE_LEFT)
            .show(&mut root, |ui| monster_ui::targets_panel(ui, editor));
        Panel::right("monster-effects")
            .exact_size(STAGE_RIGHT)
            .show(&mut root, |ui| monster_ui::effects_panel(ui, editor));
        egui::CentralPanel::default().show(&mut root, |ui| {
            projector_image(ui, projector_texture, resolution, Sense::hover());
        });
        confirm_dialog(ctx, editor);
        record_history(ctx, editor);
        return Ok(());
    }

    if editor.view == View::Projector {
        Panel::right("projector-controls")
            .exact_size(340.0)
            .show(&mut root, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| projector_settings(ui, editor));
            });
        Panel::bottom("transport").show(&mut root, |ui| transport(ui, editor));
        egui::CentralPanel::default().show(&mut root, |ui| {
            if editor.flying {
                fly_view(ui, editor, projector_texture, resolution);
            } else {
                projector_view(ui, editor, projector_texture, resolution);
            }
        });
        confirm_dialog(ctx, editor);
        record_history(ctx, editor);
        return Ok(());
    }

    // Pořadí je záměrné: vlastnosti se zpracují dřív než časová osa a výběr,
    // takže rozepsaná hodnota se potvrdí ještě pro původní objekt a čas.
    Panel::left("objects")
        .exact_size(320.0)
        .show(&mut root, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                // Nový výběr se uplatní až po zpracování polí vlastností.
                let clicked = object_list(ui, editor);
                ui.separator();
                inspector(ui, editor);
                match clicked {
                    Some(Pick::Only(id)) => editor.session.select_only(&id),
                    Some(Pick::Toggle(id)) => editor.session.toggle_selected(&id),
                    Some(Pick::Group(id)) => editor.session.select_group(&id),
                    None => {}
                }
            });
        });
    Panel::bottom("timeline")
        .exact_size(150.0)
        .show(&mut root, |ui| timeline(ui, editor));
    Panel::right("materials")
        .exact_size(300.0)
        .show(&mut root, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                audio_ui::panel(ui, editor);
                ui.separator();
                dex_ui::panel(ui, editor, preview_texture);
                ui.separator();
                ui.strong("Materiály a stěny");
                ui.separator();
                material_tab(ui, editor);
            });
        });
    // Vždy jen jedna scéna přes celý střed.
    egui::CentralPanel::default().show(&mut root, |ui| {
        work_view(ui, editor, &mut views, work_texture);
    });

    confirm_dialog(ctx, editor);
    record_history(ctx, editor);
    Ok(())
}

/// Uzavře krok historie, jakmile uživatel nic nedrží a nepíše; celé tažení
/// posuvníku nebo let kamerou je tak jeden krok Zpět.
fn record_history(ctx: &egui::Context, editor: &mut Editor) {
    let idle = ctx.input(|i| {
        !i.pointer.any_down()
            && i.keys_down.is_empty()
            && i.smooth_scroll_delta() == egui::Vec2::ZERO
    });
    if idle && !ctx.text_edit_focused() {
        editor.session.commit_history();
    }
}

fn projector_view(ui: &mut Ui, editor: &mut Editor, texture: TextureId, resolution: UVec2) {
    if editor.shaping.is_some() {
        ui.colored_label(
            ACCENT,
            "ÚPRAVA TVARU – táhni rohy tam, kde jsou na skutečné krabici, Esc = hotovo",
        );
        ui.weak("Protější roh zůstává na místě, takže se krabice protáhne. Obrysy svítí i na projektoru.");
        let sense = Sense::click_and_drag();
        let response = projector_image(ui, texture, resolution, sense);
        shape_ui::interact(ui, editor, &response);
        return;
    }
    if editor.align.is_some() {
        ui.colored_label(
            ACCENT,
            "SROVNÁVÁNÍ – táhni rohy na skutečné krabice, Esc = hotovo",
        );
        ui.weak("Dívej se na krabice, ne na monitor. Fialový kříž svítí i na projektoru.");
        let sense = Sense::click_and_drag();
        let response = projector_image(ui, texture, resolution, sense);
        align_ui::interact(ui, editor, &response);
        return;
    }
    ui.strong("Projekční náhled");
    ui.weak("Co tady zarámuješ, přesně tak uvidíš v Monster módu i na projektoru.");
    let response = projector_image(ui, texture, resolution, Sense::hover());
    if editor.output.pattern {
        let resolution = editor.session.project.projector.resolution;
        output::test_pattern(ui.painter(), response.rect, resolution);
    }
}

/// Spodní lišta fáze Projektor: jen přehrávání, žádné klíče.
fn transport(ui: &mut Ui, editor: &mut Editor) {
    ui.horizontal(|ui| {
        let label = if editor.session.is_playing() {
            "⏸ Pozastavit"
        } else {
            "▶ Přehrát"
        };
        if ui.button("⏮ Na začátek").clicked() {
            editor.queue.push(Action::Rewind);
        }
        if ui.button(label).on_hover_text("Mezerník").clicked() {
            editor.queue.push(Action::TogglePlay);
        }
        ui.monospace(format!("{:.3} s", editor.session.time()));
        ui.weak("Objekty ani klíče se v této fázi neupravují.");
    });
}

fn shortcuts(ctx: &egui::Context, editor: &mut Editor) {
    if ctx.text_edit_focused() || editor.confirm.is_some() {
        return;
    }
    if editor.flying && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
        editor.queue.push(Action::ToggleProjectorControl);
    }
    if editor.align.is_some() && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
        editor.queue.push(Action::ToggleAlign);
    }
    if editor.shaping.is_some() && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
        editor.queue.push(Action::ToggleShaping);
    }
    if editor.output.is_live() && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::B)) {
        editor.queue.push(Action::ToggleBlackout);
    }
    // Při hraní jen zkratky, které nemohou omylem upravit scénu.
    let playing = editor.view == View::Monster;
    if playing && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
        editor.queue.push(Action::SetView(View::Work));
    }
    let command_shift = Modifiers::COMMAND | Modifiers::SHIFT;
    // Specifičtější zkratky musí být první.
    let table = [
        (command_shift, Key::S, Action::SaveAs),
        (command_shift, Key::Z, Action::Redo),
        (Modifiers::COMMAND, Key::Z, Action::Undo),
        (Modifiers::COMMAND, Key::Y, Action::Redo),
        (Modifiers::COMMAND, Key::D, Action::Duplicate),
        (Modifiers::NONE, Key::Delete, Action::DeleteObjects),
        (Modifiers::COMMAND, Key::S, Action::Save),
        (Modifiers::COMMAND, Key::G, Action::CreateGroup),
        (Modifiers::COMMAND, Key::O, Action::OpenProject),
        (Modifiers::COMMAND, Key::N, Action::NewProject),
        (Modifiers::NONE, Key::Space, Action::TogglePlay),
        (Modifiers::NONE, Key::Home, Action::Rewind),
        (Modifiers::NONE, Key::K, Action::InsertKey),
        (Modifiers::NONE, Key::F, Action::ResetWorkView),
    ];
    // Listování při hraní; dřív než widgety, ať šipky nesebere posuvník.
    let arrows = [
        (Key::ArrowUp, Action::StepTarget(false)),
        (Key::ArrowDown, Action::StepTarget(true)),
        (Key::ArrowLeft, Action::StepEffect(false)),
        (Key::ArrowRight, Action::StepEffect(true)),
    ];
    for (key, action) in arrows {
        if playing && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, key)) {
            editor.queue.push(action);
        }
    }
    // Pult pro hraní: F1–F8 skupina, Shift+F1–F8 efekt, R nahrávka, P smyčka.
    let pads = [
        Key::F1,
        Key::F2,
        Key::F3,
        Key::F4,
        Key::F5,
        Key::F6,
        Key::F7,
        Key::F8,
    ];
    for (index, key) in pads.into_iter().enumerate() {
        if !playing {
            break;
        }
        let slot = index as u8 + 1;
        if ctx.input_mut(|i| i.consume_key(Modifiers::SHIFT, key)) {
            editor.queue.push(Action::PickEffect(slot));
        } else if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, key)) {
            editor.queue.push(Action::PickGroup(slot));
        }
    }
    let ride_keys = [
        (Key::R, Action::ToggleRecord),
        (Key::P, Action::ToggleRideLoop),
    ];
    for (key, action) in ride_keys {
        if playing && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, key)) {
            editor.queue.push(action);
        }
    }
    for (modifiers, key, action) in table {
        let live = matches!(
            action,
            Action::Save | Action::TogglePlay | Action::Rewind | Action::Undo | Action::Redo
        );
        if (playing && !live) || !allowed(editor.view, action) {
            continue;
        }
        if ctx.input_mut(|i| i.consume_shortcut(&KeyboardShortcut::new(modifiers, key))) {
            editor.queue.push(action);
        }
    }
}

fn toolbar(ui: &mut Ui, editor: &mut Editor) {
    ui.add_space(4.0);
    // V Monster módu zůstávají jen záložky pohledů. Místo po liště souborů
    // se ale drží prázdné, aby lišta byla ve všech fázích stejně vysoká
    // a obraz projektoru při přepnutí fáze nepodskočil.
    if editor.view == View::Monster {
        // Řádek tlačítek i mezera před ním, aby lišta seděla na pixel.
        ui.add_space(button_row(ui) + ui.spacing().item_spacing.y);
    } else {
        file_bar(ui, editor);
    }
    ui.add_space(2.0);
    ui.horizontal(|ui| {
        for (label, view, color) in [
            (
                "1 · Scéna a animace",
                View::Work,
                Color32::from_rgb(255, 85, 0),
            ),
            (
                "2 · Projektor",
                View::Projector,
                Color32::from_rgb(255, 230, 0),
            ),
            (
                "3 · Monster mód",
                View::Monster,
                Color32::from_rgb(0, 150, 95),
            ),
        ] {
            let text = RichText::new(format!("   {label}   ")).size(16.0).strong();
            let response = ui.selectable_label(editor.view == view, text);
            let thickness = if editor.view == view { 5.0 } else { 3.0 };
            let line = Rect::from_min_size(
                response.rect.left_bottom() + vec2(0.0, 1.0),
                vec2(response.rect.width(), thickness),
            );
            ui.painter().rect_filled(line, 2.0, color);
            if response.clicked() && editor.view != view {
                editor.queue.push(Action::SetView(view));
            }
        }
        // Dílna je nástroj vedle fází, ne další fáze.
        ui.add_space(24.0);
        ui.separator();
        ui.add_space(8.0);
        if ui
            .button("Shaderová dílna")
            .on_hover_text("Shader právě ovládaného materiálu")
            .clicked()
        {
            editor.queue.push(Action::OpenWorkshop);
        }
        if ui
            .button("Scan dílna")
            .on_hover_text("3D model z fotek; s označeným skenem ho jde nahradit")
            .clicked()
        {
            editor.queue.push(Action::OpenScan);
        }
        ui.separator();
        output_bar(ui, editor);
    });
    ui.add_space(8.0);
    let mut dismiss = false;
    ui.horizontal_wrapped(|ui| match &editor.status {
        Some(status) => {
            if ui.small_button("×").on_hover_text("Skrýt zprávu").clicked() {
                dismiss = true;
            }
            let color = if status.is_error {
                Color32::from_rgb(255, 110, 100)
            } else {
                ui.visuals().weak_text_color()
            };
            ui.colored_label(color, &status.text);
        }
        None => {
            ui.weak("Připraveno.");
        }
    });
    if dismiss {
        editor.status = None;
    }
    ui.add_space(2.0);
}

/// Stav skutečného projektoru; je vidět ve všech fázích.
fn output_bar(ui: &mut Ui, editor: &mut Editor) {
    let output = &editor.output;
    if output.is_live() {
        let (text, color) = if output.blackout {
            ("TMA", ACCENT)
        } else if output.pattern {
            ("Testovací obrazec", ACCENT)
        } else if output.wanted == Some(output::Place::Window) {
            ("Běží zkušební okno", Color32::from_rgb(110, 220, 130))
        } else {
            ("Projektor svítí", Color32::from_rgb(110, 220, 130))
        };
        ui.colored_label(color, RichText::new(text).strong());
        if ui
            .selectable_label(output.blackout, "Tma (B)")
            .on_hover_text("Projektor zhasne, vše ostatní běží dál")
            .clicked()
        {
            editor.queue.push(Action::ToggleBlackout);
        }
        if ui.button("Vypnout obraz").clicked() {
            editor.queue.push(Action::StopOutput);
        }
    } else if output.wanted.is_some() {
        let red = Color32::from_rgb(255, 110, 100);
        ui.colored_label(red, RichText::new("Projektor odpojen, čekám").strong());
        if ui.button("Nečekat").clicked() {
            editor.queue.push(Action::StopOutput);
        }
    } else if let Some(label) = output.target().map(Display::label) {
        if ui
            .button(RichText::new("▶ Pustit na projektor").strong())
            .on_hover_text(label)
            .clicked()
        {
            editor.queue.push(Action::StartOutput);
        }
    } else {
        ui.weak("Projektor nepřipojen").on_hover_text(format!(
            "{}\n\n{}",
            output.seen(),
            output::CONNECT_HINT
        ));
    }
}

/// Výběr displeje a obsahu výstupu ve fázi Projektor.
fn output_settings(ui: &mut Ui, editor: &mut Editor) {
    ui.heading("Skutečný projektor");
    let output = &mut editor.output;
    let target = output.target().map(|d| d.name.clone());
    if target.is_none() {
        ui.label("Není vidět žádný další displej.");
        ui.weak(output::CONNECT_HINT);
        ui.weak("Jakmile ho Windows ukážou jako druhou plochu, program ho najde sám.");
    }
    for display in &output.displays {
        if display.editor {
            ui.weak(format!("{} (tento počítač)", display.label()));
        } else {
            let selected = target.as_ref() == Some(&display.name);
            if ui.radio(selected, display.label()).clicked() {
                output.chosen = Some(display.name.clone());
                // Svítící obraz se rovnou přesune.
                if matches!(output.wanted, Some(output::Place::Display(_))) {
                    editor.queue.push(Action::StartOutput);
                }
            }
        }
    }
    if ui
        .button("Hledat znovu")
        .on_hover_text("Projde displeje znovu a napíše, co vidí")
        .clicked()
    {
        editor.queue.push(Action::FindDisplays);
    }
    ui.horizontal(|ui| {
        if output.wanted.is_some() {
            if ui.button("Vypnout obraz").clicked() {
                editor.queue.push(Action::StopOutput);
            }
            return;
        }
        let ready = target.is_some();
        let start = egui::Button::new(RichText::new("▶ Pustit na projektor").strong());
        if ui.add_enabled(ready, start).clicked() {
            editor.queue.push(Action::StartOutput);
        }
        if ui
            .button("Zkusit v okně")
            .on_hover_text("Ukáže v okně totéž, co by svítil projektor")
            .clicked()
        {
            editor.queue.push(Action::TryOutput);
        }
    });
    ui.add_enabled(
        editor.align.is_none(),
        egui::Checkbox::new(&mut editor.output.pattern, "Testovací obrazec"),
    )
    .on_hover_text("Zaostři a vyrovnej projektor: čtverce mají být čtverce");
    ui.add_space(4.0);
    align_ui::panel(ui, editor);
    ui.add_space(4.0);
    shape_ui::panel(ui, editor);
    ui.separator();
}

fn file_bar(ui: &mut Ui, editor: &mut Editor) {
    ui.horizontal(|ui| {
        for (label, hint, action) in [
            ("Nový", "Ctrl+N", Action::NewProject),
            ("Otevřít…", "Ctrl+O", Action::OpenProject),
            ("Uložit", "Ctrl+S", Action::Save),
            ("Uložit jako…", "Ctrl+Shift+S", Action::SaveAs),
        ] {
            if ui.button(label).on_hover_text(hint).clicked() {
                editor.queue.push(action);
            }
        }
        ui.separator();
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
        ui.separator();
        if editor.view == View::Work {
            ui.label("Režim:");
            let mode = editor.session.mode();
            for (label, target) in [("Rozmístění", Mode::Layout), ("Animace", Mode::Animation)] {
                let text = RichText::new(label).size(15.0).strong();
                if ui.selectable_label(mode == target, text).clicked() {
                    editor.queue.push(Action::SetMode(target));
                }
            }
            ui.separator();
        }
        let dirty = if editor.session.is_dirty() {
            " • neuložené změny"
        } else {
            ""
        };
        ui.label(format!("{}{dirty}", editor.file_name()));
    });
}

/// Co uživatel v seznamu objektů právě zvolil.
enum Pick {
    Only(String),
    Toggle(String),
    Group(String),
}

/// Pole pro přejmenování. Vrací `Some(true)` po potvrzení, `Some(false)` po
/// zrušení a `None`, dokud se píše.
pub(crate) fn rename_field(ui: &mut Ui, rename: &mut Rename) -> Option<bool> {
    let length = rename.text.chars().count();
    let mut output = egui::TextEdit::singleline(&mut rename.text)
        .desired_width(180.0)
        .show(ui);
    if rename.focus {
        // Celý název označený, takže psaní ho rovnou nahradí.
        output.response.request_focus();
        output.state.cursor.set_char_range(Some(CCursorRange::two(
            CCursor::new(0),
            CCursor::new(length),
        )));
        output.state.store(ui.ctx(), output.response.id);
        rename.focus = false;
        return None;
    }
    output
        .response
        .lost_focus()
        .then(|| !ui.input(|i| i.key_pressed(Key::Escape)))
}

pub(crate) fn start_rename(target: RenameTarget, name: &str) -> Rename {
    Rename {
        target,
        text: name.to_owned(),
        focus: true,
    }
}

/// Řádek objektu: zaškrtávátko přidává do výběru, klik na název vybere jen
/// tento objekt (s Ctrl nebo Shift také přidává), dvojklik přejmenuje.
fn object_row(
    ui: &mut Ui,
    session: &Session,
    object: &Object,
    rename: &mut Option<Rename>,
    done: &mut Option<bool>,
    pick: &mut Option<Pick>,
) {
    ui.horizontal(|ui| {
        let selected = session.is_selected(&object.id);
        let mut checked = selected;
        if ui.checkbox(&mut checked, "").changed() {
            *pick = Some(Pick::Toggle(object.id.clone()));
        }
        let target = RenameTarget::Object(object.id.clone());
        if let Some(editing) = rename.as_mut().filter(|r| r.target == target) {
            *done = rename_field(ui, editing);
            return;
        }
        let keys = object.keys.len();
        let mut label = if keys == 0 {
            object.name.clone()
        } else {
            format!("{}  (klíčů: {keys})", object.name)
        };
        if session.has_draft(&object.id) {
            label.push_str("  • póza bez klíče");
        }
        let shape = match object.shape {
            Shape::Cube => "krychle",
            Shape::Sphere => "koule",
            Shape::Mesh => "sken",
            Shape::Cylinder => "válec",
            Shape::Cone => "kužel",
            Shape::Pyramid => "jehlan",
            Shape::Pyramid3 => "trojboký jehlan",
        };
        let response = ui
            .selectable_label(selected, label)
            .on_hover_text(format!("{shape}, ID: {} · dvojklik přejmenuje", object.id));
        if response.double_clicked() {
            *rename = Some(start_rename(target, &object.name));
        } else if response.clicked() {
            let add = ui.input(|i| i.modifiers.command || i.modifiers.shift);
            *pick = Some(if add {
                Pick::Toggle(object.id.clone())
            } else {
                Pick::Only(object.id.clone())
            });
        }
    });
}

fn object_list(ui: &mut Ui, editor: &mut Editor) -> Option<Pick> {
    ui.heading("Objekty");
    ui.horizontal_wrapped(|ui| {
        for (label, shape) in [
            ("+ Krychle", Shape::Cube),
            ("+ Koule", Shape::Sphere),
            ("+ Válec", Shape::Cylinder),
            ("+ Kužel", Shape::Cone),
            ("+ Jehlan", Shape::Pyramid),
            ("+ Jehlan 3b", Shape::Pyramid3),
        ] {
            if ui.button(label).clicked() {
                editor.queue.push(Action::AddObject(shape));
            }
        }
    });
    ui.horizontal(|ui| {
        let any = !editor.session.selection().is_empty();
        if ui
            .add_enabled(any, egui::Button::new("Duplikovat"))
            .on_hover_text("Ctrl+D")
            .clicked()
        {
            editor.queue.push(Action::Duplicate);
        }
        if ui
            .add_enabled(any, egui::Button::new("Smazat"))
            .on_hover_text("Delete")
            .clicked()
        {
            editor.queue.push(Action::DeleteObjects);
        }
    });
    ui.weak("Ctrl+klik označí víc, dvojklik na název přejmenuje.");

    let session = &editor.session;
    let rename = &mut editor.rename;
    let mut done = None;
    let mut pick = None;
    let active = session.selected_group().map(|g| g.id.as_str());
    for group in &session.project.groups {
        ui.horizontal(|ui| {
            let target = RenameTarget::Group(group.id.clone());
            if let Some(editing) = rename.as_mut().filter(|r| r.target == target) {
                ui.label("Skupina:");
                done = rename_field(ui, editing);
                return;
            }
            let title = RichText::new(format!("Skupina: {}", group.name)).strong();
            let response = ui
                .selectable_label(active == Some(group.id.as_str()), title)
                .on_hover_text("Označit celou skupinu · dvojklik přejmenuje");
            if response.double_clicked() {
                *rename = Some(start_rename(target.clone(), &group.name));
            } else if response.clicked() {
                pick = Some(Pick::Group(group.id.clone()));
            }
            if ui.small_button("přejmenovat").clicked() {
                *rename = Some(start_rename(target, &group.name));
            }
        });
        ui.indent(&group.id, |ui| {
            for object in group
                .members
                .iter()
                .filter_map(|id| session.project.object(id))
            {
                object_row(ui, session, object, rename, &mut done, &mut pick);
            }
        });
    }
    for object in &session.project.objects {
        let grouped = session
            .project
            .groups
            .iter()
            .any(|g| g.members.contains(&object.id));
        if !grouped {
            object_row(ui, session, object, rename, &mut done, &mut pick);
        }
    }
    let can_group = session.selection().len() >= 2 && active.is_none();
    if let Some(confirmed) = done
        && let Some(finished) = editor.rename.take()
        && confirmed
        && !finished.text.trim().is_empty()
    {
        match finished.target {
            RenameTarget::Object(id) => editor.session.rename_object(&id, &finished.text),
            RenameTarget::Group(id) => editor
                .session
                .rename_group(&id, finished.text.trim().to_owned()),
            // Skupiny materiálů se přejmenovávají ve svém panelu.
            RenameTarget::MaterialGroup(_) => {}
        }
    }
    if ui
        .add_enabled(
            can_group,
            egui::Button::new("Vytvořit skupinu z označených"),
        )
        .on_hover_text("Ctrl+G")
        .clicked()
    {
        editor.queue.push(Action::CreateGroup);
    }
    pick
}

fn projector_settings(ui: &mut Ui, editor: &mut Editor) {
    output_settings(ui, editor);
    ui.heading("Poloha a záběr");
    let label = if editor.flying {
        "Opustit kameru (Esc)"
    } else {
        "Vstoupit do kamery"
    };
    if ui
        .button(RichText::new(label).strong())
        .on_hover_text("Ruční řízení projektoru šipkami a myší")
        .clicked()
    {
        editor.queue.push(Action::ToggleProjectorControl);
    }
    ui.add_space(4.0);
    let projector = &mut editor.session.project.projector;
    ui.label("Pozice [m]");
    axis_sliders(
        ui,
        &mut projector.position,
        SliderSpec::new(-15.0..=15.0, -MAX_POSITION..=MAX_POSITION, 0.02, 0.1, 110.0),
    );
    ui.label("Směr pohledu [°]");
    ui.weak("X sklon, Y otočení, Z náklon");
    axis_sliders(
        ui,
        &mut projector.rotation_deg,
        SliderSpec::new(
            -180.0..=180.0,
            -MAX_ROTATION_DEG..=MAX_ROTATION_DEG,
            0.25,
            2.0,
            110.0,
        ),
    );
    ui.label("Velikost záběru – svislý zorný úhel [°]");
    ui.weak("Menší úhel = přiblížení, větší = širší záběr.");
    slider_row(
        ui,
        "",
        &mut projector.fov_y_deg,
        &SliderSpec::new(
            MIN_FOV_DEG..=MAX_FOV_DEG,
            MIN_FOV_DEG..=MAX_FOV_DEG,
            0.2,
            1.0,
            110.0,
        ),
    );
    ui.label("Posun objektivu (X doprava, Y nahoru)");
    ui.weak("Projektor na stole svítí nahoru: Y bývá kolem 1. Srovnání podle rohů Y najde samo.");
    let shift = SliderSpec::new(
        -1.5..=1.5,
        -MAX_LENS_SHIFT..=MAX_LENS_SHIFT,
        0.01,
        0.05,
        110.0,
    );
    for (value, axis) in projector.lens_shift.iter_mut().zip(["X", "Y"]) {
        slider_row(ui, axis, value, &shift);
    }
    let [w, h] = projector.resolution;
    ui.weak(format!("Rozlišení výstupu {w}×{h}"));
    if ui.button("Výchozí poloha projektoru").clicked() {
        editor.queue.push(Action::ResetProjector);
    }
}

fn number<'a>(
    value: &'a mut f32,
    speed: f64,
    range: std::ops::RangeInclusive<f32>,
) -> DragValue<'a> {
    DragValue::new(value)
        .speed(speed)
        .range(range)
        .clamp_existing_to_range(false)
        .update_while_editing(false)
        .custom_parser(parse_number)
}

/// Přijímá desetinnou tečku i čárku a typografické minus.
fn parse_number(text: &str) -> Option<f64> {
    let cleaned: String = text
        .chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| match c {
            ',' => '.',
            '−' => '-',
            other => other,
        })
        .collect();
    cleaned.parse().ok()
}

/// Nastavení řádku s posuvníkem.
#[derive(Clone)]
pub(crate) struct SliderSpec {
    /// Rozsah samotného posuvníku.
    slider: std::ops::RangeInclusive<f32>,
    /// Meze hodnoty (pole a šipky).
    limits: std::ops::RangeInclusive<f32>,
    /// Citlivost tažení číselného pole.
    speed: f64,
    /// O kolik posune jedno kliknutí na šipku.
    step: f32,
    width: f32,
}

impl SliderSpec {
    pub(crate) fn new(
        slider: std::ops::RangeInclusive<f32>,
        limits: std::ops::RangeInclusive<f32>,
        speed: f64,
        step: f32,
        width: f32,
    ) -> Self {
        Self {
            slider,
            limits,
            speed,
            step,
            width,
        }
    }
}

/// Hodnota po kliknutí na šipku, zaokrouhlená na tisíciny a v mezích.
pub(crate) fn stepped(value: f32, step: f32, limits: &std::ops::RangeInclusive<f32>) -> f32 {
    (((value + step) * 1000.0).round() / 1000.0).clamp(*limits.start(), *limits.end())
}

/// Výška řádku s tlačítky podle stylu.
fn button_row(ui: &Ui) -> f32 {
    let text = ui.text_style_height(&egui::TextStyle::Button);
    (text + 2.0 * ui.spacing().button_padding.y).max(ui.spacing().interact_size.y)
}

/// Bodů na jeden zub kolečka myši; stejná míra jako u přiblížení scény.
const WHEEL_NOTCH: f32 = 50.0;

/// Zuby kolečka otočené nad prvkem. Zbytek menší než celý zub (plynulé
/// kolečko, touchpad) počká na příště, aby hodnoty zůstaly kulaté. Pohyb se
/// spotřebuje, takže se pod kurzorem zároveň neposouvá panel.
pub(crate) fn wheel_notches(ui: &Ui, response: &egui::Response) -> f32 {
    if !response.hovered() {
        return 0.0;
    }
    let scroll = ui.input_mut(|i| std::mem::replace(&mut i.smooth_scroll_delta.y, 0.0));
    let id = response.id.with("wheel");
    let carried = ui.data(|d| d.get_temp::<f32>(id).unwrap_or_default());
    let total = carried + scroll / WHEEL_NOTCH;
    // Tolerance: vyhlazený pohyb se sečte na zub až na zaokrouhlení.
    let notches = (total.abs() + 1e-3).floor() * total.signum();
    ui.data_mut(|d| d.insert_temp(id, total - notches));
    notches
}

/// Posune hodnotu posuvníku podle kolečka myši; jeden zub = jeden krok.
/// Odpověď se označí za změněnou, ať se změna nikde neztratí.
pub(crate) fn wheel_value<N: egui::emath::Numeric>(
    ui: &Ui,
    response: &mut egui::Response,
    value: &mut N,
    limits: &std::ops::RangeInclusive<N>,
    step: f32,
) {
    let notches = wheel_notches(ui, response);
    if notches == 0.0 {
        return;
    }
    let moved = value.to_f64() + f64::from(notches * step);
    let clean = if N::INTEGRAL {
        moved.round()
    } else {
        (moved * 1000.0).round() / 1000.0
    };
    *value = N::from_f64(clean.clamp(limits.start().to_f64(), limits.end().to_f64()));
    response.mark_changed();
}

/// Posuvník s popiskem, který poslechne i kolečko myši.
pub(crate) fn wheel_slider<N: egui::emath::Numeric>(
    ui: &mut Ui,
    value: &mut N,
    limits: std::ops::RangeInclusive<N>,
    step: f32,
    text: &str,
) -> egui::Response {
    let mut response = ui.add(Slider::new(value, limits.clone()).text(text));
    wheel_value(ui, &mut response, value, &limits, step);
    response
}

/// Řádek: šipka, posuvník, šipka a přesné číslo. Posuvník má užší rozsah než
/// pole; hodnotu mimo svůj rozsah nemění, dokud ho uživatel nepohne.
pub(crate) fn slider_row(ui: &mut Ui, label: &str, value: &mut f32, spec: &SliderSpec) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        ui.add_sized(vec2(26.0, 18.0), egui::Label::new(label));
        if ui.small_button("◀").clicked() {
            *value = stepped(*value, -spec.step, &spec.limits);
        }
        ui.spacing_mut().slider_width = spec.width;
        let mut slider = ui.add(
            Slider::new(value, spec.slider.clone())
                .clamping(SliderClamping::Never)
                .show_value(false),
        );
        // Kolečko myši šlape po stejných krocích jako šipky vedle.
        wheel_value(ui, &mut slider, value, &spec.limits, spec.step);
        if ui.small_button("▶").clicked() {
            *value = stepped(*value, spec.step, &spec.limits);
        }
        ui.add_sized(
            vec2(58.0, 18.0),
            number(value, spec.speed, spec.limits.clone()).max_decimals(3),
        );
    });
}

fn axis_sliders(ui: &mut Ui, values: &mut [f32; 3], spec: SliderSpec) {
    for (value, axis) in values.iter_mut().zip(["X", "Y", "Z"]) {
        slider_row(ui, axis, value, &spec);
    }
}

fn position_spec() -> SliderSpec {
    SliderSpec::new(-5.0..=5.0, -MAX_POSITION..=MAX_POSITION, 0.01, 0.05, 140.0)
}

fn rotation_spec() -> SliderSpec {
    turn_spec(-180.0..=180.0)
}

fn turn_spec(slider: std::ops::RangeInclusive<f32>) -> SliderSpec {
    SliderSpec::new(
        slider,
        -MAX_ROTATION_DEG..=MAX_ROTATION_DEG,
        0.5,
        5.0,
        140.0,
    )
}

fn scale_spec() -> SliderSpec {
    SliderSpec::new(0.1..=4.0, MIN_SCALE..=MAX_SCALE, 0.01, 0.05, 140.0)
}

/// Název a zrušení skupiny, pokud výběr odpovídá skupině.
fn group_header(ui: &mut Ui, session: &mut Session) {
    let Some(group) = session.selected_group() else {
        return;
    };
    let (id, mut name) = (group.id.clone(), group.name.clone());
    ui.horizontal(|ui| {
        ui.label("Skupina");
        let response = ui.add(egui::TextEdit::singleline(&mut name).desired_width(150.0));
        if response.changed() {
            session.rename_group(&id, name.clone());
        }
        // Prázdný název by nešel uložit.
        if response.lost_focus() && name.trim().is_empty() {
            session.rename_group(&id, "Bez názvu".into());
        }
        if ui
            .button("Rozdělit")
            .on_hover_text("Zruší skupinu, objekty zůstanou")
            .clicked()
        {
            session.remove_group(&id);
        }
    });
}

fn mode_note(ui: &mut Ui, session: &Session) {
    match session.mode() {
        Mode::Layout => {
            ui.strong("ROZMÍSTĚNÍ – základní poloha");
            ui.weak("Kde stojí skutečný předmět. Animace se zde nezobrazuje.");
        }
        Mode::Animation => {
            ui.strong("ANIMACE – póza vůči základu");
            ui.colored_label(
                KEY_COLOR,
                "Klíč vzniká jen tlačítkem + Vložit klíč (K) v aktuálním čase.",
            );
            if !session.preview() {
                ui.colored_label(ACCENT, "Náhled animace je vypnutý – pózu nelze upravit.");
            } else if session.is_playing() {
                ui.weak("Během přehrávání pózu nelze upravit.");
            }
        }
    }
}

/// Společná úprava více označených objektů.
fn multi_inspector(ui: &mut Ui, session: &mut Session) {
    let title = format!("Označeno objektů: {}", session.selection().len());
    ui.label(RichText::new(title).size(16.0).color(ACCENT));
    group_header(ui, session);
    mode_note(ui, session);
    ui.weak("Hodnoty jsou změna oproti stavu při označení; 0 = beze změny.");
    ui.add_space(4.0);

    let mut delta = session.group_delta();
    let before = delta;
    ui.add_enabled_ui(session.can_edit(), |ui| {
        ui.push_id(("group", session.selection().join("|")), |ui| {
            ui.label("Velikost – změna [%]");
            slider_row(
                ui,
                "%",
                &mut delta.size_percent,
                &SliderSpec::new(-90.0..=300.0, -99.0..=9900.0, 1.0, 5.0, 140.0),
            );
            ui.weak("+100 % = každý objekt dvakrát větší než byl, −50 % = poloviční.");
            ui.label("Posunout všechny o [m]");
            axis_sliders(ui, &mut delta.position, position_spec());
            ui.label("Otočit každý o [°]");
            axis_sliders(ui, &mut delta.rotation_deg, rotation_spec());
        });
    });
    if delta != before {
        session.set_group_delta(delta);
    }

    ui.add_space(4.0);
    ui.weak(match session.mode() {
        Mode::Layout => "Aktuální měřítko:",
        Mode::Animation => "Aktuální měřítko vůči základu:",
    });
    for id in session.selection() {
        if let (Some(object), Some(values)) =
            (session.project.object(id), session.editable_values(id))
        {
            let [x, y, z] = values.scale;
            ui.weak(format!("{}: {x:.2} × {y:.2} × {z:.2}", object.name));
        }
    }
    if session.mode() == Mode::Animation && session.selection_has_key_here() {
        ui.colored_label(KEY_COLOR, "V tomto čase je klíč.");
    }
}

/// Upozornění na pózu, která ještě není v klíči, a na osamocený klíč.
fn key_notice(ui: &mut Ui, editor: &mut Editor) {
    let session = &mut editor.session;
    if session.mode() != Mode::Animation || session.selection().is_empty() {
        return;
    }
    if session.selection_has_draft() {
        ui.add_space(4.0);
        ui.colored_label(
            ACCENT,
            "Upravená póza ještě není v klíči. Zvol čas a vlož klíč; do té doby se \
             ukazuje místo animace a neuloží se.",
        );
        ui.horizontal(|ui| {
            if ui.button("+ Vložit klíč").on_hover_text("K").clicked() {
                editor.queue.push(Action::InsertKey);
            }
            if ui.button("Zahodit úpravu").clicked() {
                session.discard_selection_drafts();
            }
        });
    } else if session.selected_objects().any(|o| o.keys.len() == 1) {
        ui.add_space(4.0);
        ui.weak("Jen jeden klíč = objekt se nehýbe. Pro pohyb vlož druhý v jiném čase.");
    }
}

fn inspector(ui: &mut Ui, editor: &mut Editor) {
    inspector_fields(ui, editor);
    key_notice(ui, editor);
}

fn inspector_fields(ui: &mut Ui, editor: &mut Editor) {
    ui.heading("Vlastnosti");
    let session = &mut editor.session;
    let id = match session.selection() {
        [] => {
            ui.label("Vyber objekt v seznamu nebo kliknutím v pracovním pohledu.");
            return;
        }
        [id] => id.clone(),
        _ => {
            multi_inspector(ui, session);
            return;
        }
    };
    let Some(mut values) = session.editable_values(&id) else {
        return;
    };
    if let Some(object) = session.project.object(&id) {
        ui.label(RichText::new(&object.name).size(16.0).color(ACCENT));
    }
    group_header(ui, session);
    mode_note(ui, session);
    if session.mode() == Mode::Animation {
        ui.weak(
            "0 / 0 / měřítko 1 = základní poloha. Posun je v osách scény, rotace v osách kostky.",
        );
    }
    ui.add_space(4.0);

    let anchor = session.rotation_anchor(&id);
    let animating = session.mode() == Mode::Animation;
    let metres = !animating
        && session
            .project
            .object(&id)
            .is_some_and(|o| o.shape != Shape::Mesh);
    let before = values;
    ui.add_enabled_ui(session.can_edit(), |ui| {
        // Samostatné ID pro každý objekt a režim, aby se nepřenášel rozepsaný text.
        ui.push_id((&id, session.mode() == Mode::Layout), |ui| {
            let relative = session.mode() == Mode::Animation;
            ui.label(if relative { "Posun [m]" } else { "Pozice [m]" });
            axis_sliders(ui, &mut values.position, position_spec());
            ui.label("Rotace [°]");
            if animating {
                ui.weak("Točí se přesně podle čísel: dál pokračuj 270, 360, 450…");
                // Posuvník sahá celou otáčku na obě strany od minulého klíče.
                for (i, axis) in ["X", "Y", "Z"].into_iter().enumerate() {
                    let range = anchor[i] - 360.0..=anchor[i] + 360.0;
                    slider_row(ui, axis, &mut values.rotation_deg[i], &turn_spec(range));
                }
            } else {
                axis_sliders(ui, &mut values.rotation_deg, rotation_spec());
            }
            // Tvary mají v měřítku 1 hranu 1 m, takže čísla jsou metry.
            ui.label(if metres {
                "Rozměry [m] – šířka, výška, hloubka"
            } else {
                "Měřítko [×]"
            });
            let mut all = values.scale[0];
            slider_row(ui, "Vše", &mut all, &scale_spec());
            // Práh brání tomu, aby pouhé zaokrouhlení pole sjednotilo osy.
            if (all - values.scale[0]).abs() > 6e-4 {
                values.scale = [all; 3];
            }
            axis_sliders(ui, &mut values.scale, scale_spec());
        });
    });
    if values != before {
        session.set_values(&id, values);
    }

    if session.mode() == Mode::Animation && session.has_key_here(&id) {
        ui.add_space(4.0);
        ui.colored_label(KEY_COLOR, "V tomto čase je klíč.");
    }
}

fn timeline(ui: &mut Ui, editor: &mut Editor) {
    ui.add_space(4.0);
    if editor.session.mode() != Mode::Animation {
        ui.heading("Časová osa");
        ui.label("Pro práci s klíči a přehrávání přepni nahoře na režim „Animace“.");
        return;
    }

    ui.horizontal(|ui| {
        if ui.button("⏮ Na začátek").on_hover_text("Home").clicked() {
            editor.queue.push(Action::Rewind);
        }
        let play = if editor.session.is_playing() {
            "⏸ Pauza"
        } else {
            "▶ Přehrát"
        };
        if ui.button(play).on_hover_text("Mezerník").clicked() {
            editor.queue.push(Action::TogglePlay);
        }
        ui.checkbox(&mut editor.session.project.clip.looping, "Smyčka");
        let mut preview = editor.session.preview();
        if ui.checkbox(&mut preview, "Náhled animace").changed() {
            editor.session.set_preview(preview);
        }
        ui.separator();

        ui.label("Čas");
        let mut time = editor.session.time();
        let duration = editor.session.project.clip.duration_s;
        let response = ui.add(
            DragValue::new(&mut time)
                .speed(0.01)
                .range(0.0..=duration)
                .fixed_decimals(3)
                .update_while_editing(false)
                .custom_parser(parse_number)
                .suffix(" s"),
        );
        if response.changed() {
            editor.session.pause();
            editor.session.seek(time);
        }

        ui.label("Délka klipu");
        let mut new_duration = duration;
        if ui.button("◀").on_hover_text("Zkrátit o 1 s").clicked() {
            new_duration = (duration - 1.0).max(MIN_DURATION_S);
        }
        let response = ui.add(
            DragValue::new(&mut new_duration)
                .speed(0.05)
                .range(MIN_DURATION_S..=MAX_DURATION_S)
                .clamp_existing_to_range(false)
                .max_decimals(3)
                .update_while_editing(false)
                .custom_parser(parse_number)
                .suffix(" s"),
        );
        let typed = response.changed();
        if ui.button("▶").on_hover_text("Prodloužit o 1 s").clicked() {
            new_duration = (duration + 1.0).min(MAX_DURATION_S);
        }
        if ui
            .button("+5 s")
            .on_hover_text("Prodloužit o 5 s")
            .clicked()
        {
            new_duration = (duration + 5.0).min(MAX_DURATION_S);
        }
        // Zaokrouhlení pole po opuštění není změna délky.
        if (typed || new_duration != duration)
            && (new_duration - duration).abs() > 6e-4
            && let Err(message) = editor.session.set_duration(new_duration)
        {
            editor.error(message);
        }
    });

    ruler(ui, editor);

    let session = &mut editor.session;
    ui.horizontal(|ui| {
        if session.selection().is_empty() {
            ui.weak("Pro vkládání klíčů vyber objekt.");
            return;
        }
        let here = session.selection_has_key_here();
        let label = if here {
            "Nahradit klíč"
        } else {
            "+ Vložit klíč"
        };
        if ui
            .add_enabled(session.preview(), egui::Button::new(label))
            .on_hover_text("K")
            .clicked()
        {
            editor.queue.push(Action::InsertKey);
        }
        if ui
            .add_enabled(here, egui::Button::new("Smazat klíč"))
            .clicked()
        {
            editor.queue.push(Action::DeleteKey);
        }
        if ui.button("◀ Předchozí").clicked() {
            editor.queue.push(Action::PreviousKey);
        }
        if ui.button("Další ▶").clicked() {
            editor.queue.push(Action::NextKey);
        }
        ui.separator();
        let times = session.selection_key_times();
        if times.is_empty() {
            ui.weak("Označené objekty zatím nemají klíče.");
            return;
        }
        ui.label("Klíče:");
        egui::ScrollArea::horizontal().show(ui, |ui| {
            ui.horizontal(|ui| {
                for time in times {
                    let current = tms_core::timeline::same_time(time, session.time());
                    if ui
                        .selectable_label(current, format!("{time:.3} s"))
                        .clicked()
                    {
                        session.pause();
                        session.seek(time);
                    }
                }
            });
        });
    });
}

/// Grafická časová osa: klik/tažení nastaví čas, kosočtverce jsou klíče
/// označených objektů. Tažením kosočtverce se klíč přesune na jiný čas.
fn ruler(ui: &mut Ui, editor: &mut Editor) {
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), 48.0), Sense::click_and_drag());
    let inner = rect.shrink2(vec2(10.0, 0.0));
    let duration = editor.session.project.clip.duration_s;
    let x_of = |t: f64| inner.left() + (t / duration) as f32 * inner.width();
    let key_times = editor.session.selection_key_times();
    // Kosočtverce leží ve spodní části osy.
    let diamond_at = |pos: Pos2| {
        key_times
            .iter()
            .copied()
            .filter(|t| pos.y >= rect.bottom() - 22.0 && (x_of(*t) - pos.x).abs() <= 9.0)
            .min_by(|a, b| {
                (x_of(*a) - pos.x)
                    .abs()
                    .total_cmp(&(x_of(*b) - pos.x).abs())
            })
    };

    if response.drag_started()
        && let Some(origin) = ui.input(|i| i.pointer.press_origin())
    {
        editor.key_drag = diamond_at(origin);
    }
    if response
        .hover_pos()
        .is_some_and(|pos| diamond_at(pos).is_some())
        || editor.key_drag.is_some()
    {
        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
    }

    if (response.dragged() || response.clicked())
        && let Some(pointer) = response.interact_pointer_pos()
    {
        let raw = f64::from((pointer.x - inner.left()) / inner.width()) * duration;
        let hundredths = (raw * 100.0).round() / 100.0;
        // Při posouvání času se přichytí na klíč do 6 bodů; tažený klíč ne.
        let snapped = match editor.key_drag {
            Some(_) => hundredths,
            None => key_times
                .iter()
                .copied()
                .find(|t| (x_of(*t) - pointer.x).abs() <= 6.0)
                .unwrap_or(hundredths),
        };
        editor.session.pause();
        editor.session.seek(snapped);
    }

    // Klíč se přesune až po puštění, takže cestou nepřejede jiné klíče.
    if response.drag_stopped()
        && let Some(from) = editor.key_drag.take()
    {
        let to = editor.session.time();
        match editor.session.move_selection_keys(from, to) {
            Ok(0) => {}
            Ok(_) => editor.info(format!("Klíč přesunut z {from:.3} s na {to:.3} s.")),
            Err(message) => {
                editor.session.seek(from);
                editor.error(message);
            }
        }
    }

    let session = &editor.session;
    let painter = ui.painter_at(rect);
    let visuals = ui.visuals();
    painter.rect_filled(rect, 4.0, visuals.extreme_bg_color);
    let line_color = visuals.weak_text_color();

    // „Hezký“ krok popisků tak, aby mezi nimi bylo aspoň 60 bodů.
    let min_step = duration * 60.0 / f64::from(inner.width().max(60.0));
    let step = [
        0.1, 0.2, 0.5, 1.0, 2.0, 5.0, 10.0, 15.0, 30.0, 60.0, 300.0, 600.0,
    ]
    .into_iter()
    .find(|s| *s >= min_step)
    .unwrap_or(900.0);
    for i in 0..=(duration / step).floor() as u32 {
        let t = f64::from(i) * step;
        let x = x_of(t);
        painter.line_segment(
            [Pos2::new(x, rect.top()), Pos2::new(x, rect.top() + 10.0)],
            Stroke::new(1.0, line_color),
        );
        painter.text(
            Pos2::new(x + 2.0, rect.top() + 10.0),
            Align2::LEFT_TOP,
            format!("{}", (t * 10.0).round() / 10.0),
            FontId::proportional(11.0),
            line_color,
        );
    }

    let diamond = |time: f64, color: Color32| {
        let center = Pos2::new(x_of(time), rect.bottom() - 11.0);
        let r = 7.0;
        painter.add(egui::Shape::convex_polygon(
            vec![
                center + vec2(0.0, -r),
                center + vec2(r, 0.0),
                center + vec2(0.0, r),
                center + vec2(-r, 0.0),
            ],
            color,
            Stroke::new(1.0, Color32::BLACK),
        ));
    };
    for time in session.selection_key_times() {
        let dragged = editor
            .key_drag
            .is_some_and(|from| tms_core::timeline::same_time(from, time));
        let color = if dragged {
            KEY_COLOR.gamma_multiply(0.35)
        } else {
            KEY_COLOR
        };
        diamond(time, color);
    }
    if editor.key_drag.is_some() {
        diamond(session.time(), ACCENT);
    }

    let x = x_of(session.time());
    painter.line_segment(
        [Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom())],
        Stroke::new(2.0, ACCENT),
    );
}

fn work_view(ui: &mut Ui, editor: &mut Editor, views: &mut Views, texture: TextureId) {
    ui.horizontal(|ui| {
        let mut edges = !editor.hide_edges;
        if ui
            .checkbox(&mut edges, "Hrany")
            .on_hover_text("Obrysy kostek s efektem; do projekce se nekreslí")
            .changed()
        {
            editor.hide_edges = !edges;
        }
        if ui
            .button("Výchozí pracovní pohled (F)")
            .on_hover_text("Nemění projektor")
            .clicked()
        {
            editor.queue.push(Action::ResetWorkView);
        }
    });
    ui.weak("Klik: výběr (Ctrl přidá) · tažení levým: oblet · pravým/středním: posun · kolečko: přiblížení");
    let size = ui.available_size().max(vec2(32.0, 32.0));
    let (rect, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
    let pixels = size * ui.ctx().pixels_per_point();
    views.work_size = UVec2::new(
        (pixels.x.round() as u32).clamp(16, 4096),
        (pixels.y.round() as u32).clamp(16, 4096),
    );
    ui.painter().image(
        texture,
        rect,
        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
        Color32::WHITE,
    );
    // Tlačítko leží v rohu obrazu, u pohledu, kterého se týká.
    let corner = Rect::from_min_size(rect.right_top() + vec2(-168.0, 8.0), vec2(160.0, 24.0));
    if ui
        .put(corner, egui::Button::new("Pohled projektoru"))
        .on_hover_text(
            "Pracovní kamera se postaví na místo projektoru a dívá se stejným směrem. \
             Projektorem to nehýbe a záběr má kamera vlastní – přesný obraz ukazuje fáze 2.",
        )
        .clicked()
    {
        editor.queue.push(Action::ViewFromProjector);
    }

    let delta = bevy::math::Vec2::new(response.drag_delta().x, response.drag_delta().y);
    if response.dragged_by(egui::PointerButton::Primary) {
        editor.orbit.orbit(delta);
    } else if response.dragged_by(egui::PointerButton::Secondary)
        || response.dragged_by(egui::PointerButton::Middle)
    {
        editor.orbit.pan(delta, rect.height());
    }
    if response.hovered() {
        let scroll = ui.input(|i| i.smooth_scroll_delta().y);
        if scroll != 0.0 {
            editor.orbit.zoom(scroll / 50.0);
        }
    }

    if response.clicked()
        && let Some(pointer) = response.interact_pointer_pos()
    {
        let ndc = bevy::math::Vec2::new(
            (pointer.x - rect.left()) / rect.width() * 2.0 - 1.0,
            1.0 - (pointer.y - rect.top()) / rect.height() * 2.0,
        );
        let ray = view_ray(
            editor.orbit.position(),
            editor.orbit.rotation(),
            WORK_FOV_Y_DEG,
            rect.width() / rect.height(),
            ndc,
        );
        let session = &mut editor.session;
        let hit = hit_object(session, ray).map(|(_, id)| id);
        let add = ui.input(|i| i.modifiers.command || i.modifiers.shift);
        match hit {
            Some(id) if add => session.toggle_selected(&id),
            Some(id) => session.select_only(&id),
            None if !add => session.clear_selection(),
            None => {}
        }
    }
}

/// Nejbližší objekt zasažený paprskem a vzdálenost k němu.
pub(crate) fn hit_object(session: &Session, ray: Ray) -> Option<(f32, String)> {
    session
        .project
        .objects
        .iter()
        .filter_map(|o| {
            let pose = session.displayed_pose(o);
            let hit = match o.mesh.as_deref().and_then(|id| session.mesh_data(id)) {
                Some(mesh) => ray_mesh(ray, mesh, &pose),
                None => ray_object(ray, o.shape, &pose),
            };
            hit.map(|t| (t, &o.id))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(t, id)| (t, id.clone()))
}

/// Čistý obraz projektoru se zachovaným poměrem stran.
///
/// Obraz dostane stejné místo ve fázi Projektor, v kameře projektoru i
/// v Monster módu: rezervují se nejširší boční panely všech tří, pruh na
/// nadpis nad obrazem a pruh na lištu přehrávání pod ním. Jinak by obraz
/// při přepnutí fáze poskočil, přestože ukazuje přesně totéž.
fn projector_image(
    ui: &mut Ui,
    texture: TextureId,
    resolution: UVec2,
    sense: Sense,
) -> egui::Response {
    let available = ui.available_size().max(vec2(32.0, 32.0));
    ui.allocate_exact_size(available, Sense::hover());
    // Do okraje rámečku se kreslit smí, za ořez panelu ne.
    let clip = ui.clip_rect();
    let viewport = ui.ctx().viewport_rect();
    // Lišta fází je všude stejně vysoká, takže `clip.top()` sedí v obou
    // fázích; pruh nad obrazem drží místo nadpisu a nápovědě a pruh dole
    // liště přehrávání, kterou má jen fáze Projektor.
    let row = button_row(ui);
    let left = (viewport.left() + STAGE_LEFT).max(clip.left());
    let right = (viewport.right() - STAGE_RIGHT).min(clip.right());
    let top = clip.top() + 2.0 * row + 20.0;
    let bottom = (viewport.bottom() - row - 12.0).min(clip.bottom());
    let stage = Rect::from_x_y_ranges(left..=right.max(left + 32.0), top..=bottom.max(top + 32.0));
    // Zbytek plochy jsou okraje mimo výstup.
    let aspect = resolution.x as f32 / resolution.y.max(1) as f32;
    let width = stage.width().min(stage.height() * aspect);
    let image = Rect::from_center_size(stage.center(), vec2(width, width / aspect));
    let response = ui.interact(image, ui.id().with("projector_image"), sense);
    let painter = ui.painter();
    painter.image(
        texture,
        image,
        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
        Color32::WHITE,
    );
    painter.rect_stroke(
        image,
        0.0,
        Stroke::new(1.0, Color32::from_gray(90)),
        // Obraz smí sahat až k okraji panelu; rámeček uvnitř zůstane vidět.
        egui::StrokeKind::Inside,
    );
    response
}

/// „Vstup do kamery“: projektor se řídí klávesami a myší jako postava ve hře.
fn fly_view(ui: &mut Ui, editor: &mut Editor, texture: TextureId, resolution: UVec2) {
    ui.colored_label(ACCENT, "JSI V KAMEŘE PROJEKTORU – Esc pro návrat");
    ui.weak(
        "Létáš, kam se díváš: zamiř myší a drž obě tlačítka nebo W. \
         S vzad · A, D otáčení · Q, E úkrok · kolečko a PageUp, PageDown výška · Shift rychleji",
    );
    let response = projector_image(ui, texture, resolution, Sense::click_and_drag());
    let ctx = ui.ctx().clone();
    if editor.confirm.is_some() || ctx.text_edit_focused() {
        return;
    }
    // Šipky nesmí zároveň přepínat nebo měnit prvky rozhraní.
    if let Some(id) = ctx.memory(|m| m.focused()) {
        ctx.memory_mut(|m| m.surrender_focus(id));
    }

    let (mut input, dt, boost) = ui.input(|i| {
        let axis = |positive: &[Key], negative: &[Key]| {
            let down = |keys: &[Key]| f32::from(u8::from(keys.iter().any(|k| i.key_down(*k))));
            down(positive) - down(negative)
        };
        let input = if i.modifiers.command {
            // Ctrl+S apod. nesmí hýbat kamerou.
            Fly::default()
        } else {
            Fly {
                forward: axis(&[Key::ArrowUp, Key::W], &[Key::ArrowDown, Key::S]),
                strafe: axis(&[Key::E], &[Key::Q]),
                lift: axis(&[Key::PageUp], &[Key::PageDown]),
                turn: axis(&[Key::ArrowLeft, Key::A], &[Key::ArrowRight, Key::D]),
            }
        };
        let boost = if i.modifiers.shift { 3.0 } else { 1.0 };
        (input, i.stable_dt.min(0.1), boost)
    });
    let both_buttons = response.is_pointer_button_down_on()
        && ui.input(|i| i.pointer.primary_down() && i.pointer.secondary_down());
    if both_buttons {
        input.forward = 1.0;
    }

    // Kolečko nad obrazem: jeden zub je asi 0,2 m výšky.
    let scroll = if response.hovered() || response.is_pointer_button_down_on() {
        ui.input(|i| i.smooth_scroll_delta().y)
    } else {
        0.0
    };

    let projector = &mut editor.session.project.projector;
    fly(projector, input, dt * boost);
    lift(projector, scroll / 50.0 * 0.25 * boost);
    if response.dragged() {
        let delta = response.drag_delta();
        look(projector, bevy::math::Vec2::new(delta.x, delta.y));
    }
}

/// Dotaz na neuložené změny.
fn confirm_dialog(ctx: &egui::Context, editor: &mut Editor) {
    let Some(action) = editor.confirm else {
        return;
    };
    egui::Modal::new("unsaved".into()).show(ctx, |ui| {
        ui.heading("Neuložené změny");
        ui.label("Aktuální projekt má změny, které nejsou uložené.");
        if editor.session.has_drafts() {
            ui.colored_label(ACCENT, "Póza bez klíče se neuloží ani volbou Uložit.");
        }
        if editor
            .workshop
            .as_ref()
            .is_some_and(|w| w.draft.is_changed())
        {
            ui.colored_label(
                ACCENT,
                "Návrh shaderu v dílně není použitý na materiál a ztratí se.",
            );
        }
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if ui.button("Uložit a pokračovat").clicked() {
                editor.confirm = None;
                editor.confirmed = Some((action, true));
            }
            if ui.button("Zahodit změny").clicked() {
                editor.confirm = None;
                editor.confirmed = Some((action, false));
            }
            if ui.button("Zrušit").clicked() {
                editor.confirm = None;
            }
        });
    });
}

#[cfg(test)]
mod tests {
    use super::{parse_number, stepped};

    #[test]
    fn accepts_decimal_comma_and_rejects_garbage() {
        assert_eq!(parse_number("-0,4"), Some(-0.4));
        assert_eq!(parse_number(" 1.5 "), Some(1.5));
        assert_eq!(parse_number("−2"), Some(-2.0));
        assert_eq!(parse_number("abc"), None);
        assert_eq!(parse_number("1,2,3"), None);
    }

    #[test]
    fn arrow_steps_stay_clean_and_within_limits() {
        let limits = -1.0..=1.0;
        assert_eq!(stepped(0.1, 0.05, &limits), 0.15);
        assert_eq!(stepped(0.98, 0.05, &limits), 1.0);
        assert_eq!(stepped(-0.99, -0.05, &limits), -1.0);
    }
}
