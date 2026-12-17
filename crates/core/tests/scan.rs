//! Scan dílna bez GPU: syntetické fotky kvádru a figurky, rekonstrukce,
//! formát verze 11 a pravidla návrhu.

use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use image::{Rgba, RgbaImage};
use tms_core::project::{FORMAT_VERSION, Project, Shape};
use tms_core::scan::export::{glb, obj, read_glb, stl};
use tms_core::scan::pipeline::view_axes;
use tms_core::scan::segment::{MaskSettings, auto_mask};
use tms_core::scan::{MinAgree, PhotoImage, ScanDraft, ScanPreset, ScannedMesh, reconstruct};
use tms_core::{Session, Xform};

const BG: Rgba<u8> = Rgba([238, 236, 232, 255]);
const BODY: Rgba<u8> = Rgba([180, 60, 40, 255]);
/// Pixelů na metr v syntetických fotkách.
const PPM: f32 = 600.0;

/// Kvádr: střed (vůči středu objektu) a poloviční rozměry v metrech.
type Block = ([f32; 3], [f32; 3]);

const BOX: &[Block] = &[([0.0, 0.0, 0.0], [0.1, 0.15, 0.05])];
/// Tělo, hlava a nos dopředu (+Z), aby se poznalo zrcadlení.
const DOLL: &[Block] = &[
    ([0.0, -0.05, 0.0], [0.08, 0.1, 0.05]),
    ([0.0, 0.1, 0.0], [0.05, 0.05, 0.05]),
    ([0.0, 0.1, 0.07], [0.015, 0.015, 0.03]),
];

/// Pravoúhlá „fotka“ soustavy kvádrů z daného směru.
fn photo(blocks: &[Block], azimuth: f32, elevation: f32) -> Arc<PhotoImage> {
    let (_, right, up) = view_axes(azimuth, elevation);
    let size = 320;
    let mut image = RgbaImage::from_pixel(size, size, BG);
    for (centre, half) in blocks {
        // Obrys kvádru = konvexní obal promítnutých rohů.
        let corners: Vec<(f32, f32)> = (0..8)
            .map(|i| {
                let p: [f32; 3] = std::array::from_fn(|axis| {
                    let sign = if i >> axis & 1 == 1 { 1.0 } else { -1.0 };
                    centre[axis] + sign * half[axis]
                });
                let dot = |v: glam::Vec3| v.dot(glam::Vec3::from_array(p));
                (
                    size as f32 * 0.5 + dot(right) * PPM,
                    size as f32 * 0.5 - dot(up) * PPM,
                )
            })
            .collect();
        for (x, y, pixel) in image.enumerate_pixels_mut() {
            if inside_hull(&corners, x as f32, y as f32) {
                *pixel = BODY;
            }
        }
    }
    Arc::new(PhotoImage::new(image))
}

fn inside_hull(points: &[(f32, f32)], x: f32, y: f32) -> bool {
    // Bod leží v obalu, když ho žádná přímka neoddělí od všech rohů.
    (0..90).all(|i| {
        let (s, c) = (i as f32 * 4.0).to_radians().sin_cos();
        let reach = points
            .iter()
            .map(|(px, py)| px * c + py * s)
            .fold(f32::MIN, f32::max);
        x * c + y * s <= reach + 0.5
    })
}

fn draft(blocks: &[Block], presets: &[ScanPreset]) -> ScanDraft {
    let mut draft = ScanDraft::default();
    draft.settings.resolution = 64;
    draft.settings.real_height_cm = 30.0;
    for preset in presets {
        let i = draft.add_photo(*preset).unwrap();
        let (a, e) = preset.angles().unwrap();
        draft.photos[i].set_image(preset.label().into(), photo(blocks, a, e));
    }
    draft
}

fn build(draft: &ScanDraft) -> Result<ScannedMesh, String> {
    reconstruct(draft, &|_| {}, &AtomicBool::new(false))
}

fn finish(draft: &mut ScanDraft) {
    let snapshot = draft.clone();
    let result = build(&snapshot);
    draft.finish_build(&snapshot, result);
}

fn folder(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("tms-scan-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap();
    path
}

fn close(value: f32, wanted: f32, tolerance: f32) {
    assert!(
        (value - wanted).abs() <= tolerance,
        "{value} není {wanted} ± {tolerance}"
    );
}

#[test]
fn auto_mask_finds_the_object_and_fills_its_holes() {
    let mut image = RgbaImage::from_pixel(120, 100, BG);
    for y in 20..80 {
        for x in 30..90 {
            // Malá díra v barvě pozadí uvnitř předmětu.
            let hole = (55..60).contains(&x) && (45..50).contains(&y);
            image.put_pixel(x, y, if hole { BG } else { BODY });
        }
    }
    let mask = auto_mask(&image, &MaskSettings::default());
    assert!(mask.at(30, 20) && mask.at(89, 79) && mask.at(57, 47));
    assert!(!mask.at(5, 5) && !mask.at(95, 50));

    // Vzorek z předmětu prohodí, co se bere jako pozadí.
    let sampled = auto_mask(
        &image,
        &MaskSettings {
            bg_sample: Some((0.3, 0.3)),
            ..MaskSettings::default()
        },
    );
    assert!(
        !sampled
            .data
            .iter()
            .zip(mask.data.iter())
            .all(|(a, b)| a == b)
    );
}

#[test]
fn box_from_five_photos_has_its_real_dimensions() {
    let mesh = build(&draft(
        BOX,
        &[
            ScanPreset::Front,
            ScanPreset::Left,
            ScanPreset::Right,
            ScanPreset::Back,
            ScanPreset::Top,
        ],
    ))
    .unwrap();
    close(mesh.height_m, 0.30, 0.002);
    close(mesh.width_m, 0.20, 0.015);
    close(mesh.depth_m, 0.10, 0.015);
    assert!(!mesh.used_inflation);
    assert!(mesh.warnings.is_empty(), "{:?}", mesh.warnings);
    assert!(mesh.accuracy > 0.9);
    assert!(mesh.triangle_count() > 1000);
    // Spodek na podlaze.
    close(mesh.bounds().0[1], 0.0, 1e-4);
    // Barva z fotek, ne šedá výplň.
    let [r, g, _] = mesh.colors[0];
    assert!(r > g + 0.2);
}

#[test]
fn one_and_two_photos_work_with_warnings() {
    let one = build(&draft(DOLL, &[ScanPreset::Front])).unwrap();
    assert!(one.used_inflation);
    assert!(one.warnings.iter().any(|w| w.contains("Jen 1 fotka")));
    let two = build(&draft(DOLL, &[ScanPreset::Front, ScanPreset::Left])).unwrap();
    assert!(!two.used_inflation);
    assert!(two.accuracy > one.accuracy);
    close(two.depth_m, 0.15, 0.02);
}

#[test]
fn doll_keeps_its_nose_in_front_with_eight_photos() {
    let presets = ScanPreset::set(8);
    let mesh = build(&draft(DOLL, &presets)).unwrap();
    assert_eq!(mesh.view_count, 9);
    let (min, max) = mesh.bounds();
    // Nos míří do +Z, takže tělo není uprostřed hloubky.
    let nose: Vec<_> = mesh
        .positions
        .iter()
        .filter(|p| p[2] > max[2] - 0.01)
        .collect();
    assert!(!nose.is_empty());
    assert!(nose.iter().all(|p| p[1] > 0.2), "nos je v úrovni hlavy");
    assert!(max[2] - min[2] > 0.12);
}

#[test]
fn normals_point_out_of_the_surface() {
    let mesh = build(&draft(BOX, &ScanPreset::set(4))).unwrap();
    let outward = mesh
        .positions
        .iter()
        .zip(&mesh.normals)
        .filter(|(p, n)| p[0] * n[0] + (p[1] - 0.15) * n[1] + p[2] * n[2] > 0.0)
        .count();
    assert!(outward * 100 > mesh.vertex_count() * 97);
    // Uzavřený povrch: každá směrovaná hrana má protějšek.
    let edges: BTreeSet<(u32, u32)> = mesh
        .indices
        .chunks_exact(3)
        .flat_map(|t| [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])])
        .collect();
    assert_eq!(edges.len(), mesh.indices.len());
    assert!(edges.iter().all(|(a, b)| edges.contains(&(*b, *a))));
}

#[test]
fn a_curved_surface_has_no_voxel_steps() {
    // Kruh zepředu i z boku: povrch je průnik dvou válců o poloměru 10 cm.
    let radius = 0.1_f32;
    let mut scan = ScanDraft::default();
    scan.settings.resolution = 64;
    scan.settings.real_height_cm = 20.0;
    scan.settings.smoothing_iters = 0;
    let circle = |image: &mut RgbaImage| {
        for (x, y, pixel) in image.enumerate_pixels_mut() {
            if (x as f32 - 160.0).hypot(y as f32 - 160.0) <= radius * PPM {
                *pixel = BODY;
            }
        }
    };
    for preset in [ScanPreset::Front, ScanPreset::Left] {
        let mut image = RgbaImage::from_pixel(320, 320, BG);
        circle(&mut image);
        let i = scan.add_photo(preset).unwrap();
        scan.photos[i].set_image("kruh".into(), Arc::new(PhotoImage::new(image)));
    }
    let mesh = build(&scan).unwrap();
    let errors: Vec<f32> = mesh
        .positions
        .iter()
        .map(|[x, y, z]| {
            let y = y - radius;
            (x.hypot(y).max(z.hypot(y)) - radius).abs()
        })
        .collect();
    let mean = errors.iter().sum::<f32>() / errors.len() as f32;
    let worst = errors.iter().copied().fold(0.0, f32::max);
    // Voxel má 3,3 mm; kostičkový povrch se odchyloval o jeho velký zlomek.
    assert!(mean < 0.0008, "průměrná odchylka {mean} m");
    assert!(worst < 0.0025, "největší odchylka {worst} m");
}

#[test]
fn majority_forgives_one_bad_photo_and_all_does_not() {
    let mut scan = draft(BOX, &ScanPreset::set(5));
    // Jedna fotka je posunutá mimo.
    scan.photos[0].align.offset_x = 0.4;
    scan.settings.min_agree = MinAgree::All;
    let strict = build(&scan).unwrap();
    scan.settings.min_agree = MinAgree::Majority;
    let loose = build(&scan).unwrap();
    assert!(loose.width_m > strict.width_m + 0.03);
    assert_eq!(MinAgree::AllButOne.required(2), 2);
    assert_eq!(MinAgree::Majority.required(5), 3);
}

#[test]
fn oblique_views_and_given_sizes() {
    let around = ScanPreset::set(8);
    let cardinal = build(&draft(BOX, &ScanPreset::set(5))).unwrap();
    let oblique = build(&draft(BOX, &around)).unwrap();
    close(oblique.width_m, cardinal.width_m, 0.02);
    close(oblique.depth_m, cardinal.depth_m, 0.02);

    let mut scan = draft(BOX, &[ScanPreset::Front]);
    scan.settings.real_width_cm = Some(40.0);
    scan.settings.real_depth_cm = Some(12.0);
    let mesh = build(&scan).unwrap();
    close(mesh.width_m, 0.40, 0.002);
    close(mesh.depth_m, 0.12, 0.002);
}

#[test]
fn empty_mask_names_the_photo_and_keeps_the_last_preview() {
    let mut scan = draft(BOX, &ScanPreset::set(4));
    finish(&mut scan);
    assert!(scan.preview_is_current());
    let good = scan.last_mesh.clone().unwrap();

    let settings = scan.settings.clone();
    let photo = &mut scan.photos[1];
    photo.refresh_mask(&settings);
    photo.mask.as_mut().unwrap().fill(false);
    photo.mask_painted = true;
    assert!(!scan.preview_is_current());
    finish(&mut scan);
    assert!(scan.last_error.as_ref().unwrap().contains("Levý bok"));
    assert!(Arc::ptr_eq(&good, scan.last_mesh.as_ref().unwrap()));
}

#[test]
fn cancel_stops_the_build() {
    let scan = draft(BOX, &ScanPreset::set(4));
    let cancel = AtomicBool::new(true);
    assert!(reconstruct(&scan, &|_| {}, &cancel).is_err());
}

#[test]
fn exports_use_metres_centimetres_and_millimetres() {
    let mesh = build(&draft(BOX, &ScanPreset::set(4))).unwrap();
    let back = read_glb(&glb(&mesh, "Krabice")).unwrap();
    assert_eq!(back.positions, mesh.positions);
    assert_eq!(back.indices, mesh.indices);
    close(back.colors[0][0], mesh.colors[0][0], 0.001);

    let text = obj(&mesh, "Krabice");
    let top = text
        .lines()
        .filter_map(|l| l.strip_prefix("v "))
        .map(|l| l.split(' ').nth(1).unwrap().parse::<f32>().unwrap())
        .fold(f32::MIN, f32::max);
    close(top, 30.0, 0.2);

    let binary = stl(&mesh);
    assert_eq!(binary.len(), 84 + mesh.triangle_count() * 50);
    assert!(read_glb(b"nesmysl").is_err());
}

#[test]
fn apply_needs_a_current_preview_and_survives_save_and_open() {
    let dir = folder("save");
    let path = dir.join("scena.tms.json");
    let mut session = Session::default();
    let mut scan = draft(BOX, &ScanPreset::set(5));
    let before = session.project.clone();
    assert!(session.apply_scan(&mut scan).is_err());
    assert_eq!(session.project, before);

    finish(&mut scan);
    scan.settings.real_height_cm = 25.0;
    assert!(
        session.apply_scan(&mut scan).is_err(),
        "náhled je zastaralý"
    );
    finish(&mut scan);
    assert!(scan.is_unsaved());
    let id = session.apply_scan(&mut scan).unwrap();
    assert!(!scan.is_unsaved());
    let object = session.project.object(&id).unwrap().clone();
    assert_eq!(object.shape, Shape::Mesh);
    assert_eq!(object.base.scale, Xform::at(0.0, 0.0, 0.0).scale);
    assert!(object.material.is_none() && object.base.position[1] == 0.0);

    session.save_as(&path).unwrap();
    let asset = session.project.meshes[0].clone();
    assert!(dir.join(&asset.glb_path).is_file());
    let mut reopened = Session::default();
    reopened.open(&path).unwrap();
    assert_eq!(reopened.project, session.project);
    assert_eq!(
        reopened.mesh_data(&asset.id).unwrap().positions,
        session.mesh_data(&asset.id).unwrap().positions
    );

    // „Uložit jako“ jinam vezme model s sebou.
    let other = folder("save-as");
    reopened.save_as(&other.join("kopie.tms.json")).unwrap();
    assert!(other.join(&asset.glb_path).is_file());

    // Chybějící soubor projekt neotevře a aktivní zůstane.
    fs::remove_file(dir.join(&asset.glb_path)).unwrap();
    let mut untouched = Session::default();
    assert!(untouched.open(&path).is_err());
    assert_eq!(untouched.project, Project::default());
    let _ = fs::remove_dir_all(dir);
    let _ = fs::remove_dir_all(other);
}

#[test]
fn replacing_a_mesh_everywhere_or_only_here() {
    let mut session = Session::default();
    let mut scan = draft(BOX, &ScanPreset::set(4));
    finish(&mut scan);
    let first = session.apply_scan(&mut scan).unwrap();
    session.duplicate_selection().unwrap();
    assert_eq!(session.mesh_users(&first), 2);
    let old = session.project.object(&first).unwrap().mesh.clone();

    session.replace_mesh(&mut scan, &first, false).unwrap();
    assert_eq!(session.mesh_users(&first), 1);
    assert_ne!(session.project.object(&first).unwrap().mesh, old);
    assert_eq!(session.project.meshes[1].name, "Sken 2");

    let second = session.project.objects.last().unwrap().id.clone();
    session.replace_mesh(&mut scan, &second, true).unwrap();
    assert_ne!(session.project.object(&second).unwrap().mesh, old);
}

#[test]
fn format_11_rules_for_meshes() {
    let mut session = Session::default();
    let mut scan = draft(BOX, &ScanPreset::set(4));
    finish(&mut scan);
    session.save_model(&scan).unwrap();
    assert_eq!(session.project.objects.len(), 4, "model scénu nemění");
    session.apply_scan(&mut scan).unwrap();
    assert_eq!(FORMAT_VERSION, 11);
    let good = session.project.to_json().unwrap();
    assert!(Project::from_json(&good).is_ok());

    let rejects = |change: &dyn Fn(&mut Project)| {
        let mut project = session.project.clone();
        change(&mut project);
        assert!(project.validate().is_err());
    };
    rejects(&|p| {
        let object = p.objects.last_mut().unwrap();
        object
            .face_materials
            .insert(tms_core::Face::ALL[0], "x".into());
    });
    rejects(&|p| p.objects.last_mut().unwrap().mesh = None);
    rejects(&|p| p.meshes[1].id = p.meshes[0].id.clone());
    for bad in ["../mimo.glb", "C:/x.glb", "/x.glb", "meshes/x.obj"] {
        rejects(&|p| p.meshes[0].glb_path = bad.into());
    }
    // Starší verze modely neobsahují.
    let old = good.replace("\"version\": 11", "\"version\": 10");
    assert!(Project::from_json(&old).is_err());
}

#[test]
fn version_10_still_opens_without_meshes() {
    let text = Project::default()
        .to_json()
        .unwrap()
        .replace("\"version\": 11", "\"version\": 10");
    let project = Project::from_json(&text).unwrap();
    assert_eq!(project.version, 11);
    assert!(project.meshes.is_empty());
}
