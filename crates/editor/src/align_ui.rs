//! Srovnání obrazu se skutečnými předměty: rohy se v náhledu chytají myší a
//! dotahují tam, kde je má projektor na předmětu trefit.

use bevy::math::Vec2;
use bevy_egui::egui::{self, Color32, Key, Pos2, Rect, RichText, Stroke, Ui, vec2};
use tms_core::Alignment;
use tms_core::align::project_point;
use tms_core::camera::Ray;
use tms_core::primitive;

use crate::actions::{Action, Editor};
use crate::output::{from_ndc, lit_object, to_ndc};
use crate::ui::hit_object;

const POINT: Color32 = Color32::from_rgb(60, 220, 120);
const SELECTED: Color32 = Color32::from_rgb(255, 60, 200);
/// Jak daleko od bodu ho ještě kurzor chytí.
const GRAB: f32 = 14.0;

/// Umístěné body; na projektoru má vybraný i kříž přes celý obraz.
pub fn paint_points(painter: &egui::Painter, image: Rect, align: &Alignment, projector: bool) {
    let painter = painter.with_clip_rect(image);
    for (i, point) in align.points.iter().enumerate() {
        let at = from_ndc(image, point.target);
        if align.selected == Some(i) {
            if projector {
                let thin = Stroke::new(1.0, SELECTED);
                painter.hline(image.x_range(), at.y, thin);
                painter.vline(at.x, image.y_range(), thin);
            }
            painter.circle_stroke(at, 10.0, Stroke::new(2.0, SELECTED));
            painter.circle_filled(at, 1.5, SELECTED);
        } else {
            painter.circle_stroke(at, 6.0, Stroke::new(2.0, POINT));
        }
    }
}

/// Rohy, na které projektor vidí: objekt, místo na něm a poloha v obraze.
fn visible_corners(editor: &Editor) -> Vec<(String, bevy::math::Vec3, Vec2)> {
    let session = &editor.session;
    let projector = &session.project.projector;
    let origin = bevy::math::Vec3::from_array(projector.position);
    let mut out = Vec::new();
    for object in &session.project.objects {
        let pose = session.displayed_pose(object);
        for local in primitive::corners(object.shape) {
            let world = pose.position + pose.rotation * (pose.scale * local);
            let Some(ndc) = project_point(projector, world).filter(|p| p.abs().max_element() < 1.0)
            else {
                continue;
            };
            let away = world - origin;
            let ray = Ray {
                origin,
                direction: away.normalize(),
            };
            let hidden = hit_object(session, ray)
                .is_some_and(|(distance, _)| distance < away.length() * 0.995);
            if !hidden {
                out.push((object.id.clone(), local, ndc));
            }
        }
    }
    out
}

/// Myš a klávesy nad náhledem při srovnávání.
pub fn interact(ui: &mut Ui, editor: &mut Editor, response: &egui::Response) {
    let Some(mut align) = editor.align.take() else {
        return;
    };
    let image = response.rect;
    align.follow(&editor.session.project);
    let corners = visible_corners(editor);

    // Výběr hned při stisku, aby tažení začalo pod kurzorem.
    let pressed = ui.input(|i| i.pointer.primary_pressed());
    if pressed
        && editor.confirm.is_none()
        && let Some(cursor) = response.interact_pointer_pos()
    {
        let near = |ndc: Vec2| {
            let distance = from_ndc(image, ndc).distance(cursor);
            (distance <= GRAB).then_some(distance)
        };
        let placed = align
            .points
            .iter()
            .enumerate()
            .filter_map(|(i, p)| Some((near(p.target)?, i)))
            .min_by(|a, b| a.0.total_cmp(&b.0));
        let corner = corners
            .iter()
            .filter_map(|(id, local, ndc)| Some((near(*ndc)?, id, *local)))
            .min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, index)) = placed {
            align.selected = Some(index);
        } else if let Some((_, id, local)) = corner {
            align.pick(&editor.session.project, id, local);
        } else if let Some((id, local)) = lit_object(editor, to_ndc(image, cursor)) {
            // Místo na ploše: značka na válci, kouli nebo skenu.
            align.pick(&editor.session.project, &id, local);
        } else {
            align.selected = None;
        }
    }

    let project = &mut editor.session.project;
    let fine = ui.input(|i| i.modifiers.shift);
    if response.dragged_by(egui::PointerButton::Primary) {
        let d = response.drag_delta() * if fine { 0.2 } else { 1.0 };
        let step = Vec2::new(d.x / image.width(), -d.y / image.height()) * 2.0;
        align.nudge(project, step);
    }

    let typing = ui.ctx().text_edit_focused() || editor.confirm.is_some();
    if !typing && align.selected.is_some() {
        // Šipky nesmí zároveň posouvat posuvník vpravo.
        if let Some(id) = ui.ctx().memory(|m| m.focused()) {
            ui.ctx().memory_mut(|m| m.surrender_focus(id));
        }
        let (step, delete) = ui.input(|i| {
            let count = |key: Key| {
                let hits = i.events.iter().filter(
                    |e| matches!(e, egui::Event::Key { key: k, pressed: true, .. } if *k == key),
                );
                hits.count() as f32
            };
            let step = Vec2::new(
                count(Key::ArrowRight) - count(Key::ArrowLeft),
                count(Key::ArrowUp) - count(Key::ArrowDown),
            );
            (step, i.key_pressed(Key::Delete))
        });
        let [w, h] = project.projector.resolution.map(|v| v as f32);
        let pixels = if fine { 10.0 } else { 1.0 };
        align.nudge(project, step * pixels * 2.0 / Vec2::new(w, h));
        if delete {
            align.remove_selected();
        }
    }

    let painter = ui.painter_at(image);
    for (_, _, ndc) in &corners {
        let at = from_ndc(image, *ndc);
        painter.circle_filled(at, 4.0, Color32::BLACK);
        painter.circle_filled(at, 2.5, Color32::WHITE);
    }
    paint_points(&painter, image, &align, false);
    if let Some(cursor) = ui.input(|i| i.pointer.hover_pos())
        && let Some(point) = align.selected.and_then(|i| align.points.get(i))
        && response.dragged()
    {
        magnifier_hint(&painter, cursor, from_ndc(image, point.target));
    }
    editor.align = Some(align);
}

/// Při jemném tažení se kurzor od bodu vzdálí; čára ukáže, co se táhne.
pub(crate) fn magnifier_hint(painter: &egui::Painter, cursor: Pos2, at: Pos2) {
    if cursor.distance(at) > GRAB {
        painter.line_segment([cursor, at], Stroke::new(1.0, SELECTED));
    }
}

/// Postup a stav srovnávání v pravém panelu.
pub fn panel(ui: &mut Ui, editor: &mut Editor) {
    let Some(align) = &mut editor.align else {
        if ui
            .button(RichText::new("Srovnat podle rohů").strong())
            .on_hover_text("Dotáhnout obraz na skutečné krabice")
            .clicked()
        {
            editor.queue.push(Action::ToggleAlign);
        }
        return;
    };
    ui.label("1. Chyť v náhledu roh (bílá tečka).");
    ui.label("2. Dívej se na skutečnou krabici a táhni, dokud kříž nesedí na jejím rohu.");
    ui.label("3. Opakuj na dalších rozích: 6 rohů, z toho aspoň 2 vzadu nebo na boku.");
    ui.weak("Šipky = 1 pixel, Shift + šipky = 10 pixelů, tažení se Shiftem = jemně. Delete bod odebere.");
    ui.weak("I roh, který už sedí, potvrď kliknutím. Dřív umístěné rohy zůstávají na místě.");
    ui.weak("Srovnává se podle toho, co je na obraze teď. Běží-li animace, přetoč na začátek.");
    ui.add_space(4.0);
    let errors = align.errors(&editor.session.project);
    let count = errors.len();
    let worst = errors.iter().copied().fold(0.0, f32::max);
    let good = Color32::from_rgb(110, 220, 130);
    let (text, color) = match count {
        0..=5 => (
            format!("Bodů: {count} z doporučených 6"),
            ui.visuals().text_color(),
        ),
        _ if worst <= 3.0 => (format!("Sedí. Bodů: {count}"), good),
        _ => (format!("Bodů: {count}"), ui.visuals().text_color()),
    };
    ui.colored_label(color, text);
    if worst > 3.0 {
        ui.colored_label(
            Color32::from_rgb(255, 150, 30),
            format!(
                "Body si odporují, nejhorší je vedle o {worst:.0} px. Zkontroluj rozměry \
                 a rozestavení krabic, nebo bod odeber a umísti znovu."
            ),
        );
    }
    for (i, error) in errors.iter().enumerate() {
        let name = editor
            .session
            .project
            .object(&align.points[i].object)
            .map_or("?", |o| o.name.as_str());
        let text = format!("{}. {name} · {error:.1} px", i + 1);
        if ui
            .selectable_label(align.selected == Some(i), text)
            .clicked()
        {
            align.selected = Some(i);
        }
    }
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        let any = align.selected.is_some();
        if ui
            .add_enabled(any, egui::Button::new("Odebrat bod"))
            .clicked()
        {
            align.remove_selected();
        }
        if ui.button(RichText::new("Hotovo (Esc)").strong()).clicked() {
            editor.queue.push(Action::ToggleAlign);
        }
    });
    ui.allocate_space(vec2(0.0, 2.0));
}
