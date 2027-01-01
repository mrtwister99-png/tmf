//! Rozbor hudby bez zvukovky: signály se spočítají a pošlou do rozboru
//! stejně, jako by přišly ze vstupu.

use std::f32::consts::TAU;

use tms_core::audio::{Analyzer, AudioState, Genre};

const RATE: f32 = 48_000.0;
/// Vzorků na jeden krok; 400 při 48 kHz je 120 kroků za sekundu.
const CHUNK: usize = 400;

/// Projede signál rozborem a vrátí stav po každém kroku.
fn run(seconds: f32, genre: Genre, signal: impl Fn(f32) -> f32) -> Vec<AudioState> {
    let mut analyzer = Analyzer::new(RATE);
    analyzer.set_genre(genre);
    let dt = f64::from(CHUNK as f32 / RATE);
    let mut states = Vec::new();
    let mut index = 0usize;
    while index as f32 / RATE < seconds {
        let block: Vec<f32> = (0..CHUNK)
            .map(|i| signal((index + i) as f32 / RATE))
            .collect();
        analyzer.push(&block);
        states.push(analyzer.step(dt));
        index += CHUNK;
    }
    states
}

fn tone(hz: f32, amplitude: f32) -> impl Fn(f32) -> f32 {
    move |t| (TAU * hz * t).sin() * amplitude
}

/// Kick: tón 60 Hz, který za pár setin doznívá.
fn kicks(period: f32) -> impl Fn(f32) -> f32 {
    move |t| {
        let since = t % period;
        (TAU * 60.0 * since).sin() * (-since / 0.05).exp() * 0.8
    }
}

#[test]
fn a_tone_lands_in_its_band() {
    let low = *run(2.0, Genre::Tekno, tone(100.0, 0.5)).last().unwrap();
    assert!(low.bass > 0.9, "{low:?}");
    // Hranice pásem je u basů jen pár košíků daleko, takže trocha tónu
    // proteče i do středů; výšky mají být prázdné.
    assert!(low.mid < 0.4 && low.treb < 0.05, "{low:?}");

    let high = *run(2.0, Genre::Tekno, tone(6000.0, 0.5)).last().unwrap();
    assert!(high.treb > 0.9, "{high:?}");
    assert!(high.bass < 0.2, "{high:?}");
}

#[test]
fn silence_stays_at_zero() {
    let quiet = *run(2.0, Genre::Tekno, |_| 0.0).last().unwrap();
    assert_eq!(quiet, AudioState::default());
}

#[test]
fn quiet_and_loud_music_both_reach_the_top() {
    for amplitude in [0.05, 0.8] {
        let state = *run(3.0, Genre::Tekno, tone(90.0, amplitude))
            .last()
            .unwrap();
        assert!(state.bass > 0.85, "{amplitude}: {state:?}");
    }
}

#[test]
fn a_kick_train_finds_the_tempo() {
    // 150 BPM je beat po 0,4 s.
    let states = run(8.0, Genre::Tekno, kicks(0.4));
    let last = *states.last().unwrap();
    assert!((last.bpm - 150.0).abs() < 6.0, "{last:?}");
    // Náraz se někdy objeví naplno a jindy skoro zmizí.
    let top = states.iter().map(|s| s.kick).fold(0.0f32, f32::max);
    let bottom = states.iter().map(|s| s.kick).fold(1.0f32, f32::min);
    assert!(top > 0.8 && bottom < 0.2, "{top} {bottom}");
    // Fáze beatu projde celým rozsahem.
    let phase_top = states.iter().map(|s| s.beat).fold(0.0f32, f32::max);
    assert!(phase_top > 0.9, "{phase_top}");
    assert!(last.energy > 0.2, "{last:?}");
}

#[test]
fn a_slow_kick_folds_into_the_genre() {
    // 95 BPM (0,63 s) je pod frenchcore; odhad se má zdvojit na 190.
    let last = *run(8.0, Genre::Frenchcore, kicks(0.63)).last().unwrap();
    assert!((last.bpm - 190.0).abs() < 8.0, "{last:?}");
}

#[test]
fn the_demo_beats_on_the_set_tempo() {
    let mut analyzer = Analyzer::new(RATE);
    let dt = 1.0 / 120.0;
    let mut wraps = 0;
    let mut previous = 0.0;
    let mut top = 0.0f32;
    // 180 BPM jsou tři beaty za sekundu.
    for _ in 0..120 {
        let state = analyzer.demo(180.0, dt);
        if state.beat < previous {
            wraps += 1;
        }
        previous = state.beat;
        top = top.max(state.kick);
        assert!(state.bass >= 0.0 && state.bass <= 1.0);
    }
    assert_eq!(wraps, 3);
    assert!(top > 0.8, "{top}");
    assert_eq!(analyzer.state().bpm, 180.0);
}
