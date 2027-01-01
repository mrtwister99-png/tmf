use std::path::{Path, PathBuf};

use glam::{Quat, Vec2, Vec3};
use tms_core::align::project_point;
use tms_core::camera::{
    Fly, Orbit, WORK_FOV_Y_DEG, drag_point, fly, lift, look, ray_cube, ray_object, view_ray,
};
use tms_core::material::{DENSITY, SPEED, WIDTH};
use tms_core::math::{Pose, quat_from_deg};
use tms_core::timeline::{evaluate, evaluate_xform, insert};
use tms_core::{
    Effect, Face, GroupDelta, Keyframe, Mapping, Mode, Project, ProjectError, Session, Shape, Xform,
};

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
fn rotation_follows_the_numbers_between_keys() {
    let halfway = |from: f32, to: f32| {
        let keys = [key(0.0, 0.0, from), key(2.0, 0.0, to)];
        (
            evaluate(&keys, 1.0).rotation,
            evaluate_xform(&keys, 1.0).rotation_deg[1],
        )
    };
    for (from, to, middle) in [
        (0.0, 360.0, 180.0),
        (180.0, 270.0, 225.0),
        (360.0, 450.0, 405.0),
        (90.0, -90.0, 0.0),
        (180.0, -180.0, 0.0),
    ] {
        let (rotation, degrees) = halfway(from, to);
        assert_eq!(degrees, middle, "{from} → {to}");
        assert!(same_rotation(rotation, quat_from_deg([0.0, middle, 0.0])));
    }
}

#[test]
fn older_files_keep_turning_the_way_they_did() {
    let mut s = Session::default();
    s.select_only(TOP_RIGHT);
    s.set_mode(Mode::Animation);
    for (time, yaw) in [(0.0, 170.0), (1.0, -170.0), (2.0, -80.0)] {
        s.seek(time);
        s.set_values(
            TOP_RIGHT,
            Xform {
                rotation_deg: [0.0, yaw, 0.0],
                ..Xform::IDENTITY
            },
        );
        s.insert_key().unwrap();
    }
    let old = s
        .project
        .to_json()
        .unwrap()
        .replace("\"version\": 13", "\"version\": 8");
    let yaws: Vec<f32> = Project::from_json(&old)
        .unwrap()
        .object(TOP_RIGHT)
        .unwrap()
        .keys
        .iter()
        .map(|k| k.offset.rotation_deg[1])
        .collect();
    // Dřív šlo z 170° na −170° o 20° dopředu; čísla to teď říkají přímo.
    assert_eq!(yaws, [170.0, 190.0, 280.0]);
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
    assert_eq!(s.insert_key(), Some(false));
    s.seek(4.0);
    s.set_values(TOP_RIGHT, Xform::IDENTITY);
    assert_eq!(s.insert_key(), Some(false));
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
            good.replace("\"version\": 13", "\"version\": 139"),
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
    assert_eq!(s.project.object(TOP_RIGHT).unwrap().keys.len(), 1);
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

/// Klíč nikdy nevznikne sám; úprava se ale změnou času neztratí.
#[test]
fn keys_are_created_only_on_request() {
    let mut s = Session::default();
    s.select_only(TOP_RIGHT);
    s.set_mode(Mode::Animation);
    let pose = |s: &Session| s.displayed_pose(s.project.object(TOP_RIGHT).unwrap());
    let mut big = Xform::IDENTITY;
    big.scale = [2.0; 3];
    s.set_values(TOP_RIGHT, big);
    assert!(s.project.object(TOP_RIGHT).unwrap().keys.is_empty());
    assert!(s.has_draft(TOP_RIGHT));
    assert!(!s.is_dirty());

    // Nejdřív póza, potom čas, potom klíč.
    s.seek(5.0);
    assert!(close(pose(&s).scale, Vec3::splat(2.0)));
    assert_eq!(s.insert_key(), Some(false));
    assert!(!s.has_drafts());
    let object = s.project.object(TOP_RIGHT).unwrap();
    assert_eq!(object.keys.len(), 1);
    assert_eq!(object.keys[0].time_s, 5.0);

    // Druhý klíč v nule a mezi nimi se plynule zvětšuje.
    s.seek(0.0);
    s.set_values(TOP_RIGHT, Xform::IDENTITY);
    s.insert_key().unwrap();
    s.seek(2.5);
    assert!(close(pose(&s).scale, Vec3::splat(1.5)));

    // Přehrávání ukazuje animaci, ne rozpracovanou pózu; ta zůstane.
    s.set_values(TOP_RIGHT, Xform::at(3.0, 0.0, 0.0));
    s.play();
    assert!(close(
        pose(&s).position,
        s.project.object(TOP_RIGHT).unwrap().base.pose().position
    ));
    s.pause();
    assert!(s.has_draft(TOP_RIGHT));
    s.discard_selection_drafts();
    assert!(!s.has_drafts());
}

#[test]
fn undo_first_discards_the_unkeyed_pose() {
    let mut s = Session::default();
    s.select_only(TOP_RIGHT);
    s.set_mode(Mode::Animation);
    s.insert_key().unwrap();
    s.commit_history();
    s.set_values(TOP_RIGHT, Xform::at(1.0, 0.0, 0.0));
    assert!(s.can_undo());
    assert!(s.undo());
    assert!(!s.has_drafts());
    assert_eq!(s.project.object(TOP_RIGHT).unwrap().keys.len(), 1);
    assert!(s.undo());
    assert!(s.project.object(TOP_RIGHT).unwrap().keys.is_empty());
}

#[test]
fn keys_can_be_moved_but_never_overwrite_another() {
    let mut s = Session::default();
    s.set_selection([TOP_LEFT.into(), TOP_RIGHT.into()]);
    s.set_mode(Mode::Animation);
    s.insert_key().unwrap();
    s.seek(2.0);
    s.set_values(TOP_RIGHT, Xform::at(1.0, 0.0, 0.0));
    s.insert_key().unwrap();

    assert_eq!(s.move_selection_keys(2.0, 3.5), Ok(2));
    assert_eq!(s.selection_key_times(), [0.0, 3.5]);
    let right = s.project.object(TOP_RIGHT).unwrap();
    assert_eq!(right.keys[1].offset, Xform::at(1.0, 0.0, 0.0));
    // Na obsazený čas to nejde a nic se nezmění.
    let before = s.project.clone();
    assert!(s.move_selection_keys(3.5, 0.0).is_err());
    assert_eq!(s.project, before);
    // Mimo klip se čas ořízne na jeho konec; pořadí klíčů zůstane platné.
    assert_eq!(s.move_selection_keys(0.0, 99.0), Ok(2));
    assert_eq!(s.selection_key_times(), [3.5, 5.0]);
    assert!(s.project.validate().is_ok());
    assert_eq!(s.move_selection_keys(1.0, 2.0), Ok(0));
}

#[test]
fn longer_clip_keeps_keys_and_allows_later_ones() {
    let mut s = Session::default();
    s.select_only(TOP_RIGHT);
    s.set_mode(Mode::Animation);
    s.seek(5.0);
    s.insert_key().unwrap();
    s.set_duration(20.0).unwrap();
    s.seek(18.0);
    assert_eq!(s.time(), 18.0);
    s.insert_key().unwrap();
    assert_eq!(s.selection_key_times(), [5.0, 18.0]);
}

#[test]
fn rounding_from_number_fields_is_not_an_edit() {
    let mut s = Session::default();
    s.select_only(TOP_RIGHT);
    s.set_mode(Mode::Animation);
    s.seek(2.0);
    let mut values = s.editable_values(TOP_RIGHT).unwrap();
    values.position[0] += 0.0004;
    s.set_values(TOP_RIGHT, values);
    assert!(!s.has_drafts());
    assert!(!s.is_dirty());
}

#[test]
fn projector_flies_like_a_game_character() {
    let mut p = Project::default().projector;
    p.position = [0.0, 1.0, 5.0];
    p.rotation_deg = [0.0, 0.0, 0.0];
    let forward = Fly {
        forward: 1.0,
        ..Fly::default()
    };
    fly(&mut p, forward, 1.0);
    assert!(close(
        Vec3::from_array(p.position),
        Vec3::new(0.0, 1.0, 3.0)
    ));
    // Pohled 30° vzhůru: vpřed zároveň stoupá, vzad klesá zpět.
    p.rotation_deg[0] = 30.0;
    fly(&mut p, forward, 1.0);
    assert!((p.position[1] - 2.0).abs() < 1e-4);
    assert!((p.position[2] - (3.0 - 3.0_f32.sqrt())).abs() < 1e-4);
    let back = Fly {
        forward: -1.0,
        ..Fly::default()
    };
    fly(&mut p, back, 1.0);
    assert!(close(
        Vec3::from_array(p.position),
        Vec3::new(0.0, 1.0, 3.0)
    ));
    // Kolečko myši mění jen výšku, nezávisle na pohledu.
    lift(&mut p, 0.5);
    lift(&mut p, -0.5);
    assert!(close(
        Vec3::from_array(p.position),
        Vec3::new(0.0, 1.0, 3.0)
    ));
    p.rotation_deg[0] = 0.0;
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
fn group_edit_in_animation_poses_every_member_without_keys() {
    let mut s = two_selected();
    s.set_mode(Mode::Animation);
    s.seek(4.0);
    s.set_group_delta(GroupDelta {
        size_percent: 100.0,
        ..GroupDelta::default()
    });
    for id in [TOP_LEFT, TOP_RIGHT] {
        assert!(s.has_draft(id));
        assert!(s.project.object(id).unwrap().keys.is_empty());
    }
    assert_eq!(s.insert_key(), Some(false));
    for id in [TOP_LEFT, TOP_RIGHT] {
        let object = s.project.object(id).unwrap();
        assert_eq!(object.base.scale, [1.0; 3]);
        let keys: Vec<_> = object
            .keys
            .iter()
            .map(|k| (k.time_s, k.offset.scale))
            .collect();
        assert_eq!(keys, [(4.0, [2.0; 3])]);
    }
    assert!(s.delete_key());
    assert!(s.selection_key_times().is_empty());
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
    value.as_object_mut().unwrap().remove("materials");
    let project = Project::from_json(&value.to_string()).unwrap();
    assert_eq!(project, Project::default());
}

/// Starší projekt s klíči dvou objektů a skupinou, jak ho ukládala verze 2.
fn version_2_json() -> String {
    let mut p = Project::default();
    p.objects[0].keys = vec![key(0.0, 0.0, 0.0), key(2.0, 1.0, 0.0)];
    p.objects[1].keys = vec![key(0.0, 0.0, 0.0), key(3.0, 0.0, 45.0)];
    p.groups.push(tms_core::Group {
        id: "group-1".into(),
        name: "Dvojice".into(),
        members: vec![p.objects[0].id.clone(), p.objects[1].id.clone()],
    });
    let mut value: serde_json::Value = serde_json::from_str(&p.to_json().unwrap()).unwrap();
    value["version"] = 2.into();
    value.as_object_mut().unwrap().remove("materials");
    value.to_string()
}

#[test]
fn version_2_opens_white_and_survives_saving_as_3() {
    let dir = TempDir::new("v2");
    let old = dir.path("stary.tms.json");
    let text = version_2_json();
    std::fs::write(&old, &text).unwrap();
    let mut s = Session::default();
    s.open(&old).unwrap();
    // Pouhé otevření soubor nemění a projekt nehlásí neuložené změny.
    assert_eq!(std::fs::read_to_string(&old).unwrap(), text);
    assert!(!s.is_dirty());
    assert!(s.project.materials.is_empty());
    assert!(s.project.objects.iter().all(|o| o.material.is_none()));
    assert_eq!(s.project.objects[0].keys.len(), 2);
    assert_eq!(s.project.objects[1].keys.len(), 2);
    assert_eq!(s.project.groups[0].members.len(), 2);

    // Přiřazení materiálů a ovládání nesmí sahat na klíče.
    let keys: Vec<_> = s.project.objects.iter().map(|o| o.keys.clone()).collect();
    s.set_mode(Mode::Animation);
    s.seek(1.0);
    s.select_group("group-1");
    let blue = s.add_material().unwrap();
    s.assign_material(&blue);
    s.project.material_mut(&blue).unwrap().mapping = Mapping::Object;
    let red = s.duplicate_material(&blue).unwrap();
    let first = s.project.objects[0].id.clone();
    s.set_face_material(&first, Face::Right, Some(&red));
    s.set_param(&blue, SPEED, 2.0);
    s.tick_effects(0.5);
    let after: Vec<_> = s.project.objects.iter().map(|o| o.keys.clone()).collect();
    assert_eq!(after, keys);

    let new = dir.path("novy.tms.json");
    s.save_as(&new).unwrap();
    let mut reopened = Session::default();
    reopened.open(&new).unwrap();
    assert_eq!(reopened.project, s.project);
    assert_eq!(reopened.project.version, 13);
    assert_eq!(
        reopened
            .project
            .material(&blue)
            .unwrap()
            .default_value(SPEED),
        2.0
    );
    // Fáze se neukládá.
    assert_eq!(reopened.phase(&blue), 0.0);
}

fn four_with_material() -> (Session, String) {
    let mut s = Session::default();
    let ids: Vec<String> = s.project.objects.iter().map(|o| o.id.clone()).collect();
    s.set_selection(ids);
    let id = s.add_material().unwrap();
    s.assign_material(&id);
    (s, id)
}

#[test]
fn material_assignment_and_face_override_priority() {
    let (mut s, shared) = four_with_material();
    assert!(
        s.project
            .objects
            .iter()
            .all(|o| o.material.as_deref() == Some(shared.as_str()))
    );
    assert_eq!(s.material_usage(&shared).len(), 4);

    let other = s.duplicate_material(&shared).unwrap();
    assert_ne!(other, shared);
    s.set_face_material(TOP_RIGHT, Face::Front, Some(&other));
    let object = s.project.object(TOP_RIGHT).unwrap();
    assert_eq!(object.face_material(Face::Front), Some(other.as_str()));
    assert_eq!(object.face_material(Face::Right), Some(shared.as_str()));
    s.set_face_material(TOP_RIGHT, Face::Front, None);
    let object = s.project.object(TOP_RIGHT).unwrap();
    assert_eq!(object.face_material(Face::Front), Some(shared.as_str()));

    // Bílý vzhled jen pro označené; smazání materiálu uklidí odkazy.
    s.set_face_material(TOP_LEFT, Face::Top, Some(&other));
    s.select_only(TOP_RIGHT);
    s.clear_materials();
    assert_eq!(
        s.project
            .object(TOP_RIGHT)
            .unwrap()
            .face_material(Face::Front),
        None
    );
    assert!(s.project.object(TOP_LEFT).unwrap().material.is_some());
    s.remove_material(&shared);
    s.remove_material(&other);
    assert!(s.project.validate().is_ok());
}

#[test]
fn invalid_material_data_is_rejected() {
    let dir = TempDir::new("bad-material");
    let (s, id) = four_with_material();
    let invalid = |change: &dyn Fn(&mut Project)| {
        let mut p = s.project.clone();
        change(&mut p);
        assert!(p.validate().is_err());
    };
    invalid(&|p| p.objects[0].material = Some("neexistuje".into()));
    invalid(&|p| {
        p.objects[0]
            .face_materials
            .insert(Face::Top, "neexistuje".into());
    });
    invalid(&|p| {
        p.materials[0].params.insert(SPEED.into(), -1.0);
    });
    invalid(&|p| {
        p.materials[0].params.insert(DENSITY.into(), f32::NAN);
    });
    invalid(&|p| {
        p.materials[0].params.remove(WIDTH);
    });
    invalid(&|p| {
        p.materials[0].params.insert("cizi".into(), 1.0);
    });
    invalid(&|p| p.materials[0].name = " ".into());
    invalid(&|p| {
        let copy = p.materials[0].clone();
        p.materials.push(copy);
    });

    // Vadný soubor nenahradí otevřenou scénu.
    let bad = dir.path("odkaz.json");
    let text = s.project.to_json().unwrap().replace(
        &format!("\"material\": \"{id}\""),
        "\"material\": \"neexistuje\"",
    );
    std::fs::write(&bad, text).unwrap();
    let mut open = Session::default();
    let error = open.open(&bad).unwrap_err().to_string();
    assert!(error.contains("neexistující materiál"), "{error}");
    assert_eq!(open.project, Project::default());
}

#[test]
fn a_slider_changes_the_scene_and_can_be_undone() {
    let dir = TempDir::new("slider");
    let (mut s, id) = four_with_material();
    let path = dir.path("slider.tms.json");
    s.save_as(&path).unwrap();
    let saved = s.param(&id, SPEED);
    s.set_param(&id, SPEED, 100.0);
    assert_eq!(s.param(&id, SPEED), 3.0, "mimo rozsah se ořízne");
    assert!(s.is_dirty());
    assert!(s.undo());
    assert_eq!(s.param(&id, SPEED), saved);
}

#[test]
fn changing_speed_never_jumps_the_phase() {
    let (mut s, id) = four_with_material();
    s.set_param(&id, SPEED, 0.5);
    s.tick_effects(0.5);
    assert!((s.phase(&id) - 0.25).abs() < 1e-9);
    // Zastavení: pruh zůstane, kde je.
    s.set_param(&id, SPEED, 0.0);
    assert!((s.phase(&id) - 0.25).abs() < 1e-9);
    s.tick_effects(10.0);
    assert!((s.phase(&id) - 0.25).abs() < 1e-9);
    // Rozběh ze stejného místa, i po dlouhé době.
    s.set_param(&id, SPEED, 2.0);
    assert!((s.phase(&id) - 0.25).abs() < 1e-9);
    s.tick_effects(0.01);
    assert!((s.phase(&id) - 0.27).abs() < 1e-9);
    // Přetáčení a pauza animační osy fázi neovlivní a efekt běží dál.
    s.set_mode(Mode::Animation);
    s.seek(3.0);
    s.rewind();
    assert!((s.phase(&id) - 0.27).abs() < 1e-9);
    assert!(!s.is_playing());
    s.tick_effects(0.1);
    assert!((s.phase(&id) - 0.47).abs() < 1e-9);
}

#[test]
fn examples_stay_compatible() {
    let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let old = Project::load(&examples.join("ukazka.tms.json")).unwrap();
    assert!(old.materials.is_empty());
    let demo = Project::load(&examples.join("m2-pruhy.tms.json")).unwrap();
    assert_eq!(demo.objects.len(), 4);
    assert_eq!(demo.materials.len(), 1);
    assert_eq!(demo.materials[0].mapping, Mapping::Assembly);
    assert!(
        demo.objects
            .iter()
            .all(|o| o.material.as_deref() == Some(demo.materials[0].id.as_str()))
    );
    assert_eq!(demo.projector, Project::default().projector);
}

#[test]
fn staying_in_animation_mode_keeps_playing() {
    let mut s = Session::default();
    s.set_mode(Mode::Animation);
    s.play();
    // Vstup do Monster módu znovu volí režim Animace.
    s.set_mode(Mode::Animation);
    s.set_preview(true);
    assert!(s.is_playing());
}

#[test]
fn undo_and_redo_restore_whole_steps() {
    let mut s = Session::default();
    let original = s.project.clone();
    assert!(!s.can_undo());
    assert!(!s.undo());
    s.select_only(TOP_RIGHT);
    // Tažení posuvníku: mnoho mezihodnot, jeden krok historie.
    for i in 1..=10 {
        let mut base = s.editable_values(TOP_RIGHT).unwrap();
        base.position[2] = -0.1 * i as f32;
        s.set_values(TOP_RIGHT, base);
    }
    s.commit_history();
    let moved = s.project.clone();
    s.add_object(Shape::Sphere).unwrap();
    s.commit_history();
    let with_sphere = s.project.clone();

    assert!(s.undo());
    assert_eq!(s.project, moved);
    // Smazaný objekt nezůstane ve výběru.
    assert!(s.selection().is_empty());
    assert!(s.undo());
    assert_eq!(s.project, original);
    assert!(!s.is_dirty());
    assert!(!s.undo());
    assert!(s.redo());
    assert!(s.redo());
    assert_eq!(s.project, with_sphere);
    assert!(!s.redo());

    // Nová změna po Zpět zahodí větev Znovu; nezapsaná změna jde také vrátit.
    s.undo();
    s.project.clip.looping = true;
    assert!(!s.can_redo());
    assert!(s.undo());
    assert_eq!(s.project, moved);
}

#[test]
fn objects_can_be_added_duplicated_renamed_and_removed() {
    let dir = TempDir::new("objects");
    let mut s = Session::default();
    s.add_object(Shape::Cube).unwrap();
    s.add_object(Shape::Sphere).unwrap();
    assert_eq!(s.project.objects.len(), 6);
    assert_eq!(s.project.objects[5].name, "Koule 1");
    assert!(s.project.objects[5].base.position[0] > s.project.objects[4].base.position[0]);
    let sphere = s.selection()[0].clone();
    let material = s.add_material().unwrap();
    s.assign_material(&material);
    // Koule nemá stěny.
    s.set_face_material(&sphere, Face::Front, Some(&material));
    assert!(s.project.object(&sphere).unwrap().face_materials.is_empty());
    s.rename_object(&sphere, "  Měsíc ");
    s.rename_object(&sphere, "   ");
    assert_eq!(s.project.object(&sphere).unwrap().name, "Měsíc");

    // Duplikace skupiny: stejné rozestupy, klíče, materiál a nová skupina.
    s.set_selection([TOP_LEFT.into(), TOP_RIGHT.into()]);
    s.create_group().unwrap();
    s.set_mode(Mode::Animation);
    s.seek(2.0);
    s.set_values(TOP_LEFT, Xform::at(0.0, 1.0, 0.0));
    s.insert_key().unwrap();
    assert_eq!(s.duplicate_selection().unwrap(), 2);
    let copies: Vec<_> = s.selected_objects().cloned().collect();
    let left = s.project.object(TOP_LEFT).unwrap();
    assert_eq!(copies[0].keys, left.keys);
    assert!(copies[0].base.position[0] > s.project.object(TOP_RIGHT).unwrap().base.position[0]);
    let spacing = copies[1].base.position[0] - copies[0].base.position[0];
    assert!((spacing - 1.04).abs() < 1e-5);
    assert_eq!(s.project.groups.len(), 2);
    assert_eq!(s.selected_group().unwrap().name, "Skupina 1 – kopie");

    // Uložení koule a načtení.
    let path = dir.path("koule.tms.json");
    s.save_as(&path).unwrap();
    assert_eq!(Project::load(&path).unwrap(), s.project);

    assert_eq!(s.remove_selection().unwrap(), 2);
    assert_eq!(s.project.groups.len(), 1);
    assert!(s.project.validate().is_ok());
    let all: Vec<String> = s.project.objects.iter().map(|o| o.id.clone()).collect();
    s.set_selection(all);
    assert!(s.remove_selection().is_err());
    assert_eq!(s.project.objects.len(), 6);
}

#[test]
fn spheres_need_version_4_and_have_no_faces() {
    let mut s = Session::default();
    s.add_object(Shape::Sphere).unwrap();
    let text = s.project.to_json().unwrap();
    let old = text.replace("\"version\": 13", "\"version\": 3");
    assert!(Project::from_json(&old).is_err());
    let mut bad = s.project.clone();
    let id = s.add_material().unwrap();
    bad.materials = s.project.materials.clone();
    bad.objects[4].face_materials.insert(Face::Top, id);
    assert!(bad.validate().is_err());
}

#[test]
fn picking_a_sphere_ignores_the_corners_of_its_box() {
    let pose = Xform::at(0.0, 0.0, 0.0).pose();
    let ray = |x: f32| view_ray(Vec3::new(x, x, 3.0), Quat::IDENTITY, 45.0, 1.0, Vec2::ZERO);
    assert!(ray_object(ray(0.0), Shape::Sphere, &pose).is_some());
    // Roh obálky: krychli zasáhne, kouli ne.
    assert!(ray_object(ray(0.45), Shape::Cube, &pose).is_some());
    assert!(ray_object(ray(0.45), Shape::Sphere, &pose).is_none());
}

#[test]
fn every_face_can_have_its_own_material_and_new_materials_differ() {
    let dir = TempDir::new("faces");
    let mut s = Session::default();
    s.select_only(TOP_RIGHT);
    let ids: Vec<String> = (0..6).map(|_| s.add_material().unwrap()).collect();
    let colors: std::collections::HashSet<_> = ids
        .iter()
        .map(|id| s.project.material(id).unwrap().color)
        .collect();
    assert_eq!(colors.len(), 6);

    for (face, id) in Face::ALL.into_iter().zip(&ids) {
        s.set_selection_face(face, Some(id));
    }
    let object = s.project.object(TOP_RIGHT).unwrap();
    for (face, id) in Face::ALL.into_iter().zip(&ids) {
        assert_eq!(object.face_material(face), Some(id.as_str()));
    }

    // Uložení a načtení zachová všech šest.
    let path = dir.path("steny.tms.json");
    s.save_as(&path).unwrap();
    let mut reopened = Session::default();
    reopened.open(&path).unwrap();
    assert_eq!(
        reopened
            .project
            .object(TOP_RIGHT)
            .unwrap()
            .face_materials
            .len(),
        6
    );

    // Celý povrch platí pro stěny bez přepsání; odebrání přepsání ho vrátí.
    s.set_surface_material(Some(&ids[0]));
    s.set_selection_face(Face::Top, None);
    let object = s.project.object(TOP_RIGHT).unwrap();
    assert_eq!(object.face_material(Face::Top), Some(ids[0].as_str()));
    assert_eq!(object.face_material(Face::Front), Some(ids[0].as_str()));
    s.set_surface_material(None);
    assert_eq!(s.project.object(TOP_RIGHT).unwrap().material, None);
    assert_eq!(s.project.object(TOP_RIGHT).unwrap().face_materials.len(), 5);
    // Neexistující materiál se ignoruje.
    s.set_surface_material(Some("neexistuje"));
    assert_eq!(s.project.object(TOP_RIGHT).unwrap().material, None);
}

#[test]
fn parameter_steps_stay_inside_their_ranges() {
    for def in tms_core::Effect::Stripes.params() {
        assert!(def.step > 0.0 && def.step < (def.max - def.min) / 2.0);
    }
}

/// Kostka s modrým povrchem a druhým materiálem na pravém boku.
fn cue_scene() -> (Session, String, String) {
    let mut s = Session::default();
    s.select_only(TOP_RIGHT);
    let blue = s.add_material().unwrap();
    s.set_surface_material(Some(&blue));
    let side = s.add_material().unwrap();
    s.set_selection_face(Face::Right, Some(&side));
    s.set_param(&side, WIDTH, 0.15);
    s.set_param(&side, SPEED, 0.2);
    (s, blue, side)
}

fn shown(s: &Session, face: Face) -> (String, [u8; 3], f32, f32) {
    let object = s.project.object(TOP_RIGHT).unwrap();
    let (id, look) = s.shown_face(object, face).unwrap();
    let width = s.param(&id, WIDTH);
    let speed = s.param(&id, SPEED);
    (id, look.color, width, speed)
}

#[test]
fn switching_1_2_1_restores_each_variant_of_the_same_material() {
    let dir = TempDir::new("cues");
    let (mut s, blue, side) = cue_scene();
    s.set_mode(Mode::Animation);
    s.insert_key().unwrap();
    s.seek(2.0);
    s.set_values(TOP_RIGHT, Xform::at(1.0, 0.0, 0.0));
    s.insert_key().unwrap();
    assert_eq!(s.capture_look(None), Ok(1));
    s.rename_look(1, "Klid");

    // Úprava téhož materiálu a zachycení do druhé pozice.
    s.set_param(&side, WIDTH, 0.8);
    s.set_param(&side, SPEED, 2.5);
    assert_eq!(s.capture_look(None), Ok(2));
    s.rename_look(2, "Náraz");
    // Zachycení druhé pozice nepřepsalo vzhled 1.
    let first = s.project.look(1).unwrap().material(&side).unwrap();
    assert_eq!(first.default_value(WIDTH), 0.15);

    s.save_as(&dir.path("cue.tms.json")).unwrap();
    let keys = s.project.objects[3].keys.clone();
    let projector = s.project.projector.clone();
    s.project.clip.looping = true;
    let clip = s.project.clip.clone();
    s.play();
    s.tick(0.5);
    let time = s.time();
    s.tick_effects(0.3);
    let phase = s.phase(&side);

    assert!(s.recall_look(1));
    assert_eq!(
        shown(&s, Face::Right),
        (
            side.clone(),
            s.project.look(1).unwrap().material(&side).unwrap().color,
            0.15,
            0.2
        )
    );
    assert_eq!(shown(&s, Face::Front).0, blue);
    assert!(s.recall_look(2));
    assert_eq!(shown(&s, Face::Right).2, 0.8);
    assert_eq!(shown(&s, Face::Right).3, 2.5);
    assert_eq!(shown(&s, Face::Front).0, blue);
    assert_eq!(s.active_look(), Some(2));
    assert!(s.recall_look(1));
    assert_eq!(shown(&s, Face::Right).2, 0.15);
    // Přepnutí nesahá na klip, klíče, čas, přehrávání, fázi ani kamery.
    assert_eq!(s.project.clip, clip);
    assert_eq!(s.project.objects[3].keys, keys);
    assert_eq!(s.project.projector, projector);
    assert_eq!(s.time(), time);
    assert!(s.is_playing());
    assert_eq!(s.phase(&side), phase);
    // Prázdná pozice nic nezmění.
    let before = s.project.clone();
    assert!(!s.recall_look(7));
    assert_eq!(s.project, before);
    assert_eq!(s.active_look(), Some(1));
}

/// Kostka se vzhledy 1 a 2, které se liší jen pravým bokem.
fn two_looks() -> (Session, String, String) {
    let (mut s, blue, side) = cue_scene();
    s.capture_look(None).unwrap();
    s.set_param(&side, WIDTH, 0.8);
    s.capture_look(None).unwrap();
    (s, blue, side)
}

#[test]
fn looks_change_only_on_explicit_update() {
    let (mut s, blue, side) = two_looks();
    let original = s.param(&blue, SPEED);
    s.recall_look(1);
    s.set_param(&blue, SPEED, 2.0);
    s.commit_history();
    assert!(s.look_modified());
    // Znovu vyvolat = uložená hodnota.
    s.recall_look(1);
    assert_eq!(s.param(&blue, SPEED), original);
    assert!(!s.look_modified());
    // Úpravu, kterou vyvolání přepsalo, jde vrátit.
    assert!(s.undo());
    assert_eq!(s.param(&blue, SPEED), 2.0);

    // Aktualizovat přepíše jen ten jeden vzhled.
    s.recall_look(1);
    s.set_param(&blue, SPEED, 1.5);
    s.set_selection_face(Face::Top, Some(&side));
    assert!(s.update_look(1));
    s.recall_look(2);
    assert_eq!(s.param(&blue, SPEED), original);
    s.recall_look(1);
    assert_eq!(s.param(&blue, SPEED), 1.5);
    assert_eq!(shown(&s, Face::Top).0, side);
    assert!(s.project.validate().is_ok());
}

#[test]
fn opening_marks_the_matching_look_and_switching_is_not_a_change() {
    let dir = TempDir::new("cue-open");
    let (mut s, _, _) = two_looks();
    s.recall_look(1);
    let path = dir.path("v.tms.json");
    s.save_as(&path).unwrap();
    let mut reopened = Session::default();
    reopened.open(&path).unwrap();
    assert_eq!(reopened.active_look(), Some(1));
    reopened.recall_look(2);
    assert!(!reopened.is_dirty(), "přepnutí není neuložená změna");
}

#[test]
fn looks_survive_restart_and_keep_their_numbers() {
    let dir = TempDir::new("cue-restart");
    let (mut s, _, side) = cue_scene();
    s.capture_look(None).unwrap();
    // Jiné přiřazení: přepsaný bok zmizí.
    s.set_selection_face(Face::Right, None);
    s.capture_look(None).unwrap();
    assert_eq!(s.capture_look(Some(3)), Ok(3));
    s.delete_look(2);
    assert!(s.project.look(2).is_none());
    assert_eq!(s.project.look(3).unwrap().slot, 3);
    assert_eq!(s.first_free_slot(), Some(2));

    let path = dir.path("v5.tms.json");
    s.save_as(&path).unwrap();
    let mut reopened = Session::default();
    reopened.open(&path).unwrap();
    assert_eq!(reopened.project, s.project);
    reopened.recall_look(1);
    assert_eq!(shown(&reopened, Face::Right).0, side);
    reopened.recall_look(3);
    assert_ne!(shown(&reopened, Face::Right).0, side);
    // Smazání materiálu ve scéně vzhled nepoškodí.
    reopened.remove_material(&side);
    reopened.recall_look(1);
    assert_eq!(shown(&reopened, Face::Right).2, 0.15);
    assert!(reopened.project.validate().is_ok());
    assert_ne!(reopened.add_material().unwrap(), side);

    // Smazaný objekt ze vzhledů zmizí.
    reopened.select_only(TOP_RIGHT);
    reopened.remove_selection().unwrap();
    assert!(reopened.project.validate().is_ok());
}

#[test]
fn older_projects_have_empty_slots_and_bad_looks_are_rejected() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/m2-pruhy.tms.json");
    let before = std::fs::read_to_string(&path).unwrap();
    let mut s = Session::default();
    s.open(&path).unwrap();
    assert!(s.project.looks.is_empty());
    assert!(!s.is_dirty());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), before);

    let (mut s, _, _) = cue_scene();
    s.capture_look(None).unwrap();
    let invalid = |change: &dyn Fn(&mut Project)| {
        let mut p = s.project.clone();
        change(&mut p);
        assert!(p.validate().is_err());
    };
    invalid(&|p| p.looks[0].slot = 0);
    invalid(&|p| p.looks[0].slot = 10);
    invalid(&|p| {
        let copy = p.looks[0].clone();
        p.looks.push(copy);
    });
    invalid(&|p| p.looks[0].materials.clear());
    invalid(&|p| p.looks[0].surfaces[0].object = "neexistuje".into());
    invalid(&|p| p.looks[0].name = " ".into());

    // Bez materiálu není co zachytit.
    let mut empty = Session::default();
    assert!(empty.capture_look(None).is_err());
}

#[test]
fn cue_example_has_two_different_looks_on_an_animated_cube() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/m3-cue.tms.json");
    let mut s = Session::default();
    s.open(&path).unwrap();
    assert_eq!(s.project.looks.len(), 2);
    assert!(s.project.objects[0].keys.len() >= 2);
    let object = s.project.objects[0].clone();
    let face = |s: &Session, f| {
        let (id, look) = s.shown_face(&object, f).unwrap();
        (look.color, s.param(&id, WIDTH), s.param(&id, SPEED))
    };
    s.recall_look(1);
    let (front, side) = (face(&s, Face::Front), face(&s, Face::Right));
    s.recall_look(2);
    assert_eq!(face(&s, Face::Front), front);
    let other = face(&s, Face::Right);
    assert!(other.1 > side.1 * 3.0 && other.2 > side.2 * 3.0);
}

/// Jeden materiál se třemi pozicemi: pruhy, bubliny, kolečka.
fn three_presets() -> (Session, String) {
    let (mut s, blue, _) = cue_scene();
    s.save_preset(&blue, 1);
    s.set_effect(&blue, Effect::Bubbles);
    s.project.material_mut(&blue).unwrap().color = [9, 8, 7];
    s.save_preset(&blue, 2);
    s.set_effect(&blue, Effect::Circles);
    s.save_preset(&blue, 3);
    (s, blue)
}

#[test]
fn every_material_keeps_nine_of_its_own_looks() {
    let dir = TempDir::new("presets");
    let (mut s, blue) = three_presets();
    let effect = |s: &Session| s.project.material(&blue).unwrap().effect;
    s.set_mode(Mode::Animation);
    s.play();
    s.tick(0.5);
    s.tick_effects(0.4);
    let (time, phase) = (s.time(), s.phase(&blue));
    for (slot, wanted) in [
        (1, Effect::Stripes),
        (2, Effect::Bubbles),
        (3, Effect::Circles),
        (1, Effect::Stripes),
    ] {
        assert!(s.recall_preset(&blue, slot));
        assert_eq!(effect(&s), wanted);
    }
    assert_eq!(s.time(), time);
    assert!(s.is_playing());
    assert_eq!(s.phase(&blue), phase);
    assert!(!s.recall_preset(&blue, 7));

    // Posuvník pozici nepřepíše, ani když je aktivní.
    let stored = s
        .project
        .material(&blue)
        .unwrap()
        .preset_at(1)
        .unwrap()
        .params[SPEED];
    s.set_param(&blue, SPEED, 2.0);
    s.commit_history();
    assert!(s.preset_modified(&blue));
    s.recall_preset(&blue, 1);
    assert_eq!(s.param(&blue, SPEED), stored);
    // Teprve výslovné Aktualizovat.
    s.set_param(&blue, SPEED, 2.0);
    s.save_preset(&blue, 1);
    s.recall_preset(&blue, 2);
    assert_eq!(
        s.param(&blue, SPEED),
        Effect::Bubbles.param(SPEED).unwrap().default
    );
    s.recall_preset(&blue, 1);
    assert_eq!(s.param(&blue, SPEED), 2.0);
    s.recall_preset(&blue, 2);
    assert_eq!(s.project.material(&blue).unwrap().color, [9, 8, 7]);

    // Uložení, otevření a stejné pozice.
    let path = dir.path("v6.tms.json");
    s.save_as(&path).unwrap();
    let mut reopened = Session::default();
    reopened.open(&path).unwrap();
    assert_eq!(reopened.project, s.project);
    assert_eq!(reopened.active_look(), None);
    assert!(reopened.recall_preset(&blue, 3));
    assert_eq!(
        reopened.project.material(&blue).unwrap().effect,
        Effect::Circles
    );
    assert!(!reopened.is_dirty(), "přepnutí není neuložená změna");

    // Smazání pozice nepřečísluje ostatní.
    reopened.delete_preset(&blue, 2);
    let material = reopened.project.material(&blue).unwrap();
    let slots: Vec<u8> = material.presets.iter().map(|p| p.slot).collect();
    assert_eq!(slots, [1, 3]);
    assert!(reopened.project.validate().is_ok());
}

#[test]
fn material_presets_and_scene_looks_do_not_overwrite_each_other() {
    let (mut s, blue) = three_presets();
    s.recall_preset(&blue, 1);
    s.capture_look(None).unwrap();
    s.recall_look(1);
    // Přepnutí pozice materiálu vzhled sestavy nezmění.
    s.recall_preset(&blue, 2);
    assert_eq!(s.active_look(), None);
    s.commit_history();
    assert_eq!(
        s.project.look(1).unwrap().material(&blue).unwrap().effect,
        Effect::Stripes
    );
    // Vyvolání vzhledu nepřepíše pozice materiálu.
    s.recall_look(1);
    let material = s.project.material(&blue).unwrap();
    assert_eq!(material.effect, Effect::Stripes);
    assert_eq!(material.preset, None);
    assert_eq!(material.preset_at(2).unwrap().effect, Effect::Bubbles);
    assert!(s.project.validate().is_ok());
}

#[test]
fn bad_presets_and_old_versions_are_rejected() {
    let (s, _) = three_presets();
    let invalid = |change: &dyn Fn(&mut Project)| {
        let mut p = s.project.clone();
        change(&mut p);
        assert!(p.validate().is_err());
    };
    invalid(&|p| p.materials[0].presets[0].slot = 10);
    invalid(&|p| p.materials[0].preset = Some(9));
    invalid(&|p| {
        p.materials[0].presets[1]
            .params
            .insert(DENSITY.into(), 100.0);
    });
    let text = s.project.to_json().unwrap();
    let old = text.replace("\"version\": 13", "\"version\": 5");
    assert!(Project::from_json(&old).is_err());
    for effect in Effect::ALL {
        for def in effect.params() {
            assert!((def.min..=def.max).contains(&def.default), "{effect:?}");
        }
    }
}

#[test]
fn solids_fit_a_unit_box_and_point_outwards() {
    use tms_core::primitive;
    for shape in [
        Shape::Cylinder,
        Shape::Cone,
        Shape::Pyramid,
        Shape::Pyramid3,
    ] {
        let mesh = primitive::mesh(shape).unwrap();
        let (min, max) = mesh.bounds();
        for axis in 0..3 {
            assert!((min[axis] + 0.5).abs() < 1e-3, "{shape:?} {min:?}");
            assert!((max[axis] - 0.5).abs() < 1e-3, "{shape:?} {max:?}");
        }
        // Objem z orientovaných trojúhelníků je kladný jen s normálami ven.
        let volume: f32 = mesh
            .indices
            .chunks_exact(3)
            .map(|t| {
                let [a, b, c] =
                    [t[0], t[1], t[2]].map(|i| glam::Vec3::from(mesh.positions[i as usize]));
                a.dot(b.cross(c)) / 6.0
            })
            .sum();
        let wanted = match shape {
            Shape::Cylinder => std::f32::consts::PI / 4.0,
            Shape::Cone => std::f32::consts::PI / 12.0,
            Shape::Pyramid => 1.0 / 3.0,
            _ => 1.0 / 6.0,
        };
        assert!((volume - wanted).abs() < 0.005, "{shape:?} {volume}");
        assert!(!primitive::outline(shape).is_empty());
    }
    assert!(primitive::mesh(Shape::Cube).is_none());
}

#[test]
fn solids_save_as_format_12() {
    let mut s = Session::default();
    for shape in [
        Shape::Cylinder,
        Shape::Cone,
        Shape::Pyramid,
        Shape::Pyramid3,
    ] {
        s.add_object(shape).unwrap();
    }
    let text = s.project.to_json().unwrap();
    assert_eq!(Project::from_json(&text).unwrap(), s.project);
    let old = text.replace("\"version\": 13", "\"version\": 11");
    assert!(Project::from_json(&old).is_err());
}

#[test]
fn solids_take_materials_on_their_own_faces() {
    use tms_core::{Face, primitive};
    let mut s = Session::default();
    let red = s.add_material().unwrap();
    for (shape, count) in [
        (Shape::Cylinder, 3),
        (Shape::Cone, 2),
        (Shape::Pyramid, 5),
        (Shape::Pyramid3, 4),
    ] {
        s.add_object(shape).unwrap();
        let id = s.project.objects.last().unwrap().id.clone();
        assert_eq!(shape.faces().len(), count);
        for face in Face::ALL {
            s.set_face_material(&id, face, Some(&red));
        }
        // Přijmou se jen stěny, které tvar má.
        let object = s.project.object(&id).unwrap();
        assert_eq!(object.face_materials.len(), count, "{shape:?}");
        assert!(s.project.validate().is_ok());
        // Každý vrchol nese číslo existující stěny a každá stěna tvaru je vidět.
        let (mesh, faces) = primitive::solid(shape).unwrap();
        assert_eq!(faces.len(), mesh.positions.len());
        for face in shape.faces() {
            assert!(
                faces.contains(&(face.shader_index() as u8)),
                "{shape:?} {face:?}"
            );
        }
        assert!(faces.iter().all(|f| {
            shape
                .faces()
                .iter()
                .any(|x| x.shader_index() == *f as usize)
        }));
    }
    // Koule a sken stěny nemají.
    s.add_object(Shape::Sphere).unwrap();
    let ball = s.project.objects.last().unwrap().id.clone();
    s.set_face_material(&ball, Face::Front, Some(&red));
    assert!(s.project.object(&ball).unwrap().face_materials.is_empty());
    // Stěna cizího tvaru neprojde kontrolou projektu.
    let last = s.project.objects.last_mut().unwrap();
    last.shape = Shape::Pyramid3;
    last.face_materials.insert(Face::Top, red);
    assert!(s.project.validate().is_err());
}

#[test]
fn work_camera_stands_where_the_projector_does() {
    let mut p = Project::default().projector;
    p.position = [1.5, 2.0, -3.0];
    // I s náklonem: ten pracovní kamera nepřebírá, směr pohledu je stejný.
    p.rotation_deg = [-20.0, 35.0, 10.0];
    let focus = Vec3::new(0.0, 1.0, 0.0);
    let orbit = Orbit::from_projector(&p, focus);
    assert!(close(orbit.position(), Vec3::from_array(p.position)));
    let view = quat_from_deg(p.rotation_deg) * Vec3::NEG_Z;
    assert!(close(orbit.rotation() * Vec3::NEG_Z, view));
    // Střed obletu leží na ose pohledu, co nejblíž scéně.
    let middle = orbit.position() + view * orbit.distance;
    assert!(close(orbit.target, middle));
    assert!(orbit.distance > 0.0);
    // Projektor mířící od scény pryč střed nehledá za zády.
    p.rotation_deg = [0.0, 180.0, 0.0];
    p.position = [0.0, 1.0, -5.0];
    assert!(Orbit::from_projector(&p, focus).distance > 0.0);
}

#[test]
fn dragging_a_corner_stretches_the_whole_shape() {
    let mut session = Session::default();
    // Pootočená a nestejně velká krabice: ukáže se práce s osami objektu.
    session.project.object_mut(TOP_RIGHT).unwrap().base = Xform {
        position: [1.0, 2.0, 0.5],
        rotation_deg: [0.0, 40.0, 0.0],
        scale: [1.0, 0.8, 1.2],
    };
    let at = |session: &Session, local: Vec3| {
        let object = session.project.object(TOP_RIGHT).unwrap();
        let pose = session.displayed_pose(object);
        pose.position + pose.rotation * (pose.scale * local)
    };
    let corner = Vec3::new(0.5, -0.5, 0.5);
    let far = at(&session, -corner);
    let held = at(&session, corner);
    let delta = Vec3::new(0.3, -0.2, 0.1);
    assert!(session.stretch_object(TOP_RIGHT, corner, delta));
    // Tažený roh je přesně tam, kam se táhlo, protější zůstal na místě.
    assert!(close(at(&session, corner), held + delta));
    assert!(close(at(&session, -corner), far));
    // Změnil se rozměr, ne jen poloha.
    let scale = session.project.object(TOP_RIGHT).unwrap().base.scale;
    assert!(
        scale
            .iter()
            .zip([1.0, 0.8, 1.2])
            .any(|(a, b)| (a - b).abs() > 0.01)
    );

    // Bod uprostřed osy (bok válce) tou osou nehýbe.
    let side = Vec3::new(0.5, -0.5, 0.0);
    session.stretch_object(TOP_RIGHT, side, Vec3::new(0.0, 0.0, 0.4));
    assert_eq!(
        session.project.object(TOP_RIGHT).unwrap().base.scale[2],
        scale[2]
    );
    // Bez posunu se nemění nic.
    assert!(!session.stretch_object(TOP_RIGHT, corner, Vec3::ZERO));

    // Tažení přes sebe tvar nepřevrátí ani nesmrskne na nulu.
    session.stretch_object(TOP_RIGHT, corner, Vec3::splat(-100.0));
    let scale = session.project.object(TOP_RIGHT).unwrap().base.scale;
    assert!(scale.iter().all(|s| *s > 0.0), "{scale:?}");
    assert!(session.project.validate().is_ok());
}

#[test]
fn dragging_in_the_picture_keeps_the_depth() {
    let p = Project::default().projector;
    let eye = Vec3::from_array(p.position);
    let forward = quat_from_deg(p.rotation_deg) * Vec3::NEG_Z;
    let world = Vec3::new(0.52, 1.5, 0.5);
    let place = project_point(&p, world).unwrap();
    // Na stejné místo v obraze bod nehýbe.
    assert!(close(drag_point(&p, world, place).unwrap(), world));
    let wanted = place + Vec2::new(0.1, 0.05);
    let moved = drag_point(&p, world, wanted).unwrap();
    // Bod leží ve stejné hloubce a promítne se tam, kam se táhl.
    let depth = |point: Vec3| (point - eye).dot(forward);
    assert!((depth(moved) - depth(world)).abs() < 1e-4);
    assert!(project_point(&p, moved).unwrap().abs_diff_eq(wanted, 1e-4));
    // Bod za projektorem se táhnout nedá.
    assert!(drag_point(&p, eye - forward, place).is_none());
}

#[test]
fn a_step_forward_survives_the_idle_commits() {
    let mut s = Session::default();
    s.select_only(TOP_RIGHT);
    let mut base = s.editable_values(TOP_RIGHT).unwrap();
    base.position[2] = -0.4;
    s.set_values(TOP_RIGHT, base);
    // Editor uzavírá krok historie každý snímek, kdy se nic nedrží.
    s.commit_history();
    let moved = s.project.clone();
    assert!(s.undo());
    s.commit_history();
    s.commit_history();
    assert!(s.can_redo(), "krok vpřed zmizel mezi snímky");
    assert!(s.redo());
    assert_eq!(s.project, moved);
}

#[test]
fn a_discarded_draft_comes_back_with_a_step_forward() {
    let mut s = Session::default();
    s.set_mode(Mode::Animation);
    s.select_only(TOP_RIGHT);
    let mut pose = s.editable_values(TOP_RIGHT).unwrap();
    pose.position[0] += 0.3;
    s.set_values(TOP_RIGHT, pose);
    assert!(s.has_draft(TOP_RIGHT));
    s.commit_history();
    assert!(s.undo());
    assert!(!s.has_draft(TOP_RIGHT));
    assert!(s.redo(), "zahozená póza se nevrátila");
    assert_eq!(s.editable_values(TOP_RIGHT), Some(pose));
}

#[test]
fn materials_can_be_sorted_into_groups() {
    let mut s = Session::default();
    let first = s.add_material().unwrap();
    let second = s.add_material().unwrap();
    let group = s.add_material_group().unwrap();
    s.set_material_group(&first, Some(&group));
    assert_eq!(s.materials_in_group(Some(&group)).len(), 1);
    assert!(s.materials_in_group(None).iter().any(|m| m.id == second));
    // Neznámá skupina se nepřijme.
    s.set_material_group(&second, Some("nic"));
    assert!(s.project.material(&second).unwrap().group.is_none());
    // Název se ořízne, prázdný se nepřijme.
    s.rename_material_group(&group, "  Stěny  ");
    s.rename_material_group(&group, " ");
    assert_eq!(s.project.material_group(&group).unwrap().name, "Stěny");
    assert!(s.project.validate().is_ok());
    // Zrušení přihrádky materiály nemaže, jen je vyndá ven.
    s.remove_material_group(&group);
    assert!(s.project.material(&first).unwrap().group.is_none());
    assert_eq!(s.materials_in_group(None).len(), 2);
    assert!(s.project.validate().is_ok());
}

#[test]
fn stretching_follows_the_pose_on_screen() {
    let mut s = Session::default();
    s.project.object_mut(TOP_RIGHT).unwrap().base = Xform {
        position: [1.0, 2.0, 0.0],
        rotation_deg: [0.0, 0.0, 0.0],
        scale: [1.0, 1.0, 1.0],
    };
    // Animace krabici zvětší a posune: náhled ukazuje jinou pózu než základ.
    let offset = Xform {
        position: [0.5, 0.0, 0.0],
        rotation_deg: [0.0; 3],
        scale: [2.0, 1.0, 1.0],
    };
    s.project.object_mut(TOP_RIGHT).unwrap().keys = vec![Keyframe {
        time_s: 0.0,
        offset,
    }];
    s.set_mode(Mode::Animation);
    assert!(s.preview());
    let at = |s: &Session, local: Vec3| {
        let object = s.project.object(TOP_RIGHT).unwrap();
        let pose = s.displayed_pose(object);
        pose.position + pose.rotation * (pose.scale * local)
    };
    let corner = Vec3::new(0.5, 0.5, 0.5);
    let held = at(&s, corner);
    let far = at(&s, -corner);
    // Táhne se za roh, který je vidět; zapisuje se do fyzického rozměru.
    assert!(s.stretch_object(TOP_RIGHT, corner, Vec3::new(0.4, 0.0, 0.0)));
    assert!(close(at(&s, corner), held + Vec3::new(0.4, 0.0, 0.0)));
    assert!(close(at(&s, -corner), far));
    // Zobrazený rozměr vzrostl o 0,4, fyzický o polovinu: animace ho násobí.
    let base = s.project.object(TOP_RIGHT).unwrap().base;
    assert!((base.scale[0] - 1.2).abs() < 1e-4, "{:?}", base.scale);
    assert!(s.project.validate().is_ok());
}

#[test]
fn every_example_opens() {
    let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let mut count = 0;
    for entry in std::fs::read_dir(&examples).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|e| e == "json") {
            let loaded = Project::load(&path);
            assert!(loaded.is_ok(), "{}: {:?}", path.display(), loaded.err());
            count += 1;
        }
    }
    assert!(count >= 8, "příklady chybí: {count}");
}
