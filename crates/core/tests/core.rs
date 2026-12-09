use std::path::{Path, PathBuf};

use glam::{Quat, Vec2, Vec3};
use tms_core::camera::{Fly, Orbit, WORK_FOV_Y_DEG, fly, look, ray_cube, view_ray};
use tms_core::math::{Pose, quat_from_deg};
use tms_core::timeline::{evaluate, evaluate_xform, insert};
use tms_core::{GroupDelta, Keyframe, Mode, Project, ProjectError, Session, Xform};

const TOP_RIGHT: &str = "cube-top-right";
const TOP_LEFT: &str = "cube-top-left";

fn key(time_s: f64, x: f32, yaw: f32) -> Keyframe {
    Keyframe {
        time_s,
        offset: Xform {
            position: [x, 0.0, 0.0],
            rotation_deg: [0.0, yaw, 0.0],
            scale: [1.0; 3],
        },
    }
}

fn close(a: Vec3, b: Vec3) -> bool {
    a.abs_diff_eq(b, 1e-4)
}

fn same_rotation(a: Quat, b: Quat) -> bool {
    a.dot(b).abs() > 1.0 - 1e-5
}

/// Dočasný adresář, který se po testu smaže.
struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("tms-test-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
    fn path(&self, file: &str) -> PathBuf {
        self.0.join(file)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn interpolates_between_keys() {
    let mut a = key(1.0, 0.0, 0.0);
    let mut b = key(3.0, 2.0, 90.0);
    a.offset.scale = [1.0; 3];
    b.offset.scale = [3.0; 3];
    let pose = evaluate(&[a, b], 2.0);
    assert!(close(pose.position, Vec3::new(1.0, 0.0, 0.0)));
    assert!(close(pose.scale, Vec3::splat(2.0)));
    assert!(same_rotation(
        pose.rotation,
        quat_from_deg([0.0, 45.0, 0.0])
    ));
}

#[test]
fn rotation_takes_the_shorter_way() {
    let keys = [key(0.0, 0.0, 170.0), key(2.0, 0.0, -170.0)];
    let pose = evaluate(&keys, 1.0);
    assert!(same_rotation(
        pose.rotation,
        quat_from_deg([0.0, 180.0, 0.0])
    ));
}

#[test]
fn holds_edge_poses_outside_keys() {
    let keys = [key(1.0, 1.0, 10.0), key(2.0, 5.0, 20.0)];
    assert_eq!(evaluate_xform(&keys, 0.0), keys[0].offset);
    assert_eq!(evaluate_xform(&keys, 1.0), keys[0].offset);
    assert_eq!(evaluate_xform(&keys, 2.0), keys[1].offset);
    assert_eq!(evaluate_xform(&keys, 100.0), keys[1].offset);
}

#[test]
fn object_without_keys_stays_at_base() {
    assert_eq!(evaluate(&[], 1.5), Pose::IDENTITY);
    let mut s = Session::default();
    s.set_mode(Mode::Animation);
    s.seek(2.0);
    for object in &s.project.objects {
        assert_eq!(s.displayed_pose(object), object.base.pose());
    }
}

#[test]
fn key_at_same_time_is_replaced() {
    let mut keys = Vec::new();
    assert!(!insert(&mut keys, 2.0, Xform::at(1.0, 0.0, 0.0)));
    assert!(!insert(&mut keys, 1.0, Xform::IDENTITY));
    assert!(insert(&mut keys, 2.0000004, Xform::at(7.0, 0.0, 0.0)));
    assert_eq!(keys.len(), 2);
    assert_eq!(keys[0].time_s, 1.0);
    assert_eq!(keys[1].offset, Xform::at(7.0, 0.0, 0.0));
}

#[test]
fn composes_base_and_animation() {
    let base = Xform {
        position: [1.0, 2.0, 3.0],
        rotation_deg: [0.0, 90.0, 0.0],
        scale: [2.0, 1.0, 1.0],
    };
    let offset = Xform {
        position: [1.0, 0.0, 0.0],
        rotation_deg: [30.0, 0.0, 0.0],
        scale: [0.5, 3.0, 1.0],
    };
    let result = Pose::compose(&base.pose(), &offset.pose());
    // Posun v osách scény, nezávisle na natočení základu.
    assert!(close(result.position, Vec3::new(2.0, 2.0, 3.0)));
    assert!(close(result.scale, Vec3::new(1.0, 3.0, 1.0)));
    let expected = quat_from_deg([0.0, 90.0, 0.0]) * quat_from_deg([30.0, 0.0, 0.0]);
    assert!(same_rotation(result.rotation, expected));
    // Neutrální póza základ nemění.
    let same = Pose::compose(&base.pose(), &Pose::IDENTITY);
    assert!(close(same.position, base.pose().position));
    assert!(same_rotation(same.rotation, base.pose().rotation));
}

/// Kroky 2–7 akceptačního scénáře nad stavem editoru (bez GUI).
#[test]
fn acceptance_scenario_without_gui() {
    let dir = TempDir::new("scenario");
    let factory = Project::default();
    let mut s = Session::default();

    // 2: posunout dozadu a pootočit horní pravou.
    s.select_only(TOP_RIGHT);
    let mut base = s.editable_values(TOP_RIGHT).unwrap();
    base.position[2] = -0.4;
    base.rotation_deg[1] = 20.0;
    s.set_values(TOP_RIGHT, base);
    for object in &s.project.objects {
        if object.id != TOP_RIGHT {
            assert_eq!(Some(object), factory.object(&object.id));
        }
    }

    // 3: klip 4 s a tři klíče.
    s.set_mode(Mode::Animation);
    s.set_duration(4.0).unwrap();
    assert_eq!(s.insert_key(), Some(false));
    s.seek(2.0);
    let moved = key(2.0, 1.0, 45.0).offset;
    s.set_values(TOP_RIGHT, moved);
    // Úprava už klíč zapsala, tlačítko ho jen nahradí.
    assert_eq!(s.insert_key(), Some(true));
    s.seek(4.0);
    assert_eq!(s.insert_key(), Some(false));
    s.set_values(TOP_RIGHT, Xform::IDENTITY);
    // Klíčování nepřepsalo rozmístění.
    assert_eq!(s.project.object(TOP_RIGHT).unwrap().base, base);
    assert_eq!(s.project.object(TOP_RIGHT).unwrap().keys.len(), 3);

    // 4: mezilehlá póza a smyčka bez skoku.
    let pose_at = |s: &Session| s.displayed_pose(s.project.object(TOP_RIGHT).unwrap());
    s.seek(1.0);
    let mid = pose_at(&s);
    assert!((mid.position.x - (base.position[0] + 0.5)).abs() < 1e-5);
    assert!(same_rotation(mid.rotation, quat_from_deg([0.0, 42.5, 0.0])));
    s.project.clip.looping = true;
    s.seek(3.99);
    let before_wrap = pose_at(&s);
    s.play();
    s.tick(0.02);
    assert!(s.is_playing());
    assert!((s.time() - 0.01).abs() < 1e-9);
    assert!((pose_at(&s).position - before_wrap.position).length() < 0.02);
    s.pause();

    // 6: vypnutý náhled = čisté rozmístění z kroku 2.
    s.seek(2.0);
    s.set_preview(false);
    assert_eq!(pose_at(&s), base.pose());

    // 7: uložit a otevřít.
    let path = dir.path("scena.tms.json");
    s.project.projector.position = [2.0, 2.5, 4.5];
    assert!(s.is_dirty());
    s.save_as(&path).unwrap();
    assert!(!s.is_dirty());
    let mut reopened = Session::default();
    reopened.open(&path).unwrap();
    assert_eq!(reopened.project, s.project);
    assert!(!reopened.is_dirty());
}

#[test]
fn failed_open_keeps_current_project() {
    let dir = TempDir::new("broken");
    let mut s = Session::default();
    s.project.objects[0].name = "Moje kostka".into();
    let before = s.project.clone();

    let good = Project::default().to_json().unwrap();
    let cases: &[(&str, String)] = &[
        ("neni-json", "{ tohle není json".into()),
        ("useknuty", good[..good.len() / 2].to_owned()),
        ("cizi-format", r#"{"format":"jine","version":1}"#.into()),
        (
            "nova-verze",
            good.replace("\"version\": 2", "\"version\": 99"),
        ),
        (
            "zaporna-delka",
            good.replace("\"duration_s\": 5.0", "\"duration_s\": -1.0"),
        ),
        (
            "duplicitni-id",
            good.replace("cube-top-left", "cube-top-right"),
        ),
        (
            "nezname-pole",
            good.replace("\"loop\"", "\"extra\": 1, \"loop\""),
        ),
    ];
    for (name, text) in cases {
        let path = dir.path(name);
        std::fs::write(&path, text).unwrap();
        let error = s.open(&path).expect_err(name);
        assert!(!error.to_string().is_empty());
        assert_eq!(s.project, before, "{name}");
    }
    assert!(matches!(
        s.open(Path::new("neexistuje.json")),
        Err(ProjectError::Io(_))
    ));
    assert_eq!(s.project, before);
}

#[test]
fn validation_rejects_bad_values() {
    let invalid = |change: fn(&mut Project)| {
        let mut p = Project::default();
        change(&mut p);
        assert!(p.validate().is_err());
        assert!(p.to_json().is_err());
    };
    invalid(|p| p.objects[0].base.scale = [0.0, 1.0, 1.0]);
    invalid(|p| p.objects[0].base.position[0] = f32::NAN);
    invalid(|p| p.projector.fov_y_deg = 180.0);
    invalid(|p| p.projector.resolution = [0, 720]);
    invalid(|p| p.objects.clear());
    invalid(|p| p.objects[0].keys = vec![key(9.0, 0.0, 0.0)]);
    invalid(|p| p.objects[0].keys = vec![key(2.0, 0.0, 0.0), key(1.0, 0.0, 0.0)]);
    invalid(|p| p.objects[0].keys = vec![key(1.0, 0.0, 0.0), key(1.0, 1.0, 0.0)]);
}

#[test]
fn shortening_clip_never_drops_keys() {
    let mut s = Session::default();
    s.set_mode(Mode::Animation);
    s.select_only(TOP_RIGHT);
    s.seek(4.5);
    s.insert_key().unwrap();
    let message = s.set_duration(4.0).unwrap_err();
    assert!(message.contains("4.5"));
    assert_eq!(s.project.clip.duration_s, 5.0);
    // Klíč v 4,5 s a automaticky doplněný klíč v 0 s.
    assert_eq!(s.project.object(TOP_RIGHT).unwrap().keys.len(), 2);
    s.set_duration(4.5).unwrap();
    assert!(s.set_duration(0.0).is_err());
    assert!(s.set_duration(f64::NAN).is_err());
}

#[test]
fn playback_without_loop_stops_at_end_and_delete_works() {
    let mut s = Session::default();
    s.set_mode(Mode::Animation);
    s.play();
    s.tick(100.0);
    assert!(!s.is_playing());
    assert_eq!(s.time(), 5.0);
    s.play();
    assert_eq!(s.time(), 0.0);
    s.pause();
    s.select_only(TOP_RIGHT);
    s.insert_key().unwrap();
    assert!(s.delete_key());
    assert!(!s.delete_key());
}

/// Hlášená chyba: nastavit čas, zvětšit kostku a přehrát.
#[test]
fn editing_in_animation_creates_keys_including_start() {
    let mut s = Session::default();
    s.select_only(TOP_RIGHT);
    s.set_mode(Mode::Animation);
    let base = s.project.object(TOP_RIGHT).unwrap().base;
    s.seek(5.0);
    let mut big = Xform::IDENTITY;
    big.scale = [2.0; 3];
    s.set_values(TOP_RIGHT, big);

    let object = s.project.object(TOP_RIGHT).unwrap();
    assert_eq!(object.base, base);
    let times: Vec<f64> = object.keys.iter().map(|k| k.time_s).collect();
    assert_eq!(times, [0.0, 5.0]);
    assert_eq!(object.keys[0].offset, Xform::IDENTITY);
    assert!(s.is_dirty());
    // Změna času úpravu nezahodí a mezi klíči se plynule zvětšuje.
    s.seek(2.5);
    let pose = s.displayed_pose(s.project.object(TOP_RIGHT).unwrap());
    assert!(close(pose.scale, Vec3::splat(1.5)));
}

#[test]
fn rounding_from_number_fields_does_not_create_keys() {
    let mut s = Session::default();
    s.select_only(TOP_RIGHT);
    s.set_mode(Mode::Animation);
    s.seek(2.0);
    let mut values = s.editable_values(TOP_RIGHT).unwrap();
    values.position[0] += 0.0004;
    s.set_values(TOP_RIGHT, values);
    assert!(s.project.object(TOP_RIGHT).unwrap().keys.is_empty());
    assert!(!s.is_dirty());
}

#[test]
fn projector_flies_like_a_game_character() {
    let mut p = Project::default().projector;
    p.position = [0.0, 1.0, 5.0];
    p.rotation_deg = [-20.0, 0.0, 0.0];
    let forward = Fly {
        forward: 1.0,
        ..Fly::default()
    };
    // Vpřed vodorovně k −Z, i když se kamera dívá dolů.
    fly(&mut p, forward, 1.0);
    assert!(close(
        Vec3::from_array(p.position),
        Vec3::new(0.0, 1.0, 3.0)
    ));
    // Doleva o 90° a vpřed míří k −X.
    let left = Fly {
        turn: 1.0,
        ..Fly::default()
    };
    fly(&mut p, left, 1.0);
    assert!((p.rotation_deg[1] - 90.0).abs() < 1e-4);
    fly(&mut p, forward, 0.5);
    assert!(close(
        Vec3::from_array(p.position),
        Vec3::new(-1.0, 1.0, 3.0)
    ));
    // Myš: doprava otáčí doprava, sklon je omezený.
    look(&mut p, Vec2::new(40.0, -10_000.0));
    assert!((p.rotation_deg[1] - 80.0).abs() < 1e-4);
    assert_eq!(p.rotation_deg[0], 89.0);
    // Bez vstupu se projekt nemění.
    let before = p.clone();
    fly(&mut p, Fly::default(), 1.0);
    look(&mut p, Vec2::ZERO);
    assert_eq!(p, before);
}

#[test]
fn picking_hits_the_cube_in_front() {
    let project = Project::default();
    let orbit = Orbit::default();
    // Paprsek středem pohledu mířený na horní pravou kostku.
    let target = project.object(TOP_RIGHT).unwrap().base.pose();
    let aimed = Orbit {
        target: target.position,
        ..orbit
    };
    let ray = view_ray(
        aimed.position(),
        aimed.rotation(),
        WORK_FOV_Y_DEG,
        1.5,
        Vec2::ZERO,
    );
    assert!(ray_cube(ray, &target).is_some());
    let miss = view_ray(
        aimed.position(),
        aimed.rotation(),
        WORK_FOV_Y_DEG,
        1.5,
        Vec2::new(0.99, 0.99),
    );
    assert!(ray_cube(miss, &target).is_none());
}

#[test]
fn example_project_is_valid_and_animates_one_cube() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/ukazka.tms.json");
    let project = Project::load(&path).unwrap();
    assert_eq!(project.objects.len(), 4);
    assert_eq!(
        project
            .objects
            .iter()
            .filter(|o| !o.keys.is_empty())
            .count(),
        1
    );
    // Uložení a načtení nemění význam dat.
    assert_eq!(
        Project::from_json(&project.to_json().unwrap()).unwrap(),
        project
    );
    assert!(Project::default().objects.iter().all(|o| o.keys.is_empty()));
}

fn two_selected() -> Session {
    let mut s = Session::default();
    s.set_selection([TOP_LEFT.into(), TOP_RIGHT.into()]);
    s
}

fn base_scale(s: &Session, id: &str) -> [f32; 3] {
    s.project.object(id).unwrap().base.scale
}

#[test]
fn group_size_changes_each_object_by_its_own_percent() {
    let mut s = two_selected();
    s.project.object_mut(TOP_LEFT).unwrap().base.scale = [0.5; 3];
    s.project.object_mut(TOP_RIGHT).unwrap().base.scale = [2.0, 1.0, 1.0];
    let others = s.project.objects[0].clone();
    let double = GroupDelta {
        size_percent: 100.0,
        ..GroupDelta::default()
    };
    s.set_group_delta(double);
    assert_eq!(base_scale(&s, TOP_LEFT), [1.0; 3]);
    assert_eq!(base_scale(&s, TOP_RIGHT), [4.0, 2.0, 2.0]);
    assert_eq!(s.project.objects[0], others);
    // Další hodnota se počítá z výchozího stavu, ne z už zvětšeného.
    s.set_group_delta(GroupDelta {
        size_percent: 50.0,
        ..double
    });
    assert_eq!(base_scale(&s, TOP_LEFT), [0.75; 3]);
    assert_eq!(s.group_delta().size_percent, 50.0);
    s.set_group_delta(GroupDelta::default());
    assert_eq!(base_scale(&s, TOP_LEFT), [0.5; 3]);
    assert_eq!(base_scale(&s, TOP_RIGHT), [2.0, 1.0, 1.0]);
}

#[test]
fn group_move_keeps_relative_positions_and_resets_after_other_changes() {
    let mut s = two_selected();
    s.set_group_delta(GroupDelta {
        position: [0.0, 0.0, -1.0],
        ..GroupDelta::default()
    });
    let position = |s: &Session, id: &str| s.project.object(id).unwrap().base.position;
    assert_eq!(position(&s, TOP_LEFT), [-0.52, 1.5, -1.0]);
    assert_eq!(position(&s, TOP_RIGHT), [0.52, 1.5, -1.0]);
    // Úprava jednoho objektu zvlášť ukončí rozpracovanou skupinovou úpravu.
    s.set_values(TOP_LEFT, Xform::at(3.0, 0.0, 0.0));
    assert_eq!(s.group_delta(), GroupDelta::default());
}

#[test]
fn group_edit_in_animation_keys_every_member() {
    let mut s = two_selected();
    s.set_mode(Mode::Animation);
    s.seek(4.0);
    s.set_group_delta(GroupDelta {
        size_percent: 100.0,
        ..GroupDelta::default()
    });
    for id in [TOP_LEFT, TOP_RIGHT] {
        let object = s.project.object(id).unwrap();
        assert_eq!(object.base.scale, [1.0; 3]);
        let keys: Vec<_> = object
            .keys
            .iter()
            .map(|k| (k.time_s, k.offset.scale))
            .collect();
        assert_eq!(keys, [(0.0, [1.0; 3]), (4.0, [2.0; 3])]);
    }
    assert_eq!(s.selection_key_times(), [0.0, 4.0]);
    s.seek(2.0);
    assert_eq!(s.group_delta(), GroupDelta::default());
    assert_eq!(s.insert_key(), Some(false));
    assert!(s.delete_key());
    assert_eq!(s.selection_key_times(), [0.0, 4.0]);
}

#[test]
fn groups_are_created_saved_and_validated() {
    let dir = TempDir::new("groups");
    let mut s = Session::default();
    s.select_only(TOP_LEFT);
    assert!(s.create_group().is_err());
    s.toggle_selected(TOP_RIGHT);
    assert_eq!(s.create_group().unwrap(), "Skupina 1");
    assert!(s.create_group().is_err());
    // Objekt je nejvýše v jedné skupině.
    s.set_selection([TOP_RIGHT.into(), "cube-bottom-right".into()]);
    s.create_group().unwrap();
    assert_eq!(s.project.groups[0].members, [TOP_LEFT]);
    assert_eq!(s.project.groups[1].members.len(), 2);

    let path = dir.path("skupiny.tms.json");
    s.save_as(&path).unwrap();
    let mut reopened = Session::default();
    reopened.open(&path).unwrap();
    assert_eq!(reopened.project, s.project);
    let id = reopened.project.groups[1].id.clone();
    reopened.select_group(&id);
    assert_eq!(reopened.selection().len(), 2);
    assert_eq!(reopened.selected_group().unwrap().id, id);
    reopened.remove_group(&id);
    assert_eq!(reopened.project.objects.len(), 4);

    let mut bad = s.project.clone();
    bad.groups[0].members = vec!["neexistuje".into()];
    assert!(bad.validate().is_err());
    let mut twice = s.project.clone();
    twice.groups[0].members = vec![TOP_RIGHT.into()];
    assert!(twice.validate().is_err());
}

#[test]
fn version_1_files_still_open() {
    let mut value: serde_json::Value =
        serde_json::from_str(&Project::default().to_json().unwrap()).unwrap();
    value["version"] = 1.into();
    value.as_object_mut().unwrap().remove("groups");
    let project = Project::from_json(&value.to_string()).unwrap();
    assert_eq!(project, Project::default());
}
