//! Zachycení zvuku: otevře vstup zvukovky nebo poslouchá, co hraje
//! z počítače, a vzorky přelije do rozboru v jádře ([`tms_core::audio`]).
//!
//! Zvuková karta volá obsluhu ve svém vlákně a nesmí v ní nic čekat, takže
//! obsluha jen sloučí kanály do mono a odloží vzorky do fronty. Celý rozbor
//! (FFT, pásma, beat) běží jednou za snímek v [`Audio::step`].

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::Duration;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{Data, ErrorKind, SampleFormat};
use tms_core::audio::{Analyzer, AudioState, Genre};

/// Kolik vzorků fronta podrží. Rozbor kouká jen na poslední okno, takže
/// starší se v klidu zahodí; 16 tisíc je třetina sekundy.
const QUEUE: usize = 16 * 1024;

/// Odkud se bere zvuk.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Input {
    /// Nic se neposlouchá; shadery dostanou samé nuly.
    #[default]
    Off,
    /// Co hraje z počítače. Doma nejlepší: chytí přehrávač i prohlížeč.
    Loopback,
    /// Vstup zvukovky (linka z mixáku nebo mikrofon). Na párty nejlepší.
    Device(String),
    /// Falešný beat na zadaném tempu, na ladění shaderů bez hudby.
    Demo,
}

impl Input {
    pub fn label(&self) -> &str {
        match self {
            Self::Off => "Vypnuto",
            Self::Loopback => "Zvuk z počítače",
            Self::Device(name) => name,
            Self::Demo => "Demo (falešný beat)",
        }
    }
}

/// Co si podává zachycení s rozborem.
#[derive(Default)]
struct Shared {
    samples: Mutex<VecDeque<f32>>,
    /// Vzorkovací frekvence otevřeného vstupu, 0 = ještě neběží.
    rate: AtomicU32,
    failure: Mutex<Option<String>>,
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    // Obsluha zvukovky v zámku nic nepočítá, takže ho nemá jak otrávit;
    // kdyby přesto, je lepší pokračovat se starým obsahem než spadnout.
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Běžící vstup. Vlákno drží proud otevřený a po [`Drop`] ho zavře.
struct Capture {
    shared: Arc<Shared>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Drop for Capture {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// Stav poslechu: vstup, nastavení a poslední rozbor.
pub struct Audio {
    pub input: Input,
    /// Zesílení vzorků před rozborem; tichý vstup se dá přitáhnout.
    pub gain: f32,
    /// Tempo falešného beatu v demu.
    pub demo_bpm: f32,
    /// Nabídka vstupů; plní se při otevření panelu.
    pub devices: Vec<String>,
    pub error: Option<String>,
    /// Špička vstupu (0 až 1) s pomalým doběhem; na poznání, jestli vůbec
    /// něco přichází, nebo je to jen tiché.
    peak: f32,
    state: AudioState,
    analyzer: Analyzer,
    capture: Option<Capture>,
}

impl Default for Audio {
    fn default() -> Self {
        Self {
            input: Input::default(),
            gain: 1.0,
            demo_bpm: 175.0,
            devices: Vec::new(),
            error: None,
            peak: 0.0,
            state: AudioState::default(),
            analyzer: Analyzer::new(48_000.0),
            capture: None,
        }
    }
}

impl Audio {
    pub fn state(&self) -> AudioState {
        self.state
    }

    /// Špička vstupu před rozborem, 0 až 1.
    pub fn peak(&self) -> f32 {
        self.peak
    }

    pub fn genre(&self) -> Genre {
        self.analyzer.genre()
    }

    pub fn set_genre(&mut self, genre: Genre) {
        self.analyzer.set_genre(genre);
    }

    /// Běží poslech, nebo aspoň demo?
    pub fn listening(&self) -> bool {
        self.capture.is_some() || self.input == Input::Demo
    }

    /// Přepne vstup. Starý se zavře, nový otevře ve vlastním vlákně.
    pub fn set_input(&mut self, input: Input) {
        if self.input == input
            && (self.capture.is_some() || !matches!(input, Input::Loopback | Input::Device(_)))
        {
            return;
        }
        self.capture = None;
        self.error = None;
        self.state = AudioState::default();
        self.input = input.clone();
        if !matches!(input, Input::Loopback | Input::Device(_)) {
            return;
        }
        let shared = Arc::new(Shared::default());
        let stop = Arc::new(AtomicBool::new(false));
        let thread = std::thread::Builder::new().name("tms-audio".into()).spawn({
            let shared = Arc::clone(&shared);
            let stop = Arc::clone(&stop);
            move || listen(&input, &shared, &stop)
        });
        match thread {
            Ok(thread) => {
                self.capture = Some(Capture {
                    shared,
                    stop,
                    thread: Some(thread),
                });
            }
            Err(error) => {
                self.error = Some(format!("Vlákno pro zvuk nejde založit: {error}"));
                self.input = Input::Off;
            }
        }
    }

    /// Znovu načte nabídku vstupů.
    pub fn refresh(&mut self) {
        self.devices = inputs();
    }

    /// Nový rozbor; volá se jednou za snímek. `dt` je délka snímku.
    pub fn step(&mut self, dt: f64) {
        if let Some(capture) = &self.capture {
            let failure = lock(&capture.shared.failure).take();
            if let Some(message) = failure {
                self.error = Some(message);
                self.input = Input::Off;
                self.capture = None;
                self.state = AudioState::default();
                return;
            }
            let rate = capture.shared.rate.load(Ordering::Relaxed);
            if rate > 0 {
                self.analyzer.set_rate(rate as f32);
            }
            let mut samples: Vec<f32> = {
                let mut queue = lock(&capture.shared.samples);
                queue.drain(..).collect()
            };
            if (self.gain - 1.0).abs() > 1e-3 {
                for sample in &mut samples {
                    *sample = (*sample * self.gain).clamp(-4.0, 4.0);
                }
            }
            let loudest = samples.iter().fold(0.0f32, |top, s| top.max(s.abs()));
            self.peak = (self.peak * (-dt as f32 / 1.5).exp()).max(loudest);
            self.analyzer.push(&samples);
            self.state = self.analyzer.step(dt);
        } else if self.input == Input::Demo {
            self.peak = 1.0;
            self.state = self.analyzer.demo(self.demo_bpm, dt);
        } else if self.state != AudioState::default() || self.peak != 0.0 {
            self.peak = 0.0;
            self.state = AudioState::default();
        }
    }
}

/// Jména vstupů zvukovky.
fn inputs() -> Vec<String> {
    let host = cpal::default_host();
    let Ok(devices) = host.input_devices() else {
        return Vec::new();
    };
    devices
        .filter_map(|device| Some(device.description().ok()?.name().to_owned()))
        .collect()
}

fn fail(shared: &Shared, message: String) {
    *lock(&shared.failure) = Some(message);
}

/// Otevře vstup a drží ho, dokud se neřekne dost.
fn listen(input: &Input, shared: &Arc<Shared>, stop: &AtomicBool) {
    match open(input, shared) {
        Ok(stream) => {
            if let Err(error) = stream.play() {
                fail(shared, format!("Vstup nejde spustit: {error}"));
                return;
            }
            while !stop.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_millis(40));
            }
        }
        Err(message) => fail(shared, message),
    }
}

/// Zvukovka a formát podle vybraného vstupu. Zvuk z počítače se bere jako
/// vstup na výstupním zařízení – Windows tomu říká loopback.
fn open(input: &Input, shared: &Arc<Shared>) -> Result<cpal::Stream, String> {
    let host = cpal::default_host();
    let (device, config) = match input {
        Input::Loopback => {
            let device = host
                .default_output_device()
                .ok_or("Počítač nehlásí žádný výstup zvuku.")?;
            let config = device
                .default_output_config()
                .map_err(|e| format!("Výstup nejde přečíst: {e}"))?;
            (device, config)
        }
        Input::Device(name) => {
            let device = host
                .input_devices()
                .map_err(|e| format!("Vstupy nejdou vypsat: {e}"))?
                .find(|device| {
                    device
                        .description()
                        .is_ok_and(|about| about.name() == name.as_str())
                })
                .ok_or_else(|| format!("Vstup „{name}“ už tu není."))?;
            let config = device
                .default_input_config()
                .map_err(|e| format!("Vstup nejde přečíst: {e}"))?;
            (device, config)
        }
        Input::Off | Input::Demo => return Err("Tenhle vstup se neotevírá.".into()),
    };
    let channels = config.channels().max(1) as usize;
    shared.rate.store(config.sample_rate(), Ordering::Relaxed);
    let format = config.sample_format();
    let queue = Arc::clone(shared);
    let problem = Arc::clone(shared);
    device
        .build_input_stream_raw(
            config.config(),
            format,
            move |data: &Data, _| push(&queue, data, format, channels),
            move |error: cpal::Error| match error.kind() {
                // Vypadlý blok ani přepnutí cesty zvuku poslech nezabijí.
                // U zvuku z počítače se výpadek hlásí pokaždé, když se
                // zrovna nic nehraje, takže by jinak poslech hned zhasl.
                ErrorKind::Xrun | ErrorKind::DeviceChanged | ErrorKind::RealtimeDenied => {}
                _ => fail(&problem, format!("Zvuk vypadl: {error}")),
            },
            None,
        )
        .map_err(|e| format!("Vstup nejde otevřít: {e}"))
}

/// Sloučí kanály do mono a odloží vzorky do fronty. Běží v obsluze
/// zvukovky, takže nic nepočítá a na nic nečeká.
fn push(shared: &Shared, data: &Data, format: SampleFormat, channels: usize) {
    let mono: Vec<f32> = match format {
        SampleFormat::F32 => mix(data.as_slice::<f32>().unwrap_or(&[]), channels, |s| s),
        SampleFormat::I16 => mix(data.as_slice::<i16>().unwrap_or(&[]), channels, |s| {
            f32::from(s) / 32768.0
        }),
        SampleFormat::I32 => mix(data.as_slice::<i32>().unwrap_or(&[]), channels, |s| {
            s as f32 / 2_147_483_648.0
        }),
        SampleFormat::U16 => mix(data.as_slice::<u16>().unwrap_or(&[]), channels, |s| {
            f32::from(s) / 32768.0 - 1.0
        }),
        _ => return,
    };
    let mut queue = lock(&shared.samples);
    for sample in mono {
        if queue.len() == QUEUE {
            queue.pop_front();
        }
        queue.push_back(sample);
    }
}

fn mix<T: Copy>(samples: &[T], channels: usize, to_float: impl Fn(T) -> f32) -> Vec<f32> {
    samples
        .chunks(channels)
        .map(|frame| frame.iter().map(|s| to_float(*s)).sum::<f32>() / channels as f32)
        .collect()
}
