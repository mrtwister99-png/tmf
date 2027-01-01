//! Shaderová dílna bez GPU: kontrola kódu, návrh, použití na materiál,
//! uložení a načtení.

use std::path::{Path, PathBuf};

use tms_core::shader::{self, TEMPLATES};
use tms_core::{Effect, Face, Project, Session};

fn example(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples")
        .join(name)
}

/// Ukázka dílny: čelo (celý povrch) s vestavěnými pruhy, pravý bok s vlastním
/// shaderem „Pásy“.
fn workshop() -> Session {
    let mut s = Session::default();
    s.open(&example("shaderova-dilna.tms.json")).unwrap();
    s
}

const SIDE: &str = "side";
const FRONT: &str = "front";
const HORIZONTAL: &str = "let pole = s.pos.y;";
const SLANTED: &str = "let pole = s.pos.y + s.pos.x - s.pos.z;";

fn side_source(s: &Session) -> String {
    let id = s.project.material(SIDE).unwrap().shader.clone().unwrap();
    s.project.shader(&id).unwrap().source.clone()
}

#[test]
fn templates_compile_and_errors_point_at_the_authors_line() {
    for (name, source) in TEMPLATES {
        let compiled = shader::compile(source).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert!(
            !compiled.numbers.is_empty() && !compiled.colors.is_empty(),
            "{name}"
        );
    }
    let good = TEMPLATES[0].1;
    let line_of =
        |source: &str, needle: &str| source.lines().position(|l| l.contains(needle)).unwrap() + 1;
    let broken = good.replace(HORIZONTAL, "let pole = s.pos.neni;");
    let error = shader::compile(&broken).unwrap_err();
    assert_eq!(error.line, Some(line_of(&broken, "s.pos.neni")), "{error}");

    let wrong_type = good.replace(HORIZONTAL, "let pole: f32 = s.pos;");
    let error = shader::compile(&wrong_type).unwrap_err();
    assert_eq!(
        error.line,
        Some(line_of(&wrong_type, "let pole: f32")),
        "{error}"
    );

    assert!(
        shader::compile("")
            .unwrap_err()
            .message
            .contains("fn shade")
    );
    for bad in [
        good.replace(HORIZONTAL, "loop {} let pole = 0.0;"),
        good.replace(HORIZONTAL, "while true {} let pole = 0.0;"),
        format!("@group(0) @binding(0) var<uniform> x: f32;\n{good}"),
        good.replace("0.1 1 0.3", "1 0.1 0.3"),
        good.replace("//! param rozestup", "//! param Rozestup"),
        good.replace("#ff4628", "červená"),
    ] {
        assert!(shader::compile(&bad).is_err(), "{bad}");
    }
    // Slovo v komentáři nevadí.
    assert!(shader::compile(&format!("// for loop while\n{good}")).is_ok());
}

#[test]
fn a_shader_file_loads_as_a_new_shader_even_with_an_error() {
    let s = workshop();
    let mut draft = s.open_draft(SIDE).unwrap();
    let (name, source) = TEMPLATES[1];
    let windows = format!("\u{feff}{}", source.replace('\n', "\r\n"));
    assert!(draft.use_file(name, &windows));
    assert_eq!(
        (draft.asset.as_deref(), draft.text.as_str()),
        (None, source)
    );
    assert!(draft.preview_is_current() && draft.is_changed());

    assert!(!draft.use_file("rozbity", "fn shade("));
    assert_eq!(draft.text, "fn shade(");
    assert_eq!(draft.compiled.source, source);
    assert!(draft.error.is_some());
}

#[test]
fn an_added_effect_joins_the_list_and_leaves_the_scene_alone() {
    let mut s = workshop();
    let materials = s.project.materials.clone();
    let before = s.project.shaders.len();
    let mut draft = s.open_draft(SIDE).unwrap();
    assert!(draft.use_file("Nový", TEMPLATES[1].1));
    assert_eq!(s.add_effect(&mut draft).unwrap(), "Nový");
    assert_eq!(s.project.shaders.len(), before + 1);
    assert_eq!(s.project.materials, materials);
    assert!(!draft.is_changed());
    assert!(s.add_effect(&mut draft).is_err());

    draft.text.push('\n');
    assert!(s.add_effect(&mut draft).is_err());
    assert!(draft.try_compile());
    assert_eq!(s.add_effect(&mut draft).unwrap(), "Nový 2");
    assert!(s.undo());
    assert_eq!(s.project.shaders.len(), before + 1);
}

const BARE: &str =
    "fn shade(s: Surface, p: Params) -> vec3<f32> {\n    return vec3<f32>(s.uv, 0.5);\n}\n";

#[test]
fn a_shader_without_controls_gets_sliders() {
    let speed_only = format!("//! param speed \"Rychlost\" 0 3 1\n{BARE}");
    for source in [BARE, speed_only.as_str()] {
        let out = shader::with_controls(source).unwrap();
        let (numbers, _) = shader::declarations(&out).unwrap();
        assert_eq!(numbers.len(), 8);
        assert!(numbers.iter().any(|p| p.key == "speed"));
        assert_eq!(shader::with_controls(&out), None);
    }
    for (name, source) in TEMPLATES {
        assert_eq!(shader::with_controls(source), None, "{name}");
    }
}

#[test]
fn an_old_project_gets_sliders_and_still_saves() {
    let mut s = workshop();
    let id = s.project.material(SIDE).unwrap().shader.clone().unwrap();
    let asset = s.project.shaders.iter_mut().find(|a| a.id == id).unwrap();
    asset.source = BARE.into();
    for material in &mut s.project.materials {
        if material.shader.as_deref() == Some(id.as_str()) {
            material.params.clear();
            material.colors.clear();
        }
    }
    s.project.add_controls();
    let side = s.project.material(SIDE).unwrap();
    assert_eq!(side.params.get("velikost"), Some(&1.0));
    assert!(Project::from_json(&s.project.to_json().unwrap()).is_ok());
}

#[test]
fn a_failed_compile_keeps_text_preview_and_scene() {
    let s = workshop();
    let scene = s.project.clone();
    let mut draft = s.open_draft(SIDE).unwrap();
    draft.make_copy();
    draft.text = draft.text.replace(HORIZONTAL, SLANTED);
    assert!(!draft.preview_is_current());
    assert!(draft.try_compile());
    let working = draft.compiled.clone();

    let broken = draft.text.replace(SLANTED, "let pole = chyba;");
    draft.text = broken.clone();
    assert!(!draft.try_compile());
    assert_eq!(draft.text, broken);
    assert_eq!(draft.compiled, working);
    assert!(draft.error.as_ref().unwrap().line.is_some());

    // Starší funkční verze se potichu nepoužije.
    let mut s = workshop();
    assert!(s.apply_draft(&mut draft, SIDE).is_err());
    assert_eq!(s.project, scene);
    draft.text = draft.text.replace("let pole = chyba;", HORIZONTAL);
    assert!(
        s.apply_draft(&mut draft, SIDE).is_err(),
        "nevyzkoušená oprava"
    );
    assert!(draft.try_compile() && draft.error.is_none());
    assert!(s.apply_draft(&mut draft, SIDE).is_ok());
}

#[test]
fn applying_changes_only_that_material_and_nothing_about_time() {
    let mut s = workshop();
    let front = s.project.material(FRONT).unwrap().clone();
    let old_source = side_source(&s);
    s.play();
    s.tick(1.0);
    let (time, playing) = (s.time(), s.is_playing());
    let (objects, clip, projector) = (
        s.project.objects.clone(),
        s.project.clip.clone(),
        s.project.projector.clone(),
    );

    let mut draft = s.open_draft(SIDE).unwrap();
    assert!(!draft.is_changed());
    draft.make_copy();
    draft.text = draft.text.replace(HORIZONTAL, SLANTED);
    assert!(draft.try_compile() && draft.is_changed());
    // Vyzkoušet scénu nemění.
    assert_eq!(side_source(&s), old_source);
    s.apply_draft(&mut draft, SIDE).unwrap();

    assert!(!draft.is_changed());
    assert!(side_source(&s).contains(SLANTED));
    assert_eq!(s.project.material(FRONT).unwrap(), &front);
    assert_eq!((s.time(), s.is_playing()), (time, playing));
    assert_eq!(s.project.objects, objects);
    assert_eq!(s.project.clip, clip);
    assert_eq!(s.project.projector, projector);
    assert!(s.project.validate().is_ok());
    assert!(s.undo());
    assert_eq!(side_source(&s), old_source);
}

#[test]
fn two_materials_with_one_shader_keep_their_own_values() {
    let mut s = workshop();
    let copy = s.duplicate_material(SIDE).unwrap();
    let shader = |s: &Session, id: &str| s.project.material(id).unwrap().shader.clone();
    assert_eq!(shader(&s, SIDE), shader(&s, &copy));

    s.set_param(&copy, "rozestup", 0.8);
    s.set_param(SIDE, "rozestup", 0.15);
    s.set_color(&copy, "pas", [1, 2, 3]);
    assert_eq!(s.param(SIDE, "rozestup"), 0.15);
    assert_eq!(s.param(&copy, "rozestup"), 0.8);
    assert_ne!(s.project.material(SIDE).unwrap().colors["pas"], [1, 2, 3]);
    // Mimo rozsah deklarovaný v kódu se hodnota ořízne.
    s.set_param(SIDE, "rozestup", 50.0);
    assert_eq!(s.param(SIDE, "rozestup"), 1.0);
    s.commit_history();

    // Úprava kódu jednoho z nich nezmění druhý.
    let other_source = side_source(&s);
    let mut draft = s.open_draft(&copy).unwrap();
    draft.text = draft.text.replace(HORIZONTAL, SLANTED);
    assert!(draft.try_compile());
    s.apply_draft(&mut draft, &copy).unwrap();
    assert_ne!(shader(&s, SIDE), shader(&s, &copy));
    assert_eq!(side_source(&s), other_source);
    // Další úprava už vlastní shader mění na místě.
    let own = shader(&s, &copy);
    draft.text = draft.text.replace(SLANTED, HORIZONTAL);
    assert!(draft.try_compile());
    s.apply_draft(&mut draft, &copy).unwrap();
    assert_eq!(shader(&s, &copy), own);
    assert_eq!(s.project.shaders.len(), 2);
}

#[test]
fn built_in_effect_gets_its_own_copy_and_stays_built_in_elsewhere() {
    let mut s = workshop();
    let mut draft = s.open_draft(FRONT).unwrap();
    assert!(draft.asset.is_none() && !draft.is_changed());
    let before = s.project.material(FRONT).unwrap().clone();
    assert_eq!(draft.colors["vzor"], before.color);
    assert_eq!(draft.values["density"], before.params["density"]);
    s.apply_draft(&mut draft, FRONT).unwrap();
    assert_eq!(s.project.material(FRONT).unwrap().effect, Effect::Custom);
    assert_eq!(s.project.shaders.len(), 2);
    s.set_effect(FRONT, Effect::Stripes);
    assert!(s.project.material(FRONT).unwrap().shader.is_none());
    assert!(s.project.validate().is_ok());
}

#[test]
fn a_shared_material_can_be_split_for_one_place() {
    let mut s = workshop();
    let id = s.project.objects[0].id.clone();
    s.set_face_material(&id, Face::Top, Some(SIDE));
    let places = s.material_places(SIDE);
    assert_eq!(places.len(), 2);
    let top = places.iter().find(|p| p.face == Some(Face::Top)).unwrap();
    let copy = s.split_material(SIDE, top).unwrap();
    assert_eq!(s.material_places(SIDE).len(), 1);
    assert_eq!(s.material_places(&copy).len(), 1);
}

#[test]
fn custom_shader_survives_saving_and_reopening() {
    let dir = std::env::temp_dir().join(format!("tms-shader-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("moje.tms.json");

    let mut s = workshop();
    let mut draft = s.open_draft(SIDE).unwrap();
    draft.make_copy();
    draft.text = draft.text.replace(HORIZONTAL, SLANTED);
    assert!(draft.try_compile());
    draft.values.insert("rozestup".into(), 0.55);
    s.apply_draft(&mut draft, SIDE).unwrap();
    s.save_preset(SIDE, 2);
    s.save_as(&path).unwrap();

    let mut reopened = Session::default();
    reopened.open(&path).unwrap();
    assert_eq!(reopened.project, s.project);
    assert_eq!(reopened.param(SIDE, "rozestup"), 0.55);
    let again = reopened.open_draft(SIDE).unwrap();
    assert_eq!(again.text, draft.text);
    assert_eq!(again.values["rozestup"], 0.55);
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("fn shade"));
    assert!(!text.contains(&*dir.to_string_lossy()));

    // Vadný shader v souboru: otevření se odmítne a projekt zůstane.
    let broken = text.replace("fn shade", "fn shode");
    std::fs::write(&path, &broken).unwrap();
    let before = reopened.project.clone();
    assert!(reopened.open(&path).is_err());
    assert_eq!(reopened.project, before);
    // Starší verze formátu vlastní shadery nezná.
    assert!(Project::from_json(&text.replace("\"version\": 13", "\"version\": 6")).is_err());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn custom_phase_follows_the_speed_parameter_without_jumps() {
    let mut s = workshop();
    s.set_param(SIDE, "speed", 1.0);
    s.tick_effects(0.5);
    let phase = s.phase(SIDE);
    assert!((phase - 0.5).abs() < 1e-6);
    s.set_param(SIDE, "speed", 0.0);
    s.tick_effects(0.5);
    assert_eq!(s.phase(SIDE), phase);
}

#[test]
fn more_shader_files_go_into_effects_at_once() {
    let mut s = workshop();
    let materials = s.project.materials.clone();
    let before = s.project.shaders.len();
    let (first, second) = (TEMPLATES[1].1, TEMPLATES[2].1);
    // Soubor z Windows (BOM a CRLF) i vadný kód v jedné dávce.
    let windows = format!("\u{feff}{}", second.replace('\n', "\r\n"));
    let broken = first.replace("fn shade(", "fn neni(");
    let files = [
        ("Jedna".to_owned(), first.to_owned()),
        ("Dva".to_owned(), windows),
        ("Vadný".to_owned(), broken),
        // Stejný kód podruhé už nepřibude, i pod jiným názvem.
        ("Jedna jinak".to_owned(), first.to_owned()),
    ];
    let (added, skipped) = s.import_shaders(&files);
    assert_eq!(added, ["Jedna", "Dva"]);
    assert_eq!(skipped.len(), 2, "{skipped:?}");
    assert!(skipped[0].starts_with("Vadný – "), "{skipped:?}");
    assert!(
        skipped[1].contains("už je v efektech „Jedna“"),
        "{skipped:?}"
    );
    assert_eq!(s.project.shaders.len(), before + 2);
    // Efekty přibyly, scéna se nezměnila a vrátí je jedno Zpět.
    assert_eq!(s.project.materials, materials);
    assert!(s.undo());
    assert_eq!(s.project.shaders.len(), before);
}

#[test]
fn a_shader_sees_the_music() {
    let source = "\
//! param x \"X\" 0 1 0.5
fn shade(s: Surface, p: Params) -> vec3<f32> {
    let hudba = s.level + s.bass + s.mid + s.treb + s.kick
        + s.beat + s.takt + s.flux + s.energie + s.bpm * 0.001;
    return vec3<f32>(hudba * p.x);
}
";
    let compiled = shader::compile(source).expect("shader, co sahá na hudbu, se má přeložit");
    assert!(compiled.module.contains("tms_data.audio"));
}
