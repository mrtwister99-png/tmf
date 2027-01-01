//! Tvarování krabic přímo v projekčním náhledu: na rozích se ukážou body,
//! tažením za bod se celý tvar protáhne a protější roh zůstane na místě.
//! Mění základní (fyzický) rozměr a polohu objektu, ne animaci ani projektor.

use bevy::math::{Vec2, Vec3};
use bevy_egui::egui::{self, Color32, FontId, Key, Rect, RichText, Stroke, Ui, vec2};
use tms_core::align::project_point;
use tms_core::camera::drag_point;
use tms_core::{Session, primitive};

use crate::actions::{Action, Editor};
use crate::align_ui::magnifier_hint;
use crate::output::from_ndc;

const POINT: Color32 = Color32::from_rgb(90, 200, 255);
const HELD: Color32 = Color32::from_rgb(255, 60, 200);
/// Jak daleko od bodu ho ještě kurzor chytí.
const GRAB: f32 = 14.0;
/// Rohy opsaného kvádru pro tvary bez vlastních rohů (koule, sken).
const BOX: [Vec3; 8] = [
    Vec3::new(-0.5, -0.5, -0.5),
    Vec3::new(0.5, -0.5, -0.5),
    Vec3::new(-0.5, 0.5, -0.5),
    Vec3::new(0.5, 0.5, -0.5),
    Vec3::new(-0.5, -0.5, 0.5),
    Vec3::new(0.5, -0.5, 0.5),
    Vec3::new(-0.5, 0.5, 0.5),
    Vec3::new(0.5, 0.5, 0.5),
];

/// Probíhající tvarování; do projektu se ukládá rovnou rozměr objektu.
#[derive(Default)]
pub struct Shaping {
    /// Vybraný roh: objekt a bod v jeho souřadnicích.
    pub point: Option<(String, Vec3)>,
}

/// Body, za které jde táhnout: objekt, roh a místo v obraze.
fn handles(editor: &Editor) -> Vec<(String, Vec3, Vec2)> {
    let session = &editor.session;
    let projector = &session.project.projector;
    let mut out = Vec::new();
    for object in &session.project.objects {
        let pose = session.displayed_pose(object);
        let mut corners = primitive::corners(object.shape);
        if corners.is_empty() {
            corners = BOX.to_vec();
        }
        for local in corners {
            let world = pose.position + pose.rotation * (pose.scale * local);
            let inside = project_point(projector, world).filter(|p| p.abs().max_element() < 1.0);
            if let Some(ndc) = inside {
                out.push((object.id.clone(), local, ndc));
            }
        }
    }
    out
}

/// Posun rohu v obraze o `step` (v souřadnicích obrazu −1…1) a protažení
/// tvaru podle toho. Roh se drží ve své hloubce, jinou z jednoho pohledu
/// určit nelze.
fn drag(session: &mut Session, id: &str, local: Vec3, step: Vec2) {
    let Some(object) = session.project.object(id) else {
        return;
    };
    let pose = session.displayed_pose(object);
    let world = pose.position + pose.rotation * (pose.scale * local);
    let projector = &session.project.projector;
    let moved = project_point(projector, world)
        .and_then(|ndc| drag_point(projector, world, ndc + step))
        .map(|moved| moved - world);
    if let Some(delta) = moved {
        session.stretch_object(id, local, delta);
    }
}

/// Myš a klávesy nad náhledem při tvarování.
pub fn interact(ui: &mut Ui, editor: &mut Editor, response: &egui::Response) {
    let Some(mut shaping) = editor.shaping.take() else {
        return;
    };
    let image = response.rect;
    let points = handles(editor);

    // Roh se chytá hned při stisku, aby tažení začalo pod kurzorem.
    let pressed = ui.input(|i| i.pointer.primary_pressed());
    if pressed
        && editor.confirm.is_none()
        && let Some(cursor) = response.interact_pointer_pos()
    {
        shaping.point = points
            .iter()
            .filter_map(|(id, local, ndc)| {
                let distance = from_ndc(image, *ndc).distance(cursor);
                (distance <= GRAB).then(|| (distance, id.clone(), *local))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, id, local)| (id, local));
    }

    let fine = ui.input(|i| i.modifiers.shift);
    if let Some((id, local)) = shaping.point.clone() {
        if response.dragged_by(egui::PointerButton::Primary) {
            let d = response.drag_delta() * if fine { 0.2 } else { 1.0 };
            let step = Vec2::new(d.x / image.width(), -d.y / image.height()) * 2.0;
            drag(&mut editor.session, &id, local, step);
        }
        let typing = ui.ctx().text_edit_focused() || editor.confirm.is_some();
        if !typing {
            // Šipky nesmí zároveň posouvat posuvník vpravo.
            if let Some(focus) = ui.ctx().memory(|m| m.focused()) {
                ui.ctx().memory_mut(|m| m.surrender_focus(focus));
            }
            let step = ui.input(|i| {
                let count = |key: Key| {
                    let hits = i.events.iter().filter(
                        |e| matches!(e, egui::Event::Key { key: k, pressed: true, .. } if *k == key),
                    );
                    hits.count() as f32
                };
                Vec2::new(
                    count(Key::ArrowRight) - count(Key::ArrowLeft),
                    count(Key::ArrowUp) - count(Key::ArrowDown),
                )
            });
            if step != Vec2::ZERO {
                let [w, h] = editor
                    .session
                    .project
                    .projector
                    .resolution
                    .map(|v| v as f32);
                let pixels = if fine { 10.0 } else { 1.0 };
                drag(
                    &mut editor.session,
                    &id,
                    local,
                    step * pixels * 2.0 / Vec2::new(w, h),
                );
            }
        }
    }

    paint(ui, image, editor, &points, &shaping);
    if let Some(cursor) = ui.input(|i| i.pointer.hover_pos())
        && response.dragged()
        && let Some(at) = held_at(image, &points, &shaping)
    {
        magnifier_hint(&ui.painter_at(image), cursor, at);
    }
    editor.shaping = Some(shaping);
}

/// Místo vybraného rohu v obraze.
fn held_at(image: Rect, points: &[(String, Vec3, Vec2)], shaping: &Shaping) -> Option<egui::Pos2> {
    let (held, corner) = shaping.point.as_ref()?;
    let found = points
        .iter()
        .find(|(id, local, _)| id == held && local == corner)?;
    Some(from_ndc(image, found.2))
}

fn paint(
    ui: &Ui,
    image: Rect,
    editor: &Editor,
    points: &[(String, Vec3, Vec2)],
    shaping: &Shaping,
) {
    let painter = ui.painter_at(image);
    for (id, local, ndc) in points {
        let at = from_ndc(image, *ndc);
        let held = shaping
            .point
            .as_ref()
            .is_some_and(|(held, corner)| held == id && corner == local);
        painter.circle_filled(at, 4.0, Color32::BLACK);
        if held {
            painter.circle_stroke(at, 9.0, Stroke::new(2.0, HELD));
            painter.circle_filled(at, 2.5, HELD);
        } else {
            painter.circle_stroke(at, 6.0, Stroke::new(2.0, POINT));
        }
    }
    // U vybraného rohu rovnou rozměry krabice, ať je co měřit s metrem.
    let Some((id, _)) = &shaping.point else {
        return;
    };
    let Some(object) = editor.session.project.object(id) else {
        return;
    };
    let Some(at) = held_at(image, points, shaping) else {
        return;
    };
    let [x, y, z] = object.base.scale.map(|s| s * 100.0);
    let text = format!("{} · {x:.0} × {y:.0} × {z:.0} cm", object.name);
    let galley = painter.layout_no_wrap(text, FontId::proportional(13.0), HELD);
    let corner = at + vec2(14.0, -8.0) - vec2(0.0, galley.size().y);
    let box_ = Rect::from_min_size(corner, galley.size()).expand(3.0);
    painter.rect_filled(box_, 3.0, Color32::from_black_alpha(190));
    painter.galley(corner, galley, HELD);
}

/// Postup tvarování v pravém panelu.
pub fn panel(ui: &mut Ui, editor: &mut Editor) {
    if editor.shaping.is_none() {
        if ui
            .button(RichText::new("Upravit tvar krabic").strong())
            .on_hover_text("Body na rozích: tažením protáhneš krabici na skutečný rozměr")
            .clicked()
        {
            editor.queue.push(Action::ToggleShaping);
        }
        return;
    }
    ui.label("1. Chyť v náhledu roh krabice (modrý kroužek).");
    ui.label("2. Táhni ho tam, kam patří roh té skutečné. Protější roh zůstane na místě.");
    ui.weak(
        "Šipky = 1 pixel, Shift + šipky = 10 pixelů, tažení se Shiftem = jemně. \
         U vybraného rohu jsou rozměry krabice v centimetrech.",
    );
    ui.weak(
        "Mění se rozměry a poloha krabice ve fázi 1, ne projektor a ne animace. \
         Táhneš za roh, který vidíš; hýbe-li krabicí animace, zastav ji mezerníkem. \
         Hloubku z jednoho pohledu poznat nelze: roh jde do stran a nahoru dolů, \
         blíž k projektoru ne. Ctrl+Z vrací.",
    );
    ui.add_space(4.0);
    if ui.button(RichText::new("Hotovo (Esc)").strong()).clicked() {
        editor.queue.push(Action::ToggleShaping);
    }
    ui.allocate_space(vec2(0.0, 2.0));
}
