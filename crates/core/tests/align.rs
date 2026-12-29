//! Srovnání projektoru podle bodů: skutečný projektor je zadaný předem a test
//! hraje uživatele, který rohy dotahuje tam, kam je promítá.

use glam::{Vec2, Vec3};
use tms_core::align::{Alignment, project_point};
use tms_core::camera::projector_ray;
use tms_core::{Project, Projector};

/// Projektor na stole: obraz jde od osy objektivu nahoru.
fn real() -> Projector {
    Projector {
        position: [3.0, 0.6, 4.9],
        rotation_deg: [2.0, 31.0, 1.2],
        fov_y_deg: 38.0,
        lens_shift: [0.0, 0.4],
        resolution: [1920, 1080],
    }
}

fn world(project: &Project, object: &str, local: Vec3) -> Vec3 {
    let pose = project.object(object).unwrap().base.pose();
    pose.position + pose.rotation * (pose.scale * local)
}

/// Dotáhne roh na místo, kam ho promítá skutečný projektor.
fn drag(a: &mut Alignment, project: &mut Project, object: &str, local: [f32; 3], off: Vec2) {
    let local = Vec3::from_array(local) * 0.5;
    a.pick(project, object, local);
    let wanted = project_point(&real(), world(project, object, local)).unwrap() + off;
    assert!(wanted.abs().max_element() < 1.0, "roh mimo obraz: {wanted}");
    let point = &a.points[a.selected.unwrap()];
    let step = (wanted - point.target) / 20.0;
    for _ in 0..20 {
        a.nudge(project, step);
    }
}

const DRAGS: [(usize, [f32; 3]); 7] = [
    (0, [-1.0, -1.0, 1.0]),
    (1, [1.0, -1.0, 1.0]),
    (2, [-1.0, 1.0, 1.0]),
    (3, [1.0, 1.0, 1.0]),
    (3, [1.0, 1.0, -1.0]),
    (1, [1.0, -1.0, -1.0]),
    (2, [-1.0, 1.0, -1.0]),
];

fn start() -> Project {
    let mut project = Project::default();
    project.projector.resolution = [1920, 1080];
    project
}

#[test]
fn dragging_corners_finds_the_real_projector() {
    let mut project = start();
    let ids: Vec<String> = project.objects.iter().map(|o| o.id.clone()).collect();
    let mut a = Alignment::new(&project.projector);
    for (count, (object, local)) in DRAGS.into_iter().enumerate() {
        drag(&mut a, &mut project, &ids[object], local, Vec2::ZERO);
        // Dřív umístěné body zůstávají na místě po každém kroku.
        for error in a.errors(&project) {
            assert!(error < 1.0, "bod {count}: {error} px");
        }
    }
    let (found, real) = (&project.projector, real());
    let off = Vec3::from_array(found.position).distance(Vec3::from_array(real.position));
    assert!(off < 0.02, "{found:?}");
    assert!((found.fov_y_deg - real.fov_y_deg).abs() < 0.2, "{found:?}");
    // Sedí i rohy, které uživatel nezadal.
    for object in &ids {
        for i in 0..8 {
            let sign = |bit: i32| if i & bit == 0 { -0.5 } else { 0.5 };
            let p = world(&project, object, Vec3::new(sign(1), sign(2), sign(4)));
            let (a, b) = (project_point(found, p), project_point(&real, p));
            let miss = (a.unwrap() - b.unwrap()).length() * 540.0;
            assert!(miss < 1.0, "{miss} px");
        }
    }
    project.to_json().unwrap();
}

#[test]
fn imprecise_points_still_give_a_sane_projector() {
    let mut project = start();
    let ids: Vec<String> = project.objects.iter().map(|o| o.id.clone()).collect();
    let mut a = Alignment::new(&project.projector);
    for (i, (object, local)) in DRAGS.into_iter().enumerate() {
        // Ruka i míra krabice se pletou asi o 3 px.
        let off = Vec2::from_angle(i as f32 * 2.3) * 3.0 / Vec2::new(960.0, 540.0);
        drag(&mut a, &mut project, &ids[object], local, off);
    }
    let off =
        Vec3::from_array(project.projector.position).distance(Vec3::from_array(real().position));
    assert!(off < 0.5, "{:?}", project.projector);
    // Skutečný projektor má součet čtverců 7 × 3²; nalezené minimum nesmí
    // být horší, jinak hledání uvázlo.
    let errors = a.errors(&project);
    let sum: f32 = errors.iter().map(|e| e * e).sum();
    assert!(sum < 66.0, "{errors:?} {:?}", project.projector);
}

#[test]
fn undo_and_sliders_move_the_points_with_the_picture() {
    let mut project = start();
    let id = project.objects[0].id.clone();
    let mut a = Alignment::new(&project.projector);
    let before = project.projector.clone();
    a.pick(&project, &id, Vec3::splat(0.5));
    let target = a.points[0].target;
    a.nudge(&mut project, Vec2::new(0.1, 0.05));
    assert_ne!(project.projector, before);
    a.follow(&project);
    assert_ne!(a.points[0].target, target, "vlastní změna bod nevrací");
    project.projector = before;
    a.follow(&project);
    assert!(a.points[0].target.distance(target) < 1e-5);
    // Opakované vybrání téhož rohu nepřidá druhý bod.
    a.pick(&project, &id, Vec3::splat(0.5));
    assert_eq!(a.points.len(), 1);
    a.remove_selected();
    assert!(a.points.is_empty() && a.selected.is_none());
}

#[test]
fn a_ray_through_the_picture_hits_the_projected_point() {
    let p = Vec3::new(0.3, 1.2, 0.5);
    let ray = projector_ray(&real(), project_point(&real(), p).unwrap());
    let along = (p - ray.origin).dot(ray.direction);
    assert!((ray.origin + ray.direction * along).distance(p) < 1e-3);
}

#[test]
fn lens_shift_is_saved_and_needs_version_13() {
    let mut project = start();
    let plain = project.to_json().unwrap();
    assert!(!plain.contains("lens_shift"));
    let old = plain.replace("\"version\": 13", "\"version\": 12");
    assert!(Project::from_json(&old).is_ok());

    project.projector.lens_shift = [0.0, 0.9];
    let text = project.to_json().unwrap();
    assert_eq!(Project::from_json(&text).unwrap(), project);
    let old = text.replace("\"version\": 13", "\"version\": 12");
    assert!(Project::from_json(&old).is_err());
    project.projector.lens_shift = [0.0, 9.0];
    assert!(project.to_json().is_err());
}
