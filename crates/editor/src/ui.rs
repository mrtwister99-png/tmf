//! Rozhraní v egui. Mění stav přes [`Session`]; operace se soubory, přehrávání
//! a klíče řadí jako [`Action`], aby proběhly až po zpracování všech polí.

use bevy::prelude::{Local, Res, ResMut, Result, UVec2};
use bevy_egui::egui::{
    self, Align2, Color32, DragValue, FontId, Key, KeyboardShortcut, Modifiers, Panel, Pos2, Rect,
    RichText, Sense, Stroke, TextureId, Ui, vec2,
};
use bevy_egui::{EguiContexts, EguiTextureHandle};
use tms_core::camera::{WORK_FOV_Y_DEG, ray_cube, view_ray};
use tms_core::project::{
    MAX_DURATION_S, MAX_FOV_DEG, MAX_POSITION, MAX_ROTATION_DEG, MAX_SCALE, MIN_DURATION_S,
    MIN_FOV_DEG, MIN_SCALE,
};
use tms_core::{Mode, Session};

use crate::actions::{Action, Editor};
use crate::scene::Views;

const ACCENT: Color32 = Color32::from_rgb(255, 150, 30);
const KEY_COLOR: Color32 = Color32::from_rgb(255, 210, 60);

pub fn draw(
    mut contexts: EguiContexts,
    mut editor: ResMut<Editor>,
    mut views: ResMut<Views>,
    mut textures: Local<Option<(TextureId, TextureId)>>,
    images: Res<bevy::prelude::Assets<bevy::prelude::Image>>,
) -> Result {
    let (work_texture, projector_texture) = *textures.get_or_insert_with(|| {
        (
            contexts.add_image(EguiTextureHandle::Strong(views.work.clone())),
            contexts.add_image(EguiTextureHandle::Strong(views.projector.clone())),
        )
    });
    let ctx = contexts.ctx_mut()?;
    let editor = &mut *editor;

    shortcuts(ctx, editor);

    let mut root = Ui::new(
        ctx.clone(),
        "root".into(),
        egui::UiBuilder::new()
            .layer_id(egui::LayerId::background())
            .max_rect(ctx.viewport_rect()),
    );

    // Pořadí je záměrné: inspektor se zpracuje dřív než časová osa a výběr,
    // takže rozepsaná hodnota se potvrdí ještě pro původní objekt a čas.
    Panel::top("toolbar").show(&mut root, |ui| toolbar(ui, editor));
    Panel::right("inspector")
        .exact_size(300.0)
        .show(&mut root, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| inspector(ui, editor));
        });
    Panel::bottom("timeline")
        .exact_size(150.0)
        .show(&mut root, |ui| timeline(ui, editor));
    Panel::left("objects")
        .exact_size(230.0)
        .show(&mut root, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| object_list(ui, editor));
        });
    let projector_width = (root.available_width() * 0.38).max(240.0);
    Panel::right("projector_view")
        .resizable(true)
        .default_size(projector_width)
        .show(&mut root, |ui| {
            let size = images
                .get(&views.projector)
                .map_or(UVec2::ONE, |i| i.size());
            projector_view(ui, projector_texture, size);
        });
    egui::CentralPanel::default().show(&mut root, |ui| {
        work_view(ui, editor, &mut views, work_texture);
    });

    confirm_dialog(ctx, editor);
    Ok(())
}

fn shortcuts(ctx: &egui::Context, editor: &mut Editor) {
    if ctx.text_edit_focused() || editor.confirm.is_some() {
        return;
    }
    let command_shift = Modifiers::COMMAND | Modifiers::SHIFT;
    // Specifičtější zkratky musí být první.
    let table = [
        (command_shift, Key::S, Action::SaveAs),
        (Modifiers::COMMAND, Key::S, Action::Save),
        (Modifiers::COMMAND, Key::O, Action::OpenProject),
        (Modifiers::COMMAND, Key::N, Action::NewProject),
        (Modifiers::NONE, Key::Space, Action::TogglePlay),
        (Modifiers::NONE, Key::Home, Action::Rewind),
        (Modifiers::NONE, Key::K, Action::InsertKey),
        (Modifiers::NONE, Key::F, Action::ResetWorkView),
    ];
    for (modifiers, key, action) in table {
        if ctx.input_mut(|i| i.consume_shortcut(&KeyboardShortcut::new(modifiers, key))) {
            editor.queue.push(action);
        }
    }
}

fn toolbar(ui: &mut Ui, editor: &mut Editor) {
    ui.add_space(4.0);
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
        ui.label("Režim:");
        let mode = editor.session.mode();
        for (label, target) in [("Rozmístění", Mode::Layout), ("Animace", Mode::Animation)] {
            let text = RichText::new(label).size(15.0).strong();
            if ui.selectable_label(mode == target, text).clicked() {
                editor.queue.push(Action::SetMode(target));
            }
        }
        ui.separator();
        let dirty = if editor.session.is_dirty() {
            " • neuložené změny"
        } else {
            ""
        };
        ui.label(format!("{}{dirty}", editor.file_name()));
    });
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

fn object_list(ui: &mut Ui, editor: &mut Editor) {
    ui.heading("Objekty");
    let session = &mut editor.session;
    let mut clicked = None;
    for object in &session.project.objects {
        let selected = session.selected.as_deref() == Some(object.id.as_str());
        let keys = object.keys.len();
        let label = if keys == 0 {
            object.name.clone()
        } else {
            format!("{}  (klíčů: {keys})", object.name)
        };
        if ui
            .selectable_label(selected, label)
            .on_hover_text(format!("ID: {}", object.id))
            .clicked()
        {
            clicked = Some(object.id.clone());
        }
    }
    if clicked.is_some() {
        session.selected = clicked;
    }

    ui.separator();
    ui.heading("Virtuální projektor");
    let projector = &mut session.project.projector;
    ui.label("Pozice [m]");
    vector_row(
        ui,
        &mut projector.position,
        0.02,
        -MAX_POSITION..=MAX_POSITION,
    );
    ui.label("Rotace [°]  (X sklon, Y otočení, Z náklon)");
    vector_row(
        ui,
        &mut projector.rotation_deg,
        0.25,
        -MAX_ROTATION_DEG..=MAX_ROTATION_DEG,
    );
    ui.horizontal(|ui| {
        ui.label("Svislý zorný úhel");
        ui.add(
            number(&mut projector.fov_y_deg, 0.2, MIN_FOV_DEG..=MAX_FOV_DEG)
                .max_decimals(2)
                .suffix(" °"),
        );
    });
    let [w, h] = projector.resolution;
    ui.weak(format!("Rozlišení výstupu {w}×{h}"));

    ui.separator();
    if ui
        .button("Výchozí pracovní pohled (F)")
        .on_hover_text("Nemění projektor")
        .clicked()
    {
        editor.queue.push(Action::ResetWorkView);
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

/// Tři pole X/Y/Z v jednom řádku. Vrací `true` při změně.
fn vector_row(
    ui: &mut Ui,
    values: &mut [f32; 3],
    speed: f64,
    range: std::ops::RangeInclusive<f32>,
) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        for (value, axis) in values.iter_mut().zip(["X", "Y", "Z"]) {
            ui.label(axis);
            changed |= ui
                .add_sized(
                    vec2(52.0, 18.0),
                    number(value, speed, range.clone()).max_decimals(3),
                )
                .changed();
        }
    });
    changed
}

fn inspector(ui: &mut Ui, editor: &mut Editor) {
    ui.heading("Vlastnosti");
    let session = &mut editor.session;
    let Some(id) = session.selected.clone() else {
        ui.label("Vyber kostku v seznamu nebo kliknutím v pracovním pohledu.");
        return;
    };
    let Some(mut values) = session.editable_values(&id) else {
        return;
    };
    if let Some(object) = session.project.object(&id) {
        ui.label(RichText::new(&object.name).size(16.0).color(ACCENT));
    }
    match session.mode() {
        Mode::Layout => {
            ui.strong("ROZMÍSTĚNÍ – základní poloha");
            ui.weak("Kde stojí skutečná krabice. Animace se zde nezobrazuje.");
        }
        Mode::Animation => {
            ui.strong("ANIMACE – póza vůči základu");
            ui.weak(
                "0 / 0 / měřítko 1 = základní poloha. Posun je v osách scény, \
                 rotace v osách kostky.",
            );
            if !session.preview() {
                ui.colored_label(ACCENT, "Náhled animace je vypnutý – pózu nelze upravit.");
            } else if session.is_playing() {
                ui.weak("Během přehrávání pózu nelze upravit.");
            }
        }
    }
    ui.add_space(4.0);

    let before = values;
    ui.add_enabled_ui(session.can_edit(), |ui| {
        // Samostatné ID pro každý objekt a režim, aby se nepřenášel rozepsaný text.
        ui.push_id((&id, session.mode() == Mode::Layout), |ui| {
            let relative = session.mode() == Mode::Animation;
            ui.label(if relative { "Posun [m]" } else { "Pozice [m]" });
            vector_row(ui, &mut values.position, 0.01, -MAX_POSITION..=MAX_POSITION);
            ui.label("Rotace [°]");
            vector_row(
                ui,
                &mut values.rotation_deg,
                0.5,
                -MAX_ROTATION_DEG..=MAX_ROTATION_DEG,
            );
            ui.label("Měřítko [×]");
            vector_row(ui, &mut values.scale, 0.01, MIN_SCALE..=MAX_SCALE);
        });
    });
    if values != before {
        session.set_values(&id, values);
    }

    if session.mode() == Mode::Animation {
        ui.add_space(4.0);
        if session.has_draft(&id) {
            ui.colored_label(
                ACCENT,
                "Upravená póza ještě není v klíči. Změna času ji zahodí.",
            );
            if ui.button("Zahodit úpravu pózy").clicked() {
                session.discard_draft(&id);
            }
        } else if session.has_key_here(&id) {
            ui.colored_label(KEY_COLOR, "V tomto čase je klíč.");
        }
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
        if response.changed()
            && new_duration != duration
            && let Err(message) = editor.session.set_duration(new_duration)
        {
            editor.error(message);
        }
    });

    ruler(ui, &mut editor.session);

    let session = &mut editor.session;
    let selected = session.selected.clone();
    ui.horizontal(|ui| {
        let Some(id) = selected else {
            ui.weak("Pro vkládání klíčů vyber kostku.");
            return;
        };
        let here = session.has_key_here(&id);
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
        let times: Vec<f64> = session
            .selected_object()
            .map(|o| o.keys.iter().map(|k| k.time_s).collect())
            .unwrap_or_default();
        if times.is_empty() {
            ui.weak("Vybraná kostka zatím nemá klíče.");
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
/// vybrané kostky.
fn ruler(ui: &mut Ui, session: &mut Session) {
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), 48.0), Sense::click_and_drag());
    let inner = rect.shrink2(vec2(10.0, 0.0));
    let duration = session.project.clip.duration_s;
    let x_of = |t: f64| inner.left() + (t / duration) as f32 * inner.width();

    if (response.dragged() || response.clicked())
        && let Some(pointer) = response.interact_pointer_pos()
    {
        let raw = f64::from((pointer.x - inner.left()) / inner.width()) * duration;
        // Přichytí na klíč do 6 bodů, jinak na setiny sekundy.
        let snapped = session
            .selected_object()
            .and_then(|o| {
                o.keys
                    .iter()
                    .map(|k| k.time_s)
                    .find(|t| (x_of(*t) - pointer.x).abs() <= 6.0)
            })
            .unwrap_or_else(|| (raw * 100.0).round() / 100.0);
        session.pause();
        session.seek(snapped);
    }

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

    if let Some(object) = session.selected_object() {
        for key in &object.keys {
            let center = Pos2::new(x_of(key.time_s), rect.bottom() - 11.0);
            let r = 7.0;
            painter.add(egui::Shape::convex_polygon(
                vec![
                    center + vec2(0.0, -r),
                    center + vec2(r, 0.0),
                    center + vec2(0.0, r),
                    center + vec2(-r, 0.0),
                ],
                KEY_COLOR,
                Stroke::new(1.0, Color32::BLACK),
            ));
        }
    }

    let x = x_of(session.time());
    painter.line_segment(
        [Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom())],
        Stroke::new(2.0, ACCENT),
    );
}

fn work_view(ui: &mut Ui, editor: &mut Editor, views: &mut Views, texture: TextureId) {
    ui.strong("Pracovní pohled");
    ui.weak("Klik: výběr · tažení levým: oblet · pravým/středním: posun · kolečko: přiblížení");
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
        session.selected = session
            .project
            .objects
            .iter()
            .filter_map(|o| ray_cube(ray, &session.displayed_pose(o)).map(|t| (t, &o.id)))
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, id)| id.clone());
    }
}

fn projector_view(ui: &mut Ui, texture: TextureId, resolution: UVec2) {
    ui.strong("Projekční výstup");
    ui.weak("Čistý obraz z virtuálního projektoru");
    let available = ui.available_size().max(vec2(32.0, 32.0));
    let (area, _) = ui.allocate_exact_size(available, Sense::hover());
    // Zachovat poměr stran, zbytek jsou okraje mimo výstup.
    let aspect = resolution.x as f32 / resolution.y.max(1) as f32;
    let width = area.width().min(area.height() * aspect);
    let image = Rect::from_min_size(area.min, vec2(width, width / aspect));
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
        egui::StrokeKind::Outside,
    );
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
            ui.colored_label(
                ACCENT,
                "Póza bez vloženého klíče se neuloží ani volbou Uložit.",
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
    use super::parse_number;

    #[test]
    fn accepts_decimal_comma_and_rejects_garbage() {
        assert_eq!(parse_number("-0,4"), Some(-0.4));
        assert_eq!(parse_number(" 1.5 "), Some(1.5));
        assert_eq!(parse_number("−2"), Some(-2.0));
        assert_eq!(parse_number("abc"), None);
        assert_eq!(parse_number("1,2,3"), None);
    }
}
