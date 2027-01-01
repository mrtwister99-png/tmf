//! Živá jízda: nahrávání zásahů na cíl a jejich přehrávání ve smyčce.
//! Hraje se na ukázce `show` – dvě kostky ve skupině, třetí mimo.

use std::path::{Path, PathBuf};

use tms_core::material::{SPEED, WIDTH};
use tms_core::ride::Change;
use tms_core::{Effect, Project, Session, Target};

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

/// Zásah tak, jak ho dělá panel: nejdřív vlastní materiál cíle, pak změna
/// a zápis do nahrávky.
fn play(s: &mut Session, target: &Target, change: Change) {
    let id = s.isolate(target).unwrap();
    change.apply(s, &id);
    s.record_change(target, change);
}

fn speed(s: &Session, target: &Target) -> f32 {
    let id = s.target_material(target).unwrap();
    s.param(&id, SPEED)
}

#[test]
fn a_ride_records_what_you_do_and_plays_it_back() {
    let mut s = show();
    let target = group();
    s.start_ride(&target).unwrap();
    assert_eq!(s.recording(), Some(&target));
    play(
        &mut s,
        &target,
        Change::Number {
            key: SPEED.into(),
            value: 0.2,
        },
    );
    s.tick_rides(0.5);
    play(
        &mut s,
        &target,
        Change::Number {
            key: SPEED.into(),
            value: 1.8,
        },
    );
    s.tick_rides(0.5);
    play(
        &mut s,
        &target,
        Change::Effect {
            effect: Effect::Circles,
            shader: None,
        },
    );
    s.tick_rides(0.5);
    let length = s.stop_ride().unwrap();
    assert!((length - 1.5).abs() < 1e-6, "{length}");
    assert_eq!(s.recording(), None);
    // Po zastavení nahrávání se rovnou hraje.
    assert!(s.ride_playing(&target));
    let ride = s.ride(&target).unwrap();
    assert_eq!(ride.moves.len(), 3);
    assert_eq!(ride.moves[1].time_s, 0.5);

    // Smyčka dosadí hodnoty ve stejných časech.
    s.tick_rides(0.1);
    assert_eq!(speed(&s, &target), 0.2);
    s.tick_rides(0.5);
    assert_eq!(speed(&s, &target), 1.8);
    s.tick_rides(0.5);
    let id = s.target_material(&target).unwrap();
    assert_eq!(s.project.material(&id).unwrap().effect, Effect::Circles);
    // Konec smyčky vrátí běh na začátek.
    s.tick_rides(0.6);
    assert_eq!(speed(&s, &target), 0.2);
    assert!(s.ride_time(&target).is_some_and(|t| t < 0.5));
}

#[test]
fn stopping_a_ride_puts_the_target_back() {
    let mut s = show();
    let target = group();
    let before = s.isolate(&target).unwrap();
    s.set_param(&before, SPEED, 0.75);
    let original = s.project.material(&before).unwrap().clone();
    s.commit_history();

    s.start_ride(&target).unwrap();
    play(
        &mut s,
        &target,
        Change::Number {
            key: SPEED.into(),
            value: 2.5,
        },
    );
    s.tick_rides(0.4);
    s.stop_ride().unwrap();
    s.tick_rides(0.2);
    assert_eq!(speed(&s, &target), 2.5, "smyčka hraje");

    // Zastavení vrátí materiál do podoby před spuštěním smyčky.
    assert!(!s.play_ride(&target, false));
    assert_eq!(s.project.material(&before).unwrap(), &original);
    assert!(!s.ride_playing(&target));
    // Nahrávka zůstane a jde pustit znovu.
    assert!(s.play_ride(&target, true));
    s.tick_rides(0.2);
    assert_eq!(speed(&s, &target), 2.5);
}

#[test]
fn a_ride_does_not_fill_the_history() {
    let mut s = show();
    let target = group();
    s.start_ride(&target).unwrap();
    let steps = || -> usize { 0 };
    let _ = steps;
    for i in 0..30 {
        play(
            &mut s,
            &target,
            Change::Number {
                key: WIDTH.into(),
                value: 0.1 + i as f32 * 0.01,
            },
        );
        s.tick_rides(1.0 / 60.0);
        // Editor volá commit_history každý snímek, kdy se nic nedrží.
        s.commit_history();
    }
    s.stop_ride().unwrap();
    for _ in 0..30 {
        s.tick_rides(1.0 / 60.0);
        s.commit_history();
    }
    // Jeden krok Zpět vrátí celou jízdu, ne každý snímek zvlášť.
    s.play_ride(&target, false);
    s.commit_history();
    assert!(s.undo());
    assert!(s.project.rides.is_empty(), "jízda se vrátila jedním krokem");
    assert!(s.project.validate().is_ok());
}

#[test]
fn one_moment_keeps_only_the_last_value_of_a_slider() {
    let mut s = show();
    let target = group();
    s.start_ride(&target).unwrap();
    // Tah posuvníkem: mnoho hodnot v tomtéž okamžiku.
    for step in 0..20 {
        play(
            &mut s,
            &target,
            Change::Number {
                key: SPEED.into(),
                value: step as f32 * 0.1,
            },
        );
    }
    s.tick_rides(0.3);
    play(
        &mut s,
        &target,
        Change::Number {
            key: WIDTH.into(),
            value: 0.4,
        },
    );
    s.stop_ride().unwrap();
    let moves = &s.ride(&target).unwrap().moves;
    assert_eq!(moves.len(), 2, "{moves:?}");
    assert_eq!(
        moves[0].change,
        Change::Number {
            key: SPEED.into(),
            value: 1.9
        }
    );
}

#[test]
fn a_recorded_ride_survives_saving_and_reopening() {
    let dir = std::env::temp_dir().join(format!("tms-ride-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("jizda.tms.json");
    let mut s = show();
    let target = group();
    s.start_ride(&target).unwrap();
    play(
        &mut s,
        &target,
        Change::Number {
            key: SPEED.into(),
            value: 1.25,
        },
    );
    s.tick_rides(0.8);
    play(
        &mut s,
        &target,
        Change::Pattern {
            color: [10, 20, 30],
            background: [0, 0, 0],
        },
    );
    s.stop_ride().unwrap();
    s.play_ride(&target, false);
    let recorded = s.ride(&target).unwrap().clone();
    s.save_as(&path).unwrap();

    let reopened = Project::load(&path).unwrap();
    assert_eq!(reopened.rides, vec![recorded]);
    assert!(reopened.validate().is_ok());
    std::fs::remove_dir_all(&dir).ok();
}
