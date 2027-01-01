//! Rozbor hudby: z proudu vzorků udělá pár čísel 0 až 1, která dostane
//! shader ve struktuře `Surface`. Zvuk se tady nezachytává ani nekreslí,
//! takže jde celý rozbor zkoušet testy bez zvukovky.
//!
//! Postup: Hannovo okno → FFT → pásma → obálky a normalizace podle
//! klouzavého maxima → detekce kicku → tempo a fáze beatu. Normalizace je
//! důležitější než samotné FFT: bez ní by shader na tiché skladbě skoro
//! nereagoval a na hlasité byl pořád na maximu.

use std::collections::VecDeque;
use std::f32::consts::TAU;

/// Vzorků na jeden rozbor; při 48 kHz je to 43 ms zvuku.
pub const WINDOW: usize = 2048;
/// Nejkratší rozestup dvou kicků. Při 240 BPM trvá beat 0,25 s.
const REFRACTORY_S: f64 = 0.17;
/// Z kolika rozestupů se počítá tempo.
const INTERVALS: usize = 12;
/// Pod touto hlasitostí se pásmo bere jako ticho. Bez absolutní meze by
/// normalizace vytáhla na maximum i prosakování z vedlejších pásem.
const FLOOR: f32 = 0.004;

/// Co z hudby vidí shader. Vše 0 až 1, jen `bpm` je tempo.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct AudioState {
    /// Celková hlasitost.
    pub level: f32,
    /// 35 až 160 Hz: kick a sub.
    pub bass: f32,
    /// 160 Hz až 2,5 kHz: linka, perkuse, zkreslený kick.
    pub mid: f32,
    /// 2,5 až 12 kHz: hihaty a šum.
    pub treb: f32,
    /// Náraz při kicku: skočí na 1 a rychle spadne.
    pub kick: f32,
    /// Fáze beatu 0 až 1; běží plynule i mezi kicky.
    pub beat: f32,
    /// Fáze taktu (čtyři beaty) 0 až 1.
    pub bar: f32,
    /// Jak moc se zvuk právě mění.
    pub flux: f32,
    /// Pomalý průměr hlasitosti: pozná breakdown od dropu.
    pub energy: f32,
    /// Odhadnuté tempo.
    pub bpm: f32,
}

/// Žánr určuje rozsah tempa a rychlost doběhů. Bez rozsahu tracker
/// u frenchcore rád spadne na poloviční tempo a u minimalu na dvojnásobné.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Genre {
    Minimal,
    #[default]
    Tekno,
    Hardtek,
    Frenchcore,
}

impl Genre {
    pub const ALL: [Genre; 4] = [Self::Minimal, Self::Tekno, Self::Hardtek, Self::Frenchcore];

    pub fn label(self) -> &'static str {
        match self {
            Self::Minimal => "Minimal",
            Self::Tekno => "Tekno / acid",
            Self::Hardtek => "Hardtek",
            Self::Frenchcore => "Frenchcore",
        }
    }

    /// Rozsah tempa, do kterého se odhad složí půlením nebo zdvojením.
    pub fn bpm(self) -> (f32, f32) {
        match self {
            Self::Minimal => (120.0, 140.0),
            Self::Tekno => (145.0, 175.0),
            Self::Hardtek => (170.0, 205.0),
            Self::Frenchcore => (195.0, 230.0),
        }
    }

    /// Doběh obálek v sekundách. Čím rychlejší hudba, tím kratší.
    pub fn release(self) -> f32 {
        match self {
            Self::Minimal => 0.28,
            Self::Tekno => 0.20,
            Self::Hardtek => 0.14,
            Self::Frenchcore => 0.10,
        }
    }
}

/// Obálka s rychlým náběhem a pomalejším doběhem.
#[derive(Clone, Copy, Debug, Default)]
struct Envelope {
    value: f32,
}

impl Envelope {
    fn follow(&mut self, target: f32, dt: f32, attack: f32, release: f32) -> f32 {
        let time = if target > self.value { attack } else { release };
        // Podíl cesty, kterou hodnota za `dt` ujde; nezávisí na snímkování.
        let step = if time <= 1e-4 {
            1.0
        } else {
            1.0 - (-dt / time).exp()
        };
        self.value += (target - self.value) * step.clamp(0.0, 1.0);
        self.value
    }
}

/// Normalizace podle klouzavého maxima: výsledek je zhruba 0 až 1 bez
/// ohledu na to, jak nahlas se hraje.
#[derive(Clone, Copy, Debug)]
struct Norm {
    peak: f32,
}

impl Default for Norm {
    fn default() -> Self {
        Self { peak: FLOOR }
    }
}

impl Norm {
    fn apply(&mut self, value: f32, dt: f32) -> f32 {
        // Maximum klesá s poločasem kolem šesti sekund, aby se po hlasitém
        // místě vrátila citlivost.
        let decay = (-dt / 8.0).exp();
        self.peak = (self.peak * decay).max(value).max(FLOOR);
        (value / self.peak).clamp(0.0, 1.0)
    }
}

/// Rychlá Fourierova transformace na místě. `re` a `im` mají stejnou délku,
/// která je mocnina dvou, `twiddles` má polovinu té délky.
fn fft(re: &mut [f32], im: &mut [f32], twiddles: &[(f32, f32)]) {
    let n = re.len();
    debug_assert!(n.is_power_of_two() && im.len() == n && twiddles.len() == n / 2);
    // Přerovnání podle obráceného pořadí bitů.
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut span = 2;
    while span <= n {
        let stride = n / span;
        for start in (0..n).step_by(span) {
            for k in 0..span / 2 {
                let (wr, wi) = twiddles[k * stride];
                let (a, b) = (start + k, start + k + span / 2);
                let tr = re[b] * wr - im[b] * wi;
                let ti = re[b] * wi + im[b] * wr;
                re[b] = re[a] - tr;
                im[b] = im[a] - ti;
                re[a] += tr;
                im[a] += ti;
            }
        }
        span <<= 1;
    }
}

/// Rozbor proudu vzorků. Vzorky se přidávají [`Analyzer::push`], stav se
/// počítá jednou za snímek [`Analyzer::step`].
pub struct Analyzer {
    rate: f32,
    genre: Genre,
    /// Posledních `WINDOW` vzorků, nejnovější na konci.
    samples: VecDeque<f32>,
    window: Vec<f32>,
    twiddles: Vec<(f32, f32)>,
    re: Vec<f32>,
    im: Vec<f32>,
    spectrum: Vec<f32>,
    previous: Vec<f32>,
    bass: Envelope,
    mid: Envelope,
    treb: Envelope,
    level: Envelope,
    kick: Envelope,
    flux: Envelope,
    bass_norm: Norm,
    mid_norm: Norm,
    treb_norm: Norm,
    level_norm: Norm,
    flux_norm: Norm,
    /// Pomalý průměr kickového pásma; kick je nástup nad ním.
    floor: f32,
    energy: f32,
    clock: f64,
    last_kick: f64,
    previous_kick: f64,
    intervals: VecDeque<f64>,
    bpm: f32,
    phase: f64,
    beat_in_bar: u32,
    state: AudioState,
}

impl Analyzer {
    pub fn new(rate: f32) -> Self {
        let bins = WINDOW / 2;
        Self {
            rate: rate.max(8000.0),
            genre: Genre::default(),
            samples: VecDeque::with_capacity(WINDOW),
            // Hannovo okno: bez něj by spektrum rozmazaly okraje bloku.
            window: (0..WINDOW)
                .map(|i| 0.5 - 0.5 * (TAU * i as f32 / WINDOW as f32).cos())
                .collect(),
            twiddles: (0..bins)
                .map(|i| {
                    let angle = -TAU * i as f32 / WINDOW as f32;
                    (angle.cos(), angle.sin())
                })
                .collect(),
            re: vec![0.0; WINDOW],
            im: vec![0.0; WINDOW],
            spectrum: vec![0.0; bins],
            previous: vec![0.0; bins],
            bass: Envelope::default(),
            mid: Envelope::default(),
            treb: Envelope::default(),
            level: Envelope::default(),
            kick: Envelope::default(),
            flux: Envelope::default(),
            bass_norm: Norm::default(),
            mid_norm: Norm::default(),
            treb_norm: Norm::default(),
            level_norm: Norm::default(),
            flux_norm: Norm::default(),
            floor: 0.0,
            energy: 0.0,
            clock: 0.0,
            last_kick: f64::NEG_INFINITY,
            previous_kick: f64::NEG_INFINITY,
            intervals: VecDeque::with_capacity(INTERVALS),
            bpm: 0.0,
            phase: 0.0,
            beat_in_bar: 0,
            state: AudioState::default(),
        }
    }

    pub fn genre(&self) -> Genre {
        self.genre
    }

    pub fn set_genre(&mut self, genre: Genre) {
        self.genre = genre;
    }

    /// Jiná zvukovka, jiná vzorkovací frekvence; pásma se počítají z ní.
    pub fn set_rate(&mut self, rate: f32) {
        let rate = rate.max(8000.0);
        if (rate - self.rate).abs() > 1.0 {
            self.rate = rate;
            self.samples.clear();
        }
    }

    pub fn state(&self) -> AudioState {
        self.state
    }

    /// Přidá vzorky v mono, −1 až 1. Starší než poslední okno se zahodí.
    pub fn push(&mut self, samples: &[f32]) {
        for sample in samples {
            if self.samples.len() == WINDOW {
                self.samples.pop_front();
            }
            self.samples.push_back(*sample);
        }
    }

    /// Která pásma leží mezi dvěma frekvencemi.
    fn bins(&self, low: f32, high: f32) -> std::ops::Range<usize> {
        let bin = |f: f32| ((f * WINDOW as f32 / self.rate) as usize).min(self.spectrum.len() - 1);
        let start = bin(low);
        start..bin(high).max(start + 1)
    }

    /// Hlasitost pásma: odmocnina z průměru druhých mocnin.
    fn band(&self, low: f32, high: f32) -> f32 {
        let range = self.bins(low, high);
        let count = range.len() as f32;
        let sum: f32 = self.spectrum[range].iter().map(|m| m * m).sum();
        (sum / count.max(1.0)).sqrt()
    }

    /// Nový stav podle posledního okna; `dt` je čas od minulého volání.
    pub fn step(&mut self, dt: f64) -> AudioState {
        let dt = dt.clamp(0.0, 0.25);
        self.clock += dt;
        let seconds = dt as f32;
        self.transform();
        let raw_bass = self.band(35.0, 160.0);
        let raw_mid = self.band(160.0, 2500.0);
        let raw_treb = self.band(2500.0, 12000.0);
        let raw_level = self.band(30.0, 16000.0);
        // Spektrální změna: jen to, co přibylo. Na acidu se tím chytá
        // projíždějící filtr, který v pásmech skoro není vidět.
        let raw_flux: f32 = self
            .spectrum
            .iter()
            .zip(&self.previous)
            .map(|(now, before)| (now - before).max(0.0))
            .sum::<f32>()
            / self.spectrum.len() as f32;
        self.previous.copy_from_slice(&self.spectrum);

        let release = self.genre.release();
        let bass = self.bass_norm.apply(raw_bass, seconds);
        let mid = self.mid_norm.apply(raw_mid, seconds);
        let treb = self.treb_norm.apply(raw_treb, seconds);
        let level = self.level_norm.apply(raw_level, seconds);
        let flux = self.flux_norm.apply(raw_flux, seconds);
        let bass = self.bass.follow(bass, seconds, 0.01, release);
        let mid = self.mid.follow(mid, seconds, 0.02, release * 1.2);
        let treb = self.treb.follow(treb, seconds, 0.01, release * 0.8);
        let level = self.level.follow(level, seconds, 0.05, 0.35);
        let flux = self.flux.follow(flux, seconds, 0.01, release);
        // Energie je pomalý průměr: drží se i v breakdownu, kde kick chybí.
        self.energy += (level - self.energy) * (1.0 - (-seconds / 3.0).exp());

        let hit = self.detect_kick(seconds);
        let kick = self
            .kick
            .follow(f32::from(hit), seconds, 0.001, release * 0.7);
        self.track_beat(dt, hit);

        self.state = AudioState {
            level,
            bass,
            mid,
            treb,
            kick,
            beat: self.phase as f32,
            bar: (self.beat_in_bar as f32 + self.phase as f32) / 4.0,
            flux,
            energy: self.energy,
            bpm: self.bpm,
        };
        self.state
    }

    /// Spektrum posledního okna.
    fn transform(&mut self) {
        let missing = WINDOW - self.samples.len();
        self.re[..missing].fill(0.0);
        for (i, sample) in self.samples.iter().enumerate() {
            self.re[missing + i] = sample * self.window[missing + i];
        }
        self.im.fill(0.0);
        fft(&mut self.re, &mut self.im, &self.twiddles);
        let scale = 2.0 / WINDOW as f32;
        for (i, magnitude) in self.spectrum.iter_mut().enumerate() {
            *magnitude = (self.re[i] * self.re[i] + self.im[i] * self.im[i]).sqrt() * scale;
        }
    }

    /// Kick se nepozná jen z basů: u tvrdé hudby leze zkreslení do středů,
    /// takže se sleduje nástup energie v pásmu 40 až 180 Hz nad pomalým
    /// průměrem. Ochranná doba brání dvojímu spuštění na jednom úderu.
    fn detect_kick(&mut self, dt: f32) -> bool {
        let energy = self.band(40.0, 180.0);
        let rising = energy > self.floor * 1.7 && energy > FLOOR;
        self.floor += (energy - self.floor) * (1.0 - (-dt / 0.25).exp());
        let ready = self.clock - self.last_kick > REFRACTORY_S;
        if rising && ready {
            self.previous_kick = self.last_kick;
            self.last_kick = self.clock;
            // Po úderu se práh zvedne, ať doznívání nespustí další kick.
            self.floor = self.floor.max(energy * 0.8);
            return true;
        }
        false
    }

    /// Tempo z rozestupů kicků a fáze, která se dorovnává plynule. Kdyby
    /// skákala, vizuál by při každém kicku cukl.
    fn track_beat(&mut self, dt: f64, hit: bool) {
        if hit {
            let gap = self.clock - self.previous_kick;
            if (0.2..2.0).contains(&gap) {
                if self.intervals.len() == INTERVALS {
                    self.intervals.pop_front();
                }
                self.intervals.push_back(gap);
                self.estimate_bpm();
            }
        }
        if self.bpm > 0.0 {
            let before = self.phase;
            self.phase = (self.phase + dt * f64::from(self.bpm) / 60.0).rem_euclid(1.0);
            if self.phase < before {
                self.beat_in_bar = (self.beat_in_bar + 1) % 4;
            }
        }
        if hit {
            // Kick má padnout na začátek beatu; fáze se k němu přitáhne.
            let error = if self.phase > 0.5 {
                self.phase - 1.0
            } else {
                self.phase
            };
            self.phase = (self.phase - error * 0.5).rem_euclid(1.0);
            if error.abs() > 0.25 {
                self.beat_in_bar = 0;
            }
        }
    }

    /// Prostřední rozestup, složený do rozsahu žánru.
    fn estimate_bpm(&mut self) {
        if self.intervals.len() < 3 {
            return;
        }
        let mut sorted: Vec<f64> = self.intervals.iter().copied().collect();
        sorted.sort_by(f64::total_cmp);
        let middle = sorted[sorted.len() / 2];
        let estimate = (60.0 / middle) as f32;
        // Půlení a zdvojení: tracker často chytí půltaktí nebo osminy, takže
        // se z možných temp vybere to nejbližší středu žánru. Prosté
        // přihýbání do rozsahu by u tempa těsně pod ním tam a zpět skákalo.
        let (low, high) = self.genre.bpm();
        let middle = (low + high) * 0.5;
        let mut bpm = estimate;
        let mut distance = f32::INFINITY;
        for octave in -3..=3 {
            let candidate = estimate * 2f32.powi(octave);
            let far = (candidate - middle).abs();
            if far < distance {
                distance = far;
                bpm = candidate;
            }
        }
        if !(40.0..400.0).contains(&bpm) {
            return;
        }
        // Tempo se mění plynule, aby jeden špatně chycený úder nesekl fází.
        self.bpm = if self.bpm <= 0.0 {
            bpm
        } else {
            self.bpm + (bpm - self.bpm) * 0.25
        };
    }

    /// Falešný beat na zadaném tempu: na ladění shaderů bez hudby.
    pub fn demo(&mut self, bpm: f32, dt: f64) -> AudioState {
        let bpm = bpm.clamp(40.0, 400.0);
        let before = self.phase;
        self.phase = (self.phase + dt * f64::from(bpm) / 60.0).rem_euclid(1.0);
        let hit = self.phase < before;
        if hit {
            self.beat_in_bar = (self.beat_in_bar + 1) % 4;
        }
        let seconds = dt.clamp(0.0, 0.25) as f32;
        let release = self.genre.release();
        let phase = self.phase as f32;
        // Bas bouchá na beat, středy na osminy, výšky na šestnáctiny.
        let pulse = |period: f32| (1.0 - (phase * period).fract()).powf(2.0);
        let kick = self
            .kick
            .follow(f32::from(hit), seconds, 0.001, release * 0.7);
        let bass = self.bass.follow(pulse(1.0), seconds, 0.01, release);
        let mid = self
            .mid
            .follow(0.35 + 0.45 * pulse(2.0), seconds, 0.02, release);
        let treb = self
            .treb
            .follow(0.25 + 0.5 * pulse(4.0), seconds, 0.01, release);
        self.energy = 0.7;
        self.bpm = bpm;
        self.state = AudioState {
            level: 0.6 + 0.3 * bass,
            bass,
            mid,
            treb,
            kick,
            beat: phase,
            bar: (self.beat_in_bar as f32 + phase) / 4.0,
            flux: 0.3 + 0.4 * treb,
            energy: self.energy,
            bpm,
        };
        self.state
    }
}
