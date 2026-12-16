//! Hraní po cílech na ukázce `show`: dvě kostky ve skupině „Horní kostky“,
//! třetí mimo, všechny se stejným základním materiálem a jedna s barevným bokem.

use std::path::{Path, PathBuf};

use tms_core::material::{SPEED, WIDTH};
use tms_core::shader::TEMPLATES;
use tms_core::{Effect, Face, Mode, Project, Session, Target, Xform};

fn example(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples")
        .join(name)
}

fn show() -> Session {
    let mut s = Session::default();
    s.open(&example("show.tms.json")).unwrap();
    s
}

fn group() -> Target {
    Target::Group("group-1".into())
}

fn surface(s: &Session, object: &str) -> String {
    s.project.object(object).unwrap().material.clone().unwrap()
}

fn effect(s: &Session, object: &str) -> Effect {
    s.project.material(&surface(s, object)).unwrap().effect
}

/// Stejně jako panel: nejdřív zajistit vlastní materiál cíle, pak měnit.
fn set_speed(s: &mut Session, target: &Target, value: f32) -> String {
    let id = s.isolate(target).unwrap();
    s.set_param(&id, SPEED, value);
    s.commit_history();
    id
}

#[test]
fn a_group_change_never_leaks_to_objects_sharing_the_material() {
    let mut s = show();
    assert!(!s.target_is_private(&group()));
    assert_eq!(s.target_material(&group()).as_deref(), Some("zaklad"));
    let outside = s.project.material("zaklad").unwrap().clone();
    let side = s.project.material("bok").unwrap().clone();

    let id = s.isolate(&group()).unwrap();
    s.set_effect(&id, Effect::Bubbles);
    s.set_param(&id, SPEED, 1.5);
    s.commit_history();

    assert_eq!(effect(&s, "cube-a"), Effect::Bubbles);
    assert_eq!(effect(&s, "cube-b"), Effect::Bubbles);
    assert_eq!(surface(&s, "cube-c"), "zaklad");
    assert_eq!(s.project.material("zaklad").unwrap(), &outside);
    assert_eq!(s.project.material("bok").unwrap(), &side);
    let b = s.project.object("cube-b").unwrap();
    assert_eq!(b.face_material(Face::Right), Some("bok"), "bok zůstává");
    assert_eq!(s.face_exceptions(&group()), ["Horní pravá: Pravý bok (+X)"]);

    // Další pohyby posuvníku už žádný materiál nevytvářejí.
    let count = s.project.materials.len();
    for i in 0..20 {
        assert_eq!(set_speed(&mut s, &group(), i as f32 * 0.1), id);
    }
    assert_eq!(s.project.materials.len(), count);
    assert!(s.project.validate().is_ok());
}

#[test]
fn an_object_is_isolated_from_its_own_group() {
    let mut s = show();
    let shared = set_speed(&mut s, &group(), 1.0);
    let one = set_speed(&mut s, &Target::Object("cube-a".into()), 2.0);
    assert_ne!(one, shared);
    assert_eq!(s.param(&shared, SPEED), 1.0);
    assert_eq!(surface(&s, "cube-b"), shared);
    // Skupina se pak sjednotí zpět na svou kopii.
    assert!(s.target_is_mixed(&group()));
    assert_eq!(set_speed(&mut s, &group(), 0.5), shared);
    assert_eq!(surface(&s, "cube-a"), shared);
}

#[test]
fn shared_material_is_edited_everywhere_on_purpose() {
    let mut s = show();
    let target = Target::Material("zaklad".into());
    assert_eq!(s.target_members(&target), ["cube-a", "cube-b", "cube-c"]);
    let count = s.project.materials.len();
    assert_eq!(set_speed(&mut s, &target, 2.5), "zaklad");
    assert_eq!(s.project.materials.len(), count);
}

#[test]
fn covering_faces_overrides_exceptions_only_inside_the_target() {
    let mut s = show();
    s.set_face_material("cube-c", Face::Top, Some("bok"));
    let id = s.cover_faces(&group()).unwrap();
    let b = s.project.object("cube-b").unwrap();
    assert_eq!(b.face_material(Face::Right), Some(id.as_str()));
    let c = s.project.object("cube-c").unwrap();
    assert_eq!(c.face_material(Face::Top), Some("bok"));
    assert!(s.face_exceptions(&group()).is_empty());
}

#[test]
fn positions_and_looks_change_only_on_explicit_save() {
    let mut s = show();
    // Pozice materiálu skupiny.
    let id = s.isolate(&group()).unwrap();
    s.save_preset(&id, 1);
    set_speed(&mut s, &group(), 2.0);
    assert!(s.preset_modified(&id), "pozice je aktivní, ale nepřepsaná");
    assert_eq!(s.recall_target_preset(&group(), 1), Ok(true));
    assert_eq!(s.param(&id, SPEED), 0.3);
    set_speed(&mut s, &group(), 2.0);
    s.save_preset(&id, 1);
    set_speed(&mut s, &group(), 0.1);
    s.recall_target_preset(&group(), 1).unwrap();
    assert_eq!(s.param(&id, SPEED), 2.0);
    assert_eq!(s.recall_target_preset(&group(), 7), Ok(false));

    // Vzhled celé sestavy.
    assert_eq!(s.capture_look(None), Ok(1));
    s.recall_look(1);
    set_speed(&mut s, &group(), 0.7);
    s.recall_look(1);
    assert_eq!(s.param(&id, SPEED), 2.0);
    set_speed(&mut s, &group(), 0.7);
    s.update_look(1);
    set_speed(&mut s, &group(), 1.1);
    s.recall_look(1);
    assert_eq!(s.param(&id, SPEED), 0.7);
    // Vzhled nepřepsal pozici materiálu.
    s.recall_target_preset(&group(), 1).unwrap();
    assert_eq!(s.param(&id, SPEED), 2.0);
}

#[test]
fn local_copy_is_reused_after_a_look_restores_the_shared_material() {
    let mut s = show();
    s.capture_look(None).unwrap();
    let id = set_speed(&mut s, &group(), 2.0);
    s.save_preset(&id, 3);
    let count = s.project.materials.len();
    for _ in 0..5 {
        s.recall_look(1);
        assert_eq!(surface(&s, "cube-a"), "zaklad");
        // Uložená pozice skupiny je dostupná i teď.
        assert!(s.target_presets(&group()).iter().any(|p| p.slot == 3));
        assert_eq!(set_speed(&mut s, &group(), 1.0), id);
    }
    assert_eq!(s.project.materials.len(), count);
    s.recall_look(1);
    s.recall_target_preset(&group(), 3).unwrap();
    assert_eq!(s.param(&id, SPEED), 2.0);
}

#[test]
fn target_changes_do_not_touch_time_keys_or_projection() {
    let mut s = show();
    s.set_mode(Mode::Animation);
    s.select_group("group-1");
    s.insert_key().unwrap();
    s.seek(2.0);
    s.set_values(
        "cube-a",
        Xform {
            position: [0.0; 3],
            rotation_deg: [0.0, 90.0, 0.0],
            scale: [1.5; 3],
        },
    );
    s.insert_key().unwrap();
    s.play();
    s.tick(0.5);
    let time = s.time();
    let objects: Vec<_> = s.project.objects.iter().map(|o| o.keys.clone()).collect();
    let projector = s.project.projector.clone();
    let selection = s.selection().to_vec();

    let id = s.isolate(&group()).unwrap();
    s.set_effect(&id, Effect::Circles);
    s.adopt_material(&group(), "bok").unwrap();
    s.cover_faces(&group()).unwrap();

    assert_eq!(s.time(), time);
    assert!(s.is_playing());
    let after: Vec<_> = s.project.objects.iter().map(|o| o.keys.clone()).collect();
    assert_eq!(after, objects);
    assert_eq!(s.project.projector, projector);
    assert_eq!(s.selection(), selection);
}

#[test]
fn projection_is_independent_of_the_scene_and_has_its_own_undo() {
    let mut s = show();
    let objects = s.project.objects.clone();
    s.project.projector.position = [1.0, 2.0, 3.0];
    s.project.projector.fov_y_deg = 20.0;
    s.commit_history();
    assert_eq!(s.project.objects, objects);
    let framed = s.project.projector.clone();
    assert!(s.undo_projector());
    assert_ne!(s.project.projector, framed);
    assert!(s.redo_projector());
    assert_eq!(s.project.projector, framed);

    // Úpravu objektu nebo materiálu odsud vrátit nejde.
    set_speed(&mut s, &group(), 2.0);
    let before = s.project.clone();
    assert!(!s.undo_projector());
    assert_eq!(s.project, before);
}

#[test]
fn a_shader_from_the_workshop_applies_to_the_group_only() {
    let mut s = show();
    let mut draft = s.open_draft("zaklad").unwrap();
    draft.use_template(0);
    draft.text = draft.text.replace("s.pos.y;", "s.pos.y + s.pos.x;");
    assert!(
        s.apply_draft_to(&mut draft, &group()).is_err(),
        "nevyzkoušeno"
    );
    assert_eq!(surface(&s, "cube-a"), "zaklad");
    assert!(draft.try_compile());
    s.apply_draft_to(&mut draft, &group()).unwrap();
    assert_eq!(effect(&s, "cube-a"), Effect::Custom);
    assert_eq!(effect(&s, "cube-b"), Effect::Custom);
    assert_eq!(effect(&s, "cube-c"), Effect::Stripes);
    let b = s.project.object("cube-b").unwrap();
    assert_eq!(b.face_material(Face::Right), Some("bok"));
    assert!(draft.try_compile());
    assert_eq!(TEMPLATES.len(), 15);
}

#[test]
fn a_whole_show_survives_saving_and_reopening() {
    let dir = std::env::temp_dir().join(format!("tms-show-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("show.tms.json");

    let mut s = show();
    s.set_mode(Mode::Animation);
    s.select_group("group-1");
    s.seek(1.0);
    s.set_values("cube-a", Xform::at(0.0, 0.2, 0.0));
    s.insert_key().unwrap();
    s.project.projector.fov_y_deg = 24.0;
    let mut draft = s.open_draft("zaklad").unwrap();
    s.apply_draft_to(&mut draft, &group()).unwrap();
    let id = surface(&s, "cube-a");
    s.set_param(&id, "width", 0.8);
    s.save_preset(&id, 2);
    s.capture_look(Some(4)).unwrap();
    s.save_as(&path).unwrap();

    let mut reopened = Session::default();
    reopened.open(&path).unwrap();
    assert_eq!(reopened.project, s.project);
    assert_eq!(reopened.param(&id, WIDTH), 0.8);
    assert_eq!(reopened.project.groups[0].name, "Horní kostky");
    assert_eq!(reopened.project.projector.fov_y_deg, 24.0);
    assert!(reopened.project.look(4).is_some());

    // Starší verze místní kopie neznají; starší ukázky se otevřou.
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(Project::from_json(&text.replace("\"version\": 10", "\"version\": 7")).is_err());
    for name in ["ukazka", "m2-pruhy", "m3-cue", "shaderova-dilna"] {
        let project = Project::load(&example(&format!("{name}.tms.json"))).unwrap();
        assert!(project.validate().is_ok(), "{name}");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_generated_name_follows_the_kind_and_a_custom_one_stays() {
    let mut s = show();
    let name = |s: &Session, id: &str| s.project.material(id).unwrap().name.clone();
    let id = s.add_material().unwrap();
    s.project.material_mut(&id).unwrap().name = "Pruhy 7".into();
    s.set_effect(&id, Effect::Circles);
    assert_eq!(name(&s, &id), "Kolečka 7");

    // Obsazené číslo se nahradí volným.
    let other = s.add_material().unwrap();
    s.project.material_mut(&other).unwrap().name = "Pruhy 7".into();
    s.set_effect(&other, Effect::Circles);
    assert_eq!(name(&s, &other), "Kolečka 2");

    // Vlastní název se nemění.
    s.set_effect("zaklad", Effect::Bubbles);
    assert_eq!(name(&s, "zaklad"), "Základ");

    // Pozice a vzhled mění druh, takže i název; vzhled tím „upravený“ není.
    s.save_preset(&id, 1);
    s.set_effect(&id, Effect::Stripes);
    s.save_preset(&id, 2);
    s.recall_preset(&id, 1);
    assert_eq!(name(&s, &id), "Kolečka 7");
    s.set_surface_material(None);
    s.set_face_material("cube-c", Face::Top, Some(&id));
    s.capture_look(Some(1)).unwrap();
    s.recall_preset(&id, 2);
    s.recall_look(1);
    assert_eq!(name(&s, &id), "Kolečka 7");
    assert!(!s.look_modified());
}

#[test]
fn undo_while_playing_returns_looks_but_never_the_scene() {
    let mut s = show();
    let names = |s: &Session| (effect(s, "cube-a"), effect(s, "cube-c"));
    let start = names(&s);
    s.rename_object("cube-c", "Pravá");
    s.commit_history();
    let id = s.isolate(&group()).unwrap();
    s.set_effect(&id, Effect::Lava);
    s.commit_history();
    assert_eq!(effect(&s, "cube-a"), Effect::Lava);

    assert!(s.undo_live());
    assert_eq!(names(&s), start);
    // Další krok je přejmenování objektu – to odsud vrátit nejde.
    assert!(!s.undo_live());
    assert_eq!(s.project.object("cube-c").unwrap().name, "Pravá");

    assert!(s.redo_live());
    assert_eq!(effect(&s, "cube-a"), Effect::Lava);
    assert!(!s.redo_live());
}

#[test]
fn built_in_shaders_match_their_parameters_and_bring_their_colors() {
    for effect in Effect::ALL {
        let Some(source) = effect.source() else {
            continue;
        };
        let compiled =
            tms_core::shader::compile(source).unwrap_or_else(|e| panic!("{}: {e}", effect.label()));
        let declared: Vec<_> = compiled
            .numbers
            .iter()
            .map(|p| (p.key.as_str(), p.min, p.max, p.default))
            .collect();
        let listed: Vec<_> = effect
            .params()
            .iter()
            .map(|p| (p.key, p.min, p.max, p.default))
            .collect();
        assert_eq!(declared, listed, "{}", effect.label());
        let theme = effect.theme().unwrap();
        let colors: Vec<_> = compiled
            .colors
            .iter()
            .map(|c| (c.key.as_str(), c.default))
            .collect();
        assert_eq!(colors, [("vzor", theme.0), ("pozadi", theme.1)]);
    }

    let mut s = show();
    let id = s.isolate(&group()).unwrap();
    s.set_effect(&id, Effect::Water);
    let material = s.project.material(&id).unwrap();
    assert_eq!(material.background, Effect::Water.theme().unwrap().1);
    let draft = s.open_draft(&id).unwrap();
    assert!(draft.text.contains("Voda"));
    let text = s.project.to_json().unwrap();
    assert!(Project::from_json(&text).is_ok());
    assert!(Project::from_json(&text.replace("\"version\": 10", "\"version\": 9")).is_err());
}
