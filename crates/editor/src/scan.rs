//! Stav Scan dílny a její akce: načítání fotek a výpočet na pozadí, použití
//! ve scéně a export. Nic z toho se neukládá do projektu.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::sync::{Mutex, PoisonError};

use bevy::prelude::*;
use tms_core::scan::export::{glb, obj, stl, write_atomic};
use tms_core::scan::{PhotoImage, ScanPreset, ScannedMesh, Stage, reconstruct};
use tms_core::{ScanDraft, Shape, Target};

use crate::actions::{Editor, View, attached};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportKind {
    Glb,
    Obj,
    Stl,
}

impl ExportKind {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Glb => "glb",
            Self::Obj => "obj",
            Self::Stl => "stl",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Photo,
    Mask,
    Model,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Surface {
    #[default]
    Solid,
    Wireframe,
    Colors,
}

type Built = Result<ScannedMesh, String>;
type Loaded = Vec<(String, Result<PhotoImage, String>)>;

/// Výpočet meshe na vlastním vlákně.
struct BuildJob {
    snapshot: ScanDraft,
    cancel: Arc<AtomicBool>,
    stage: Arc<AtomicU8>,
    result: Mutex<Receiver<Built>>,
}

struct LoadJob {
    /// Fotka, kterou se nahrazuje; jinak se plní volné pozice.
    replace: Option<String>,
    result: Mutex<Receiver<Loaded>>,
}

/// Vrací hodnotu z kanálu; spadlé vlákno se hlásí jako `Err`.
fn received<T>(channel: &Mutex<Receiver<T>>) -> Option<Result<T, ()>> {
    let receiver = channel.lock().unwrap_or_else(PoisonError::into_inner);
    match receiver.try_recv() {
        Ok(value) => Some(Ok(value)),
        Err(TryRecvError::Empty) => None,
        Err(TryRecvError::Disconnected) => Some(Err(())),
    }
}

pub struct ScanShop {
    pub draft: ScanDraft,
    /// Pohled, do kterého se z dílny vrací.
    pub back: View,
    /// Sken ve scéně, ze kterého se dílna otevřela.
    pub source: Option<String>,
    pub selected: usize,
    pub tab: Tab,
    pub surface: Surface,
    pub show_box: bool,
    pub show_dimensions: bool,
    pub overlay: bool,
    pub opacity: f32,
    pub brush: f32,
    pub eraser: bool,
    /// Čeká se na klik do pozadí fotky.
    pub picking: bool,
    pub yaw: f32,
    pub pitch: f32,
    pub zoom: f32,
    pub confirm_leave: bool,
    /// Ptáme se, zda nahradit model, nebo přidat nový objekt.
    pub choose_replace: bool,
    pub note: String,
    job: Option<BuildJob>,
    loading: Option<LoadJob>,
}

impl ScanShop {
    fn new(back: View) -> Self {
        Self {
            draft: ScanDraft::default(),
            back,
            source: None,
            selected: 0,
            tab: Tab::default(),
            surface: Surface::default(),
            show_box: false,
            show_dimensions: true,
            overlay: true,
            opacity: 0.4,
            brush: 24.0,
            eraser: false,
            picking: false,
            yaw: 0.65,
            pitch: -0.35,
            zoom: 1.0,
            confirm_leave: false,
            choose_replace: false,
            note: String::new(),
            job: None,
            loading: None,
        }
    }

    /// Fáze běžícího výpočtu.
    pub fn stage(&self) -> Option<Stage> {
        let job = self.job.as_ref()?;
        Stage::ALL
            .get(usize::from(job.stage.load(Ordering::Relaxed)))
            .copied()
    }

    pub fn is_loading(&self) -> bool {
        self.loading.is_some()
    }

    pub fn cancel(&mut self) {
        if let Some(job) = self.job.take() {
            job.cancel.store(true, Ordering::Relaxed);
            self.note = "Výpočet zrušen.".into();
        }
    }

    /// Spustí rekonstrukci; okno mezitím běží dál.
    pub fn build(&mut self) {
        if self.job.is_some() || self.loading.is_some() {
            return;
        }
        let snapshot = self.draft.clone();
        let cancel = Arc::new(AtomicBool::new(false));
        let stage = Arc::new(AtomicU8::new(0));
        let (sender, receiver) = channel();
        let input = snapshot.clone();
        let (cancelled, progress) = (cancel.clone(), stage.clone());
        std::thread::spawn(move || {
            let report = |s: Stage| progress.store(s as u8, Ordering::Relaxed);
            // Zrušený výpočet už nikdo nečeká.
            let _ = sender.send(reconstruct(&input, &report, &cancelled));
        });
        self.note.clear();
        self.draft.last_error = None;
        self.job = Some(BuildJob {
            snapshot,
            cancel,
            stage,
            result: Mutex::new(receiver),
        });
    }

    fn load(&mut self, mut paths: Vec<PathBuf>, replace: Option<String>) {
        // Dialog nezaručuje pořadí výběru; pozice se plní podle jmen souborů.
        paths.sort();
        let (sender, receiver) = channel();
        std::thread::spawn(move || {
            let loaded = paths
                .into_iter()
                .map(|path| {
                    let name = path
                        .file_stem()
                        .map_or_else(|| "Fotka".into(), |n| n.to_string_lossy().into_owned());
                    let image = PhotoImage::load(&path);
                    (name, image)
                })
                .collect();
            let _ = sender.send(loaded);
        });
        self.loading = Some(LoadJob {
            replace,
            result: Mutex::new(receiver),
        });
    }

    /// Umístí načtené fotky do volných pozic ze sady, zbytek přidá.
    fn take_loaded(&mut self, loaded: Loaded, replace: Option<String>) {
        let mut errors = Vec::new();
        let mut added = 0;
        for (name, image) in loaded {
            let image = match image {
                Ok(image) => Arc::new(image),
                Err(message) => {
                    errors.push(format!("{name}: {message}"));
                    continue;
                }
            };
            let slot = match &replace {
                Some(id) => self.draft.photos.iter().position(|p| p.id == *id),
                None => {
                    // Napřed označená prázdná pozice, pak první volná.
                    let empty =
                        |i: &usize| self.draft.photos.get(*i).is_some_and(|p| p.image.is_none());
                    std::iter::once(self.selected)
                        .filter(empty)
                        .chain((0..self.draft.photos.len()).filter(empty))
                        .next()
                }
            };
            let index = match slot {
                Some(index) => Ok(index),
                None => {
                    let order = ScanPreset::set(12);
                    let preset = order
                        .into_iter()
                        .find(|p| self.draft.photos.iter().all(|photo| photo.preset != *p))
                        .unwrap_or(ScanPreset::Custom);
                    self.draft.add_photo(preset)
                }
            };
            match index {
                Ok(index) => {
                    let settings = self.draft.settings.clone();
                    let photo = &mut self.draft.photos[index];
                    photo.set_image(name, image);
                    photo.refresh_mask(&settings);
                    if added == 0 {
                        self.selected = index;
                    }
                    added += 1;
                }
                Err(message) => errors.push(message),
            }
        }
        self.note = if errors.is_empty() {
            format!("Načteno fotek: {added}.")
        } else {
            errors.join("  ")
        };
    }

    /// Převezme hotové výsledky z vláken.
    fn poll(&mut self) {
        if let Some(job) = &self.loading
            && let Some(result) = received(&job.result)
        {
            let replace = job.replace.clone();
            self.loading = None;
            match result {
                Ok(loaded) => self.take_loaded(loaded, replace),
                Err(()) => self.note = "Načítání fotek selhalo.".into(),
            }
        }
        if let Some(job) = &self.job
            && let Some(result) = received(&job.result)
            && let Some(job) = self.job.take()
        {
            let result =
                result.unwrap_or_else(|()| Err("Výpočet selhal. Zkus nižší rozlišení.".into()));
            let built = result.is_ok();
            self.draft.finish_build(&job.snapshot, result);
            if built {
                self.tab = Tab::Model;
                self.note = "Model sestaven.".into();
            }
        }
    }

    /// Kamera 3D náhledu obíhá střed modelu.
    pub fn camera(&self) -> Transform {
        let (centre, size) = self
            .draft
            .last_mesh
            .as_ref()
            .map_or((Vec3::ZERO, 0.3), |mesh| {
                let (min, max) = mesh.bounds();
                let (min, max) = (Vec3::from_array(min), Vec3::from_array(max));
                ((min + max) * 0.5, (max - min).length())
            });
        let distance = 1.45 * size.max(0.02) / self.zoom;
        let direction = Quat::from_euler(EulerRot::YXZ, self.yaw, self.pitch, 0.0) * Vec3::Z;
        Transform::from_translation(centre + direction * distance).looking_at(centre, Vec3::Y)
    }
}

pub fn poll(mut editor: ResMut<Editor>) {
    // Bez běžící práce se nic neoznačí jako změněné.
    if let Some(scan) = &editor.scan
        && (scan.job.is_some() || scan.loading.is_some())
        && let Some(scan) = &mut editor.scan
    {
        scan.poll();
    }
}

impl Editor {
    pub fn open_scan(&mut self) {
        // Jediný označený sken (v Monsteru cíl) jde nahradit.
        let chosen = if self.view == View::Monster {
            match &self.target {
                Some(Target::Object(id)) => Some(id.clone()),
                _ => None,
            }
        } else {
            match self.session.selection() {
                [id] => Some(id.clone()),
                _ => None,
            }
        };
        let source = chosen.filter(|id| {
            self.session
                .project
                .object(id)
                .is_some_and(|o| o.shape == Shape::Mesh)
        });
        let mut scan = self
            .scan_memory
            .take()
            .unwrap_or_else(|| ScanShop::new(self.view));
        scan.back = self.view;
        scan.source = source;
        scan.note.clear();
        self.scan = Some(scan);
        self.view = View::Scan;
        self.flying = false;
        self.status = None;
    }

    /// Odchod z dílny; neuložená práce se nejdřív potvrdí.
    pub fn close_scan(&mut self) {
        let Some(scan) = &mut self.scan else {
            return;
        };
        scan.cancel();
        if scan.draft.is_unsaved() {
            scan.confirm_leave = true;
        } else {
            self.view = scan.back;
            self.scan_memory = self.scan.take();
        }
    }

    pub fn pick_photos(&mut self, replace: bool) {
        let Some(scan) = &mut self.scan else {
            return;
        };
        if scan.is_loading() {
            return;
        }
        let dialog = rfd::FileDialog::new()
            .set_title("Fotky předmětu")
            .add_filter("Fotky (*.jpg, *.png)", &["jpg", "jpeg", "png"]);
        let dialog = attached(dialog, self.window.as_ref());
        if replace {
            let Some(id) = scan.draft.photos.get(scan.selected).map(|p| p.id.clone()) else {
                return;
            };
            if let Some(path) = dialog.pick_file() {
                scan.load(vec![path], Some(id));
            }
        } else if let Some(paths) = dialog.pick_files() {
            scan.load(paths, None);
        }
    }

    pub fn apply_scan(&mut self) {
        let Some(scan) = &mut self.scan else {
            return;
        };
        let exists = scan
            .source
            .as_ref()
            .is_some_and(|id| self.session.project.object(id).is_some());
        if exists && scan.draft.preview_is_current() {
            scan.choose_replace = true;
            return;
        }
        self.add_scan_object();
    }

    pub fn add_scan_object(&mut self) {
        let Some(scan) = &mut self.scan else {
            return;
        };
        scan.choose_replace = false;
        scan.note = match self.session.apply_scan(&mut scan.draft) {
            Ok(id) => {
                let name = self
                    .session
                    .project
                    .object(&id)
                    .map_or_else(String::new, |o| o.name.clone());
                format!("Přidán objekt „{name}“. Soubor modelu se zapíše při uložení projektu.")
            }
            Err(message) => message,
        };
    }

    pub fn replace_scan(&mut self, everywhere: bool) {
        let Some(scan) = &mut self.scan else {
            return;
        };
        scan.choose_replace = false;
        let Some(source) = scan.source.clone() else {
            return;
        };
        scan.note = match self
            .session
            .replace_mesh(&mut scan.draft, &source, everywhere)
        {
            Ok(()) => "Model ve scéně nahrazen.".into(),
            Err(message) => message,
        };
    }

    pub fn save_scan_model(&mut self) {
        let Some(scan) = &mut self.scan else {
            return;
        };
        scan.note = match self.session.save_model(&scan.draft) {
            Ok(id) => {
                scan.draft.mark_kept();
                let name = self
                    .session
                    .project
                    .mesh(&id)
                    .map_or_else(String::new, |m| m.name.clone());
                format!("Model „{name}“ je v projektu. Scéna se nezměnila.")
            }
            Err(message) => message,
        };
    }

    pub fn export_scan(&mut self, kind: ExportKind) {
        let Some(scan) = &mut self.scan else {
            return;
        };
        let Some(mesh) = scan.draft.last_mesh.clone() else {
            return;
        };
        let name: String = scan
            .draft
            .name
            .chars()
            .map(|c| if r#"\/:*?"<>|"#.contains(c) { '_' } else { c })
            .collect();
        let dialog = rfd::FileDialog::new()
            .set_title("Export modelu")
            .add_filter(kind.extension().to_uppercase(), &[kind.extension()])
            .set_file_name(format!("{name}.{}", kind.extension()));
        let Some(path) = attached(dialog, self.window.as_ref()).save_file() else {
            return;
        };
        let data = match kind {
            ExportKind::Glb => glb(&mesh, &scan.draft.name),
            ExportKind::Obj => obj(&mesh, &scan.draft.name).into_bytes(),
            ExportKind::Stl => stl(&mesh),
        };
        scan.note = match write_atomic(&path, &data) {
            Ok(()) => format!("Exportováno: {}", path.display()),
            Err(message) => message,
        };
    }
}
