//! Obrazovka Scan dílny: fotky vlevo, náhled uprostřed, nastavení vpravo.
//! Scénu mění jen „Použít jako objekt“.

use bevy::prelude::Local;
use bevy_egui::egui::{
    self, Color32, DragValue, Key, Modifiers, Panel, RichText, Sense, TextureId, Ui, vec2,
};
use tms_core::scan::{
    Anchor, ColorMode, MAX_SMOOTHING, MinAgree, Quality, RESOLUTIONS, ScanPreset,
};

use crate::actions::{Action, Editor, View};
use crate::scan::{ExportKind, ScanShop, Surface, Tab};
use crate::scan_mask_editor::{self, Textures};
use crate::ui::wheel_slider;

const ACCENT: Color32 = Color32::from_rgb(255, 150, 30);
const ERROR: Color32 = Color32::from_rgb(255, 110, 100);
const OK: Color32 = Color32::from_rgb(90, 210, 130);

pub fn draw(
    ctx: &egui::Context,
    root: &mut Ui,
    editor: &mut Editor,
    textures: &mut Local<Textures>,
    preview: TextureId,
) {
    shortcuts(ctx, editor);
    let Some(scan) = editor.scan.as_mut() else {
        editor.view = View::Work;
        return;
    };
    textures.retain(&scan.draft.photos);
    scan.selected = scan.selected.min(scan.draft.photos.len().saturating_sub(1));
    let mut actions = Vec::new();

    Panel::top("scan-bar").show(root, |ui| header(ui, scan, &mut actions));
    Panel::bottom("scan-messages")
        .exact_size(84.0)
        .show(root, |ui| messages(ui, scan));
    Panel::left("scan-photos")
        .exact_size(300.0)
        .show(root, |ui| {
            egui::ScrollArea::vertical()
                .show(ui, |ui| photo_list(ui, scan, textures, &mut actions));
        });
    Panel::right("scan-settings")
        .exact_size(330.0)
        .show(root, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                photo_settings(ui, scan);
                ui.separator();
                global_settings(ui, scan);
            });
        });
    egui::CentralPanel::default().show(root, |ui| center(ui, scan, textures, preview));

    // Výpočet hlásí průběh z jiného vlákna.
    if scan.stage().is_some() || scan.is_loading() {
        ctx.request_repaint();
    }
    dialogs(ctx, editor);
    editor.queue.extend(actions);
}

fn shortcuts(ctx: &egui::Context, editor: &mut Editor) {
    let Some(scan) = editor.scan.as_ref() else {
        return;
    };
    if editor.confirm.is_some() || scan.confirm_leave || scan.choose_replace {
        return;
    }
    if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Enter)) {
        editor.queue.push(Action::ScanBuild);
    }
    if !ctx.text_edit_focused() && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
        editor.queue.push(Action::CloseScan);
    }
}

fn header(ui: &mut Ui, scan: &mut ScanShop, actions: &mut Vec<Action>) {
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.heading("Scan dílna");
        ui.separator();
        ui.label("Název");
        ui.add(egui::TextEdit::singleline(&mut scan.draft.name).desired_width(200.0));
        if scan.draft.is_unsaved() {
            ui.colored_label(ACCENT, "• nepoužitý návrh");
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button("Zpět do editoru").clicked() {
                actions.push(Action::CloseScan);
            }
        });
    });
    ui.horizontal(|ui| {
        if let Some(stage) = scan.stage() {
            ui.add(
                egui::ProgressBar::new(stage.start())
                    .desired_width(320.0)
                    .text(stage.label()),
            );
            if ui.button("Zrušit výpočet").clicked() {
                scan.cancel();
            }
            return;
        }
        let strong = |text: &str| egui::Button::new(RichText::new(text).size(16.0).strong());
        let ready = !scan.is_loading() && scan.draft.used_photos().next().is_some();
        if ui
            .add_enabled(ready, strong("▶ Sestavit"))
            .on_hover_text("Ctrl+Enter – postaví model jen pro náhled")
            .clicked()
        {
            actions.push(Action::ScanBuild);
        }
        let current = scan.draft.preview_is_current();
        let why = "Nejdřív dej Sestavit, ať náhled odpovídá fotkám a nastavení.";
        for (label, action) in [
            ("✔ Použít jako objekt", Action::ScanApply),
            ("Uložit jako model", Action::ScanSaveModel),
        ] {
            if ui
                .add_enabled(current, strong(label))
                .on_disabled_hover_text(why)
                .clicked()
            {
                actions.push(action);
            }
        }
        ui.separator();
        ui.label("Export");
        for (label, kind) in [
            ("GLB", ExportKind::Glb),
            ("OBJ", ExportKind::Obj),
            ("STL", ExportKind::Stl),
        ] {
            if ui
                .add_enabled(scan.draft.last_mesh.is_some(), egui::Button::new(label))
                .clicked()
            {
                actions.push(Action::ScanExport(kind));
            }
        }
        if scan.is_loading() {
            ui.spinner();
            ui.label("Načítám fotky…");
        }
    });
    ui.add_space(4.0);
}

fn messages(ui: &mut Ui, scan: &ScanShop) {
    egui::ScrollArea::vertical().show(ui, |ui| {
        if let Some(error) = &scan.draft.last_error {
            ui.label(
                RichText::new(format!("Chyba – {error}"))
                    .color(ERROR)
                    .monospace(),
            );
        }
        if !scan.note.is_empty() {
            ui.label(&scan.note);
        }
        ui.weak(
            "Foť proti jednobarevnému pozadí, ze stejné výšky a vzdálenosti. \
             Model vzniká z obrysů, takže prohlubně uvnitř obrysu nezachytí.",
        );
    });
}

fn photo_list(
    ui: &mut Ui,
    scan: &mut ScanShop,
    textures: &mut Textures,
    actions: &mut Vec<Action>,
) {
    ui.strong("Fotky");
    ui.horizontal_wrapped(|ui| {
        if ui.button("📂 Přidat fotky").clicked() {
            actions.push(Action::ScanAddPhotos);
        }
        let any = !scan.draft.photos.is_empty();
        if ui.add_enabled(any, egui::Button::new("Nahradit")).clicked() {
            actions.push(Action::ScanReplacePhoto);
        }
        if ui
            .add_enabled(any, egui::Button::new("Duplikovat"))
            .clicked()
        {
            match scan.draft.duplicate_photo(scan.selected) {
                Ok(index) => scan.selected = index,
                Err(message) => scan.note = message,
            }
        }
        if ui.add_enabled(any, egui::Button::new("Smazat")).clicked() {
            scan.draft.photos.remove(scan.selected);
            scan.selected = scan.selected.saturating_sub(1);
        }
    });
    ui.horizontal(|ui| {
        ui.label("Sada pozic");
        for count in [4, 5, 8, 12] {
            if ui
                .button(count.to_string())
                .on_hover_text("Založí pozice, do kterých pak přidáš fotky")
                .clicked()
            {
                for preset in ScanPreset::set(count) {
                    if scan.draft.photos.iter().all(|p| p.preset != preset)
                        && let Err(message) = scan.draft.add_photo(preset)
                    {
                        scan.note = message;
                    }
                }
            }
        }
    });
    ui.separator();
    let ctx = ui.ctx().clone();
    for (index, photo) in scan.draft.photos.iter_mut().enumerate() {
        let selected = index == scan.selected;
        ui.horizontal(|ui| {
            ui.checkbox(&mut photo.enabled, "");
            let size = vec2(56.0, 56.0);
            let clicked = match textures.photo(&ctx, photo) {
                Some((_, thumb)) => {
                    let fit = thumb.size_vec2() * (size.x / thumb.size_vec2().max_elem());
                    ui.add(egui::Image::new((thumb.id(), fit)).sense(Sense::click()))
                        .clicked()
                }
                None => ui.add_sized(size, egui::Button::new("＋")).clicked(),
            };
            ui.vertical(|ui| {
                let name = ui.selectable_label(selected, &photo.name);
                if clicked || name.clicked() {
                    scan.selected = index;
                }
                ui.weak(format!(
                    "{} · {:.0}° / {:.0}°",
                    photo.preset.label(),
                    photo.azimuth_deg,
                    photo.elevation_deg
                ));
                match (&photo.image, &photo.mask) {
                    (None, _) => ui.weak("bez fotky"),
                    (_, None) => ui.colored_label(ACCENT, "bez masky"),
                    (_, Some(mask)) if mask.is_empty() => ui.colored_label(ERROR, "maska prázdná"),
                    _ => ui.colored_label(OK, "maska OK"),
                };
            });
        });
    }
    if scan.draft.photos.is_empty() {
        ui.weak("Zatím žádné. Založ sadu pozic, nebo rovnou přidej fotky.");
    }
}

fn photo_settings(ui: &mut Ui, scan: &mut ScanShop) {
    ui.strong("Vybraná fotka");
    let global = scan.draft.settings.tolerance;
    let Some(photo) = scan.draft.photos.get_mut(scan.selected) else {
        ui.weak("žádná");
        return;
    };
    let mut preset = photo.preset;
    egui::ComboBox::from_label("Pohled")
        .selected_text(preset.label())
        .show_ui(ui, |ui| {
            for option in ScanPreset::ALL {
                ui.selectable_value(&mut preset, option, option.label());
            }
        });
    if preset != photo.preset {
        // Výchozí název pozice se mění s pohledem, název souboru zůstává.
        if photo.image.is_none() {
            photo.name = preset.label().to_owned();
        }
        photo.set_preset(preset);
    }
    ui.weak(photo.preset.hint());
    let mut turned =
        wheel_slider(ui, &mut photo.azimuth_deg, -180.0..=360.0, 5.0, "azimut °").changed();
    turned |= wheel_slider(ui, &mut photo.elevation_deg, -90.0..=90.0, 5.0, "elevace °").changed();
    if turned {
        photo.preset = ScanPreset::Custom;
    }
    ui.label("Srovnání siluety");
    let align = &mut photo.align;
    wheel_slider(ui, &mut align.offset_x, -0.5..=0.5, 0.01, "posun X");
    wheel_slider(ui, &mut align.offset_y, -0.5..=0.5, 0.01, "posun Y");
    wheel_slider(ui, &mut align.scale, 0.5..=2.0, 0.01, "měřítko");
    wheel_slider(
        ui,
        &mut align.rotation_deg,
        -180.0..=180.0,
        1.0,
        "otočení °",
    );
    let mut shared = photo.tolerance.is_none();
    if ui.checkbox(&mut shared, "Společná tolerance").changed() {
        photo.tolerance = (!shared).then_some(global);
    }
    if let Some(tolerance) = &mut photo.tolerance {
        wheel_slider(ui, tolerance, 5.0..=200.0, 5.0, "tolerance");
    }
    let label = if scan.picking {
        "Klikni do pozadí na fotce…"
    } else {
        "Vzorek pozadí z fotky"
    };
    ui.horizontal(|ui| {
        if ui.selectable_label(scan.picking, label).clicked() {
            scan.picking = !scan.picking;
            scan.tab = Tab::Photo;
        }
        if photo.bg_sample.is_some() && ui.button("Zrušit vzorek").clicked() {
            photo.bg_sample = None;
        }
    });
    if photo.mask_painted {
        ui.weak("Maska je upravená ručně; tolerance a vzorek ji nepřepíšou.");
    }
}

/// Volitelný rozměr: zaškrtnuté = automaticky.
fn optional_size(ui: &mut Ui, label: &str, value: &mut Option<f32>, fallback: f32) {
    ui.horizontal(|ui| {
        ui.label(label);
        let mut auto = value.is_none();
        if ui.checkbox(&mut auto, "Auto").changed() {
            *value = (!auto).then_some(fallback);
        }
        if let Some(v) = value {
            ui.add(DragValue::new(v).range(0.5..=10_000.0).suffix(" cm"));
        }
    });
}

fn global_settings(ui: &mut Ui, scan: &mut ScanShop) {
    let s = &mut scan.draft.settings;
    ui.strong("Rekonstrukce");
    ui.horizontal(|ui| {
        ui.label("Skutečná výška");
        ui.add(
            DragValue::new(&mut s.real_height_cm)
                .range(0.5..=10_000.0)
                .suffix(" cm"),
        );
    });
    let height = s.real_height_cm;
    optional_size(ui, "Šířka", &mut s.real_width_cm, height * 0.5);
    optional_size(ui, "Hloubka", &mut s.real_depth_cm, height * 0.3);
    ui.horizontal(|ui| {
        ui.label("Kvalita");
        for (label, quality) in [
            ("Rychle", Quality::Fast),
            ("Vyváženě", Quality::Balanced),
            ("Jemně", Quality::Fine),
        ] {
            if ui.button(label).clicked() {
                s.apply_quality(quality);
            }
        }
    });
    ui.horizontal(|ui| {
        ui.label("Rozlišení");
        for resolution in RESOLUTIONS {
            ui.selectable_value(&mut s.resolution, resolution, resolution.to_string());
        }
    });
    wheel_slider(ui, &mut s.tolerance, 5.0..=200.0, 5.0, "tolerance pozadí");
    wheel_slider(ui, &mut s.dilate_radius, 0..=10, 1.0, "rozšířit masku");
    wheel_slider(ui, &mut s.erode_radius, 0..=10, 1.0, "zúžit masku");
    ui.checkbox(&mut s.keep_largest, "Jen největší část");
    ui.checkbox(&mut s.fill_holes, "Zaplnit díry");
    ui.horizontal(|ui| {
        ui.label("Shoda fotek");
        for (label, value) in [
            ("Všechny", MinAgree::All),
            ("Bez jedné", MinAgree::AllButOne),
            ("Většina", MinAgree::Majority),
        ] {
            ui.selectable_value(&mut s.min_agree, value, label);
        }
    });
    wheel_slider(
        ui,
        &mut s.smoothing_iters,
        0..=MAX_SMOOTHING,
        1.0,
        "vyhlazení (průchody)",
    );
    wheel_slider(
        ui,
        &mut s.smoothing_strength,
        0.0..=1.0,
        0.05,
        "síla vyhlazení",
    );
    ui.checkbox(&mut s.inflation_enabled, "Dopočítat hloubku z obrysu")
        .on_hover_text("Když fotky o hloubce nic neříkají");
    ui.horizontal(|ui| {
        ui.label("Barva");
        ui.selectable_value(&mut s.color_mode, ColorMode::VertexColors, "Z fotek");
        ui.selectable_value(&mut s.color_mode, ColorMode::White, "Bílá");
    });
    ui.horizontal(|ui| {
        ui.label("Počátek");
        ui.selectable_value(&mut s.anchor, Anchor::Bottom, "Spodek");
        ui.selectable_value(&mut s.anchor, Anchor::Center, "Střed");
    });
    ui.weak("Ve scéně je nový objekt bílý; barvy z fotek zůstávají v modelu a exportu.");
}

fn center(ui: &mut Ui, scan: &mut ScanShop, textures: &mut Textures, preview: TextureId) {
    ui.horizontal(|ui| {
        for (label, tab) in [
            ("Fotka", Tab::Photo),
            ("Maska", Tab::Mask),
            ("3D", Tab::Model),
        ] {
            let text = RichText::new(format!("  {label}  ")).size(15.0).strong();
            ui.selectable_value(&mut scan.tab, tab, text);
        }
        ui.separator();
        if scan.draft.last_mesh.is_some() {
            if scan.draft.preview_is_current() {
                ui.colored_label(OK, "Náhled odpovídá fotkám a nastavení");
            } else {
                ui.colored_label(ACCENT, "Náhled je zastaralý – dej Sestavit");
            }
        }
    });
    ui.separator();
    let settings = scan.draft.settings.clone();
    match scan.tab {
        Tab::Photo => {
            ui.horizontal(|ui| {
                ui.checkbox(&mut scan.overlay, "Ukázat masku");
                wheel_slider(ui, &mut scan.opacity, 0.1..=1.0, 0.05, "krytí");
            });
            scan_mask_editor::canvas(ui, scan, textures, &settings);
        }
        Tab::Mask => {
            scan_mask_editor::tools(ui, scan);
            scan_mask_editor::canvas(ui, scan, textures, &settings);
        }
        Tab::Model => model_view(ui, scan, preview),
    }
}

fn model_view(ui: &mut Ui, scan: &mut ScanShop, preview: TextureId) {
    let Some(mesh) = scan.draft.last_mesh.clone() else {
        ui.weak("Zatím není co ukázat. Přidej fotky a dej Sestavit.");
        return;
    };
    ui.horizontal(|ui| {
        ui.selectable_value(&mut scan.surface, Surface::Solid, "Plný");
        ui.selectable_value(&mut scan.surface, Surface::Wireframe, "Drátěný");
        ui.selectable_value(&mut scan.surface, Surface::Colors, "Barvy z fotek");
        ui.separator();
        ui.checkbox(&mut scan.show_dimensions, "Rozměry");
        ui.checkbox(&mut scan.show_box, "Obalový kvádr");
    });
    let size = format!(
        "{:.1} × {:.1} × {:.1} cm (š × v × h)",
        mesh.width_m * 100.0,
        mesh.height_m * 100.0,
        mesh.depth_m * 100.0
    );
    let available = ui.available_size() - vec2(0.0, 90.0);
    let width = available.x.min(available.y.max(120.0) * 4.0 / 3.0);
    let image = egui::Image::new((preview, vec2(width, width * 0.75))).sense(Sense::drag());
    let response = ui
        .add(image)
        .on_hover_text("Tažením otočíš, kolečkem přiblížíš");
    if response.dragged() {
        let delta = response.drag_delta();
        scan.yaw -= delta.x * 0.01;
        scan.pitch = (scan.pitch - delta.y * 0.01).clamp(-1.5, 1.5);
    }
    if response.hovered() {
        let wheel = ui.input(|i| i.smooth_scroll_delta().y);
        scan.zoom = (scan.zoom * (wheel * 0.002).exp()).clamp(0.3, 6.0);
    }
    if scan.show_dimensions {
        ui.painter().text(
            response.rect.left_bottom() + vec2(8.0, -8.0),
            egui::Align2::LEFT_BOTTOM,
            &size,
            egui::FontId::proportional(15.0),
            Color32::WHITE,
        );
    }
    ui.label(format!(
        "Vrcholů {} · trojúhelníků {} · {size}",
        mesh.vertex_count(),
        mesh.triangle_count()
    ));
    ui.label(format!(
        "Odhad přesnosti {:.0} % · pohledů {}",
        mesh.accuracy * 100.0,
        mesh.view_count
    ));
    for warning in &mesh.warnings {
        ui.colored_label(ACCENT, warning);
    }
}

fn dialogs(ctx: &egui::Context, editor: &mut Editor) {
    let Some(scan) = editor.scan.as_mut() else {
        return;
    };
    if scan.confirm_leave {
        let mut leave = false;
        egui::Modal::new("scan-leave".into()).show(ctx, |ui| {
            ui.heading("Nepoužitý sken");
            ui.label("Fotky a masky se s projektem neukládají a odchodem se ztratí.");
            ui.label("Scéna zůstane, jak je.");
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button("Vrátit se do dílny").clicked() {
                    scan.confirm_leave = false;
                }
                if ui.button("Zahodit změny").clicked() {
                    leave = true;
                }
            });
        });
        if leave {
            editor.view = scan.back;
            editor.scan = None;
        }
        return;
    }

    if !scan.choose_replace {
        return;
    }
    let users = scan
        .source
        .as_ref()
        .map_or(0, |id| editor.session.mesh_users(id));
    let mut choice = None;
    let mut cancel = false;
    egui::Modal::new("scan-replace".into()).show(ctx, |ui| {
        ui.heading("Dílna je otevřená ze skenu ve scéně");
        if users > 1 {
            ui.label(format!("Stejný model má {users} objektů. Kam nový použít?"));
            if ui.button(format!("Nahradit všude ({users}×)")).clicked() {
                choice = Some(Some(true));
            }
            if ui.button("Nahradit jen u tohoto objektu").clicked() {
                choice = Some(Some(false));
            }
        } else if ui.button("Nahradit model objektu").clicked() {
            choice = Some(Some(false));
        }
        if ui.button("Přidat jako nový objekt").clicked() {
            choice = Some(None);
        }
        ui.add_space(6.0);
        if ui.button("Zrušit").clicked() {
            cancel = true;
        }
    });
    if cancel {
        scan.choose_replace = false;
    }
    match choice {
        Some(Some(everywhere)) => editor.replace_scan(everywhere),
        Some(None) => editor.add_scan_object(),
        None => {}
    }
}
