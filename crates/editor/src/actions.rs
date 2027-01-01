//! Stav editoru a pojmenované akce. Tlačítka i klávesové zkratky jen řadí
//! akce do fronty; budoucí vstupy (gamepad) mohou používat stejnou cestu.

use std::path::Path;

use bevy::ecs::system::NonSendMarker;
use bevy::prelude::*;
use bevy::window::{PrimaryWindow, RawHandleWrapper, WindowCloseRequested};
use tms_core::camera::Orbit;
use tms_core::ride::Change;
use tms_core::shader::MAX_SOURCE_BYTES;
use tms_core::{
    Alignment, Draft, Material, Mode, Place, Project, Projector, Session, Shape, Target,
};

use crate::audio::Audio;
use crate::dex_ui::Dex;
use crate::looks_ui::{LookPanel, effect_choices};
use crate::output::{Display, Output, Place as OutputPlace};
use crate::scan::{ExportKind, ScanShop};
use crate::shape_ui::Shaping;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    NewProject,
    OpenProject,
    Save,
    SaveAs,
    Quit,
    SetMode(Mode),
    TogglePlay,
    Rewind,
    InsertKey,
    DeleteKey,
    PreviousKey,
    NextKey,
    ResetWorkView,
    /// Pracovní kamera se postaví na místo projektoru.
    ViewFromProjector,
    ToggleProjectorControl,
    CreateGroup,
    ResetProjector,
    /// Pustí obraz na zvolený displej.
    StartOutput,
    /// Totéž do zkušebního okna na tomto počítači.
    TryOutput,
    /// Projde displeje znovu a napíše, co program vidí.
    FindDisplays,
    /// Přidá do efektů shadery z vybraných souborů (i víc najednou).
    ImportShaders,
    StopOutput,
    /// Projektor zhasne, vše ostatní běží dál.
    ToggleBlackout,
    /// Zapne nebo ukončí srovnávání podle rohů.
    ToggleAlign,
    /// Zapne nebo ukončí úpravu tvaru tažením za rohy v náhledu.
    ToggleShaping,
    SetView(View),
    /// Vyvolá pozici právě ovládaného materiálu (cíle).
    RecallPreset(u8),
    SavePreset(u8),
    DeletePreset(u8),
    /// Zobrazí vzhled v dané pozici (klávesa i tlačítko).
    RecallLook(u8),
    CaptureLook,
    UpdateLook(u8),
    DeleteLook(u8),
    /// Otevře shader aktivního materiálu v dílně.
    OpenWorkshop,
    CloseWorkshop,
    OpenScan,
    CloseScan,
    /// Scan dílna: vybrat a načíst fotky.
    ScanAddPhotos,
    ScanReplacePhoto,
    ScanBuild,
    ScanApply,
    ScanSaveModel,
    ScanExport(ExportKind),
    /// Dílna: načte kód ze souboru.
    OpenShaderFile,
    /// Dílna: přidá shader do seznamu efektů, na scénu nesáhne.
    AddEffect,
    TryDraft,
    ApplyDraft,
    Undo,
    Redo,
    /// Monster mód: další (`true`) nebo předchozí cíl.
    StepTarget(bool),
    /// Monster mód: další (`true`) nebo předchozí efekt cíle.
    StepEffect(bool),
    /// Monster mód: skupina pod klávesou F1–F8 se stane cílem.
    PickGroup(u8),
    /// Monster mód: efekt pod klávesou Shift+F1–F8 na současný cíl.
    PickEffect(u8),
    /// Začne nebo ukončí nahrávání živé jízdy na cíli.
    ToggleRecord,
    /// Pustí nebo zastaví smyčku nahrané jízdy cíle.
    ToggleRideLoop,
    /// Zahodí nahrávku cíle.
    DeleteRide,
    AddObject(Shape),
    Duplicate,
    DeleteObjects,
}

/// Která jediná scéna je právě ve středu okna.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum View {
    #[default]
    Work,
    Projector,
    /// Živé hraní: jen projekční obraz a živé parametry aktivního materiálu.
    Monster,
    /// Shaderová dílna: kód, náhled a parametry jednoho materiálu.
    Workshop,
    /// Scan dílna: 3D model z fotek.
    Scan,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RenameTarget {
    Object(String),
    Group(String),
    /// Přihrádka v seznamu materiálů.
    MaterialGroup(String),
}

/// Rozepsané přejmenování v seznamu objektů.
pub struct Rename {
    pub target: RenameTarget,
    pub text: String,
    /// Pole ještě nedostalo fokus.
    pub focus: bool,
}

/// Stav panelu materiálů; neukládá se do projektu.
#[derive(Default)]
pub struct MaterialPanel {
    /// Materiál, který se právě upravuje a hraje v Monster módu.
    pub active: Option<String>,
    /// Materiál, u kterého se čeká na potvrzení smazání.
    pub confirm_delete: Option<String>,
}

/// Otevřená dílna; neukládá se do projektu.
pub struct Workshop {
    pub draft: Draft,
    /// Zda běží náhled (nezávisle na časové ose projektu).
    pub playing: bool,
    pub time: f64,
    pub phase: f64,
    /// Úhly kamery náhledu v radiánech.
    pub yaw: f32,
    pub pitch: f32,
    /// Pohled, do kterého se z dílny vrací.
    pub back: View,
    /// Skupina nebo objekt z Monsteru, na který se shader použije.
    pub target: Option<Target>,
    /// Čeká se na rozhodnutí o neuloženém návrhu.
    pub confirm_leave: bool,
    /// Materiál je na více místech: kam shader použít.
    pub choose_place: Option<Vec<Place>>,
    /// Výsledek poslední akce pro uživatele.
    pub note: String,
}

impl Workshop {
    fn new(draft: Draft, back: View, target: Option<Target>) -> Self {
        Self {
            draft,
            back,
            target,
            playing: true,
            time: 0.0,
            phase: 0.0,
            yaw: 0.65,
            pitch: -0.4,
            confirm_leave: false,
            choose_place: None,
            note: String::new(),
        }
    }

    pub fn tick(&mut self, dt: f64) {
        if !self.playing || dt.is_nan() || dt <= 0.0 {
            return;
        }
        // Stejné pravidlo jako ve scéně: „speed“ se nasčítává do fáze.
        let rate = self.draft.values.get("speed").copied().unwrap_or(1.0);
        self.time = (self.time + dt).rem_euclid(1024.0);
        self.phase = (self.phase + f64::from(rate) * dt).rem_euclid(1024.0);
    }

    /// Použije ověřenou verzi na daný materiál.
    pub fn apply(&mut self, session: &mut Session, material: &str) {
        self.choose_place = None;
        self.note = match session.apply_draft(&mut self.draft, material) {
            Ok(()) => format!("Použito na materiál. Shader: {}.", self.draft.name),
            Err(message) => message,
        };
    }
}

pub struct Status {
    pub text: String,
    pub is_error: bool,
}

#[derive(Resource, Default)]
pub struct Editor {
    pub session: Session,
    /// Pracovní kamera; neukládá se do projektu.
    pub orbit: Orbit,
    /// Ruční řízení kamery projektoru („vstup do kamery“).
    pub flying: bool,
    /// Obraz na skutečném projektoru.
    pub output: Output,
    /// Probíhající srovnávání podle rohů.
    pub align: Option<Alignment>,
    /// Probíhající úprava tvaru tažením za rohy v náhledu.
    pub shaping: Option<Shaping>,
    /// Shaderdex: přehled efektů s živou ukázkou v pravém panelu.
    pub dex: Dex,
    /// Poslech hudby a její rozbor pro shadery.
    pub audio: Audio,
    /// Cíl hraní v Monster módu; nezávislý na výběru ve scéně.
    pub target: Option<Target>,
    pub materials: MaterialPanel,
    pub view: View,
    pub workshop: Option<Workshop>,
    pub scan: Option<ScanShop>,
    /// Použitý sken zůstane po odchodu z dílny po ruce (do souboru nejde).
    pub scan_memory: Option<ScanShop>,
    /// Čas klíče, který se právě táhne po časové ose.
    pub key_drag: Option<f64>,
    pub looks: LookPanel,
    /// Zda má rozhraní fokus v textovém poli (klávesy 1–9 pak patří jemu).
    pub typing: bool,
    pub rename: Option<Rename>,
    /// Hlavní okno jako vlastník nativních dialogů; nastavuje se v systému
    /// `run`, který běží na hlavním vlákně.
    pub window: Option<RawHandleWrapper>,
    /// Skrýt pomocné hrany kostek s efektem v pracovním pohledu.
    pub hide_edges: bool,
    pub status: Option<Status>,
    pub queue: Vec<Action>,
    /// Akce čekající na rozhodnutí o neuložených změnách.
    pub confirm: Option<Action>,
    /// Rozhodnutí z dialogu: akce a zda se má nejdřív uložit.
    pub confirmed: Option<(Action, bool)>,
}

impl Editor {
    pub fn info(&mut self, text: impl Into<String>) {
        self.status = Some(Status {
            text: text.into(),
            is_error: false,
        });
    }

    pub fn error(&mut self, text: impl Into<String>) {
        let text = text.into();
        warn!("{text}");
        self.status = Some(Status {
            text,
            is_error: true,
        });
    }

    pub fn file_name(&self) -> String {
        self.session
            .path()
            .and_then(Path::file_name)
            .map_or_else(|| "bez názvu".into(), |n| n.to_string_lossy().into_owned())
    }

    pub fn open(&mut self, path: &Path) {
        match self.session.open(path) {
            Ok(()) => {
                self.reset_panels();
                self.info(format!("Otevřeno: {}", path.display()));
            }
            Err(e) => self.error(format!(
                "Soubor „{}“ se nepodařilo otevřít. {e} Aktuální projekt zůstal beze změny.",
                path.display()
            )),
        }
    }

    /// Po výměně projektu zapomene odkazy na jeho obsah.
    fn reset_panels(&mut self) {
        self.view = View::Work;
        self.align = None;
        // Nový projekt převezme rozlišení projektoru, který zrovna svítí.
        self.output.fit = true;
        self.target = None;
        self.workshop = None;
        self.scan = None;
        self.scan_memory = None;
        self.rename = None;
        self.key_drag = None;
        self.looks = LookPanel::default();
        self.flying = false;
        self.materials = MaterialPanel::default();
        self.materials.active = self.session.project.materials.first().map(|m| m.id.clone());
    }

    /// Uloží do známé cesty, jinak se zeptá. Vrací `true` při úspěchu.
    fn save(&mut self, ask: bool) -> bool {
        let known = self.session.path().map(Path::to_path_buf);
        let path = match known {
            Some(path) if !ask => path,
            _ => match file_dialog(self.window.as_ref())
                .set_file_name(self.suggested_name())
                .save_file()
            {
                Some(path) => path,
                None => {
                    self.info("Ukládání zrušeno; program zůstává otevřený.");
                    return false;
                }
            },
        };
        let had_drafts = self.session.has_drafts();
        match self.session.save_as(&path) {
            Ok(()) => {
                let note = if had_drafts {
                    " Pozor: póza bez klíče se do souboru neukládá."
                } else {
                    ""
                };
                self.info(format!("Uloženo: {}{note}", path.display()));
                true
            }
            Err(e) => {
                self.error(format!("Projekt se nepodařilo uložit. {e}"));
                false
            }
        }
    }

    /// Soubor se shaderem se jen načte do dílny; na scénu nesáhne.
    fn open_shader_file(&mut self) {
        let dialog = rfd::FileDialog::new()
            .set_title("Otevřít shader – nahradí kód v editoru")
            .add_filter("Shader (*.wgsl, *.txt)", &["wgsl", "txt"])
            .add_filter("Všechny soubory", &["*"]);
        let Some(path) = attached(dialog, self.window.as_ref()).pick_file() else {
            return;
        };
        let Some(workshop) = &mut self.workshop else {
            return;
        };
        let name = path
            .file_stem()
            .map_or_else(|| "Shader".into(), |n| n.to_string_lossy().into_owned());
        // Velikost se ověří předem, ať omylem vybraný obří soubor nezasekne okno.
        let source = match std::fs::metadata(&path) {
            Ok(m) if m.len() > MAX_SOURCE_BYTES as u64 => Err("je větší než 32 kB".to_owned()),
            _ => std::fs::read_to_string(&path).map_err(|e| e.to_string()),
        };
        workshop.note = match source {
            Ok(source) => {
                if workshop.draft.use_file(&name, &source) {
                    format!("Otevřeno: {}. Scéna se zatím nezměnila.", path.display())
                } else {
                    "Soubor je otevřený, ale má chybu; náhled ukazuje poslední funkční verzi."
                        .into()
                }
            }
            Err(e) => format!("Soubor se nepodařilo otevřít: {e}"),
        };
    }

    /// „Přidat shadery ze souborů“: vybrané soubory přibudou do efektů
    /// projektu. Kód v dílně ani scéna se nemění.
    fn import_shader_files(&mut self) {
        let dialog = rfd::FileDialog::new()
            .set_title("Přidat shadery do efektů – lze vybrat víc souborů")
            .add_filter("Shader (*.wgsl, *.txt)", &["wgsl", "txt"])
            .add_filter("Všechny soubory", &["*"]);
        let Some(paths) = attached(dialog, self.window.as_ref()).pick_files() else {
            return;
        };
        let (mut files, mut problems) = (Vec::new(), Vec::new());
        for path in paths {
            let name = path
                .file_stem()
                .map_or_else(|| "Shader".to_owned(), |n| n.to_string_lossy().into_owned());
            // Velikost se ověří předem, ať omylem vybraný obří soubor nezasekne okno.
            let oversize =
                std::fs::metadata(&path).is_ok_and(|m| m.len() > MAX_SOURCE_BYTES as u64);
            if oversize {
                problems.push(format!("{name} – je větší než 32 kB."));
                continue;
            }
            match std::fs::read_to_string(&path) {
                Ok(source) => files.push((name, source)),
                Err(e) => problems.push(format!("{name} – {e}")),
            }
        }
        let (added, skipped) = self.session.import_shaders(&files);
        problems.extend(skipped);
        let list = added.join(", ");
        let rest = problems.join(" ");
        let message = match (added.len(), problems.is_empty()) {
            (0, true) => return,
            (0, false) => format!("Nepřidalo se nic. {rest}"),
            (n, true) => {
                format!(
                    "Přidáno do efektů ({n}): {list}. Vybereš je v Monster módu nebo u materiálu."
                )
            }
            (n, false) => format!("Přidáno do efektů ({n}): {list}. Zbytek ne: {rest}"),
        };
        // V dílně se zprávy píšou do jejího okna, jinde do horní lišty.
        if let Some(workshop) = &mut self.workshop {
            workshop.note = message;
        } else if problems.is_empty() {
            self.info(message);
        } else {
            self.error(message);
        }
    }

    fn suggested_name(&self) -> String {
        self.session
            .path()
            .and_then(Path::file_name)
            .map_or_else(|| "projekt.tms.json".into(), |n| n.to_string_lossy().into())
    }

    /// Provede akci, která zahazuje aktuální projekt (už bez dalšího dotazu).
    /// Vrací `true`, pokud se má aplikace ukončit.
    fn discard_and_run(&mut self, action: Action) -> bool {
        match action {
            Action::NewProject => {
                self.session.new_project();
                self.orbit = Orbit::default();
                self.reset_panels();
                self.info("Nový projekt.");
            }
            Action::OpenProject => {
                if let Some(path) = file_dialog(self.window.as_ref()).pick_file() {
                    self.open(&path);
                }
            }
            Action::Quit => return true,
            _ => {}
        }
        false
    }

    /// Těžiště scény: kolem něj se obíhá, když kamera skočí k projektoru.
    fn scene_focus(&self) -> Vec3 {
        let objects = &self.session.project.objects;
        if objects.is_empty() {
            return Vec3::ZERO;
        }
        let total: Vec3 = objects
            .iter()
            .map(|o| self.session.displayed_pose(o).position)
            .sum();
        total / objects.len() as f32
    }

    /// Cíl hraní musí existovat; jinak se vezme první skupina nebo objekt.
    pub fn ensure_target(&mut self) {
        let valid = self
            .target
            .as_ref()
            .is_some_and(|t| self.session.target_exists(t));
        if !valid {
            let project = &self.session.project;
            self.target = project
                .groups
                .first()
                .map(|g| Target::Group(g.id.clone()))
                .or_else(|| {
                    project
                        .objects
                        .first()
                        .map(|o| Target::Object(o.id.clone()))
                });
        }
    }

    /// Cíle v pořadí, v jakém jsou v levém panelu: skupiny, pak objekty.
    fn step_target(&mut self, forward: bool) {
        let project = &self.session.project;
        let targets: Vec<Target> = project
            .groups
            .iter()
            .map(|g| Target::Group(g.id.clone()))
            .chain(project.objects.iter().map(|o| Target::Object(o.id.clone())))
            .collect();
        let at = targets.iter().position(|t| Some(t) == self.target.as_ref());
        if let Some(index) = neighbour(targets.len(), at, forward) {
            self.target = Some(targets[index].clone());
        }
    }

    fn step_effect(&mut self, forward: bool) {
        self.ensure_target();
        let Some(target) = self.target.clone() else {
            return;
        };
        let lead = self
            .session
            .target_material(&target)
            .and_then(|id| self.session.project.material(&id));
        let current = lead.map(|m| (m.effect, m.shader.as_deref()));
        let choices = effect_choices(&self.session);
        let at = choices.iter().position(|(c, _)| c.is(current));
        let Some(index) = neighbour(choices.len(), at, forward) else {
            return;
        };
        let choice = choices[index].0.clone();
        self.change_target(&target, |session, id| choice.apply(session, id));
        self.status = None;
    }

    /// Klávesa F1–F8: skupina v tom pořadí, v jakém stojí v seznamu cílů.
    fn pick_group(&mut self, slot: u8) {
        let Some(group) = self
            .session
            .project
            .groups
            .get(usize::from(slot).wrapping_sub(1))
        else {
            self.info(format!("Skupina číslo {slot} v projektu není."));
            return;
        };
        let name = group.name.clone();
        self.target = Some(Target::Group(group.id.clone()));
        self.info(format!("Hraju na „{name}“."));
    }

    /// Klávesa Shift+F1–F8: efekt v tom pořadí, v jakém je v mřížce.
    fn pick_effect(&mut self, slot: u8) {
        self.ensure_target();
        let Some(target) = self.target.clone() else {
            return;
        };
        let choices = effect_choices(&self.session);
        let Some((choice, name)) = choices.get(usize::from(slot).wrapping_sub(1)).cloned() else {
            self.info(format!("Efekt číslo {slot} v nabídce není."));
            return;
        };
        self.change_target(&target, |session, id| choice.apply(session, id));
        self.info(format!("Efekt „{name}“."));
    }

    /// Nahrávání živé jízdy na cíli: začne, nebo ukončí a pustí smyčku.
    fn toggle_record(&mut self) {
        let Some(target) = self.controlled() else {
            return;
        };
        if self.session.recording() == Some(&target) {
            match self.session.stop_ride() {
                Some(length) => self.info(format!(
                    "Jízda nahrána ({length:.1} s) a hraje dokola. P ji zastaví."
                )),
                None => self.info("V nahrávce nebyl jediný zásah, takže se zahodila."),
            }
            return;
        }
        let name = self.session.target_name(&target);
        match self.session.start_ride(&target) {
            Ok(()) => self.info(format!(
                "NAHRÁVÁM „{name}“: co teď uděláš, se bude opakovat. R = hotovo."
            )),
            Err(message) => self.error(message),
        }
    }

    /// Na co míří klávesy 1–9 a tlačítka pozic: v Monsteru cíl, v editoru
    /// vybraný materiál.
    /// Zásah do ovládaného materiálu cíle. Projde i do nahrávané jízdy,
    /// takže ji plní všechno, co panel nebo klávesa udělá.
    pub fn change_target(&mut self, target: &Target, apply: impl FnOnce(&mut Session, &str)) {
        match self.session.isolate(target) {
            Ok(id) => {
                let before = self.session.project.material(&id).cloned();
                apply(&mut self.session, &id);
                self.note_ride(target, before);
            }
            Err(message) => self.error(message),
        }
    }

    /// Zapíše do nahrávané jízdy rozdíl proti podobě materiálu před zásahem.
    fn note_ride(&mut self, target: &Target, before: Option<Material>) {
        if self.session.recording() != Some(target) {
            return;
        }
        let Some(before) = before else {
            return;
        };
        let after = self
            .session
            .project
            .material(&before.id)
            .cloned()
            .filter(|after| *after != before);
        let Some(after) = after else {
            return;
        };
        for change in ride_diff(&before, &after) {
            self.session.record_change(target, change);
        }
    }

    fn controlled(&self) -> Option<Target> {
        if self.view == View::Monster {
            self.target.clone()
        } else {
            self.materials.active.clone().map(Target::Material)
        }
    }

    fn open_workshop(&mut self) {
        let controlled = self.controlled();
        let material = controlled
            .as_ref()
            .and_then(|t| self.session.target_material(t));
        let Some(id) = material else {
            self.error("Nejdřív vyber materiál nebo v Monsteru efekt cíle.");
            return;
        };
        // Sdílený materiál se chová jako v editoru; skupina a objekt drží cíl.
        let target = controlled.filter(|t| !matches!(t, Target::Material(_)));
        match self.session.open_draft(&id) {
            Ok(draft) => {
                self.workshop = Some(Workshop::new(draft, self.view, target));
                self.view = View::Workshop;
                self.flying = false;
                self.status = None;
            }
            Err(message) => self.error(format!("Dílnu nejde otevřít: {message}")),
        }
    }

    /// Vrací `true`, pokud se má aplikace ukončit.
    fn apply(&mut self, action: Action) -> bool {
        // Zkratka ani tlačítko z jiné fáze nesmí upravit scénu.
        if !allowed(self.view, action) {
            return false;
        }
        // Srovnávat a tvarovat jde jen podle stojícího obrazu, takže se
        // animace nerozjíždí. Zastavit běžící nebo přetočit jde vždy.
        let fitting = self.align.is_some() || self.shaping.is_some();
        if fitting && action == Action::TogglePlay && !self.session.is_playing() {
            self.info("Teď se nerozjíždí: rohy by utekly. Zastavit a přetáčet jde.");
            return false;
        }
        match action {
            Action::NewProject | Action::OpenProject | Action::Quit => {
                // Zahodila by se i póza, která ještě není v klíči, a návrh
                // shaderu v dílně.
                if self.session.is_dirty()
                    || self.session.has_drafts()
                    || self.workshop.as_ref().is_some_and(|w| w.draft.is_changed())
                    || self.scan.as_ref().is_some_and(|s| s.draft.is_unsaved())
                {
                    self.confirm = Some(action);
                } else {
                    return self.discard_and_run(action);
                }
            }
            Action::Save => {
                self.save(false);
            }
            Action::SaveAs => {
                self.save(true);
            }
            Action::SetMode(mode) => self.session.set_mode(mode),
            Action::TogglePlay => self.session.toggle_play(),
            Action::Rewind => self.session.rewind(),
            Action::InsertKey => {
                let time = self.session.time();
                match self.session.insert_key() {
                    Some(true) => self.info(format!("Klíč v čase {time:.3} s nahrazen.")),
                    Some(false) => {
                        let time = self.session.time();
                        self.info(format!("Klíč vložen v čase {time:.3} s."));
                    }
                    None => self.error(
                        "Klíč nelze vložit: označ kostku, přepni na „Animace“ a zapni náhled animace.",
                    ),
                }
            }
            Action::DeleteKey => {
                if self.session.delete_key() {
                    self.info("Klíč smazán.");
                } else {
                    self.error("V aktuálním čase nemají označené kostky žádný klíč.");
                }
            }
            Action::PreviousKey => self.jump_to_key(false),
            Action::NextKey => self.jump_to_key(true),
            Action::ResetWorkView => self.orbit = Orbit::default(),
            Action::ViewFromProjector => {
                let projector = &self.session.project.projector;
                self.orbit = Orbit::from_projector(projector, self.scene_focus());
                self.info("Pracovní kamera stojí u projektoru. Záběr má ale vlastní – co projektor opravdu nasvítí, ukazuje fáze 2.");
            }
            Action::ToggleProjectorControl => {
                self.end_align();
                self.end_shaping();
                self.flying = !self.flying;
            }
            Action::StartOutput => match self.output.start() {
                Ok(label) => self.info(format!("Obraz svítí: {label}.")),
                Err(message) => self.error(message),
            },
            Action::FindDisplays => {
                let found = self.output.target().map(Display::label);
                let seen = self.output.seen();
                match found {
                    Some(label) => self.info(format!(
                        "{seen}. Obraz pustíš na „{label}“ tlačítkem Pustit na projektor."
                    )),
                    None => self.error(format!("{seen}. {}", crate::output::CONNECT_HINT)),
                }
            }
            Action::TryOutput => {
                self.output.blackout = false;
                self.output.wanted = Some(OutputPlace::Window);
            }
            Action::StopOutput => self.output.wanted = None,
            Action::ToggleBlackout => self.output.blackout = !self.output.blackout,
            Action::ToggleShaping => {
                if self.shaping.take().is_none() {
                    self.end_align();
                    self.flying = false;
                    self.output.pattern = false;
                    // Obraz zůstává, jak ho uživatel má: náhled animace se
                    // nevypíná, aby se při přepnutí nic nepohnulo.
                    self.shaping = Some(Shaping::default());
                    self.info(
                        "Chyť v náhledu roh krabice a táhni ho tam, kde je roh té skutečné. \
                         Protější roh zůstane na místě.",
                    );
                }
            }
            Action::ToggleAlign => {
                if self.align.is_some() {
                    self.end_align();
                } else {
                    self.end_shaping();
                    self.flying = false;
                    self.output.pattern = false;
                    // Obraz zůstává, jak ho uživatel má (viz `ToggleShaping`).
                    self.align = Some(Alignment::new(&self.session.project.projector));
                }
            }
            Action::CreateGroup => match self.session.create_group() {
                Ok(name) => self.info(format!("Vytvořena {name}.")),
                Err(message) => self.error(message),
            },
            Action::SetView(view) => {
                if view == View::Monster && self.session.project.objects.is_empty() {
                    self.error("Monster mód potřebuje aspoň jeden objekt.");
                    return false;
                }
                self.end_align();
                self.end_shaping();
                // Projektor i Monster ukazují totéž: animaci v čase.
                if matches!(view, View::Projector | View::Monster) {
                    self.session.set_mode(Mode::Animation);
                    self.session.set_preview(true);
                }
                self.flying = false;
                self.rename = None;
                self.key_drag = None;
                self.view = view;
                if view == View::Monster {
                    self.ensure_target();
                    self.status = None;
                }
            }
            Action::RecallPreset(slot) => {
                // Prázdná pozice nechá obraz beze změny.
                if let Some(target) = self.controlled() {
                    let before = self
                        .session
                        .target_material(&target)
                        .and_then(|id| self.session.project.material(&id).cloned());
                    match self.session.recall_target_preset(&target, slot) {
                        Ok(true) => self.status = None,
                        Ok(false) => {}
                        Err(message) => self.error(message),
                    }
                    self.note_ride(&target, before);
                }
            }
            Action::SavePreset(slot) => {
                if let Some(target) = self.controlled() {
                    match self.session.isolate(&target) {
                        Ok(id) => {
                            self.session.save_preset(&id, slot);
                            self.info(format!("Uloženo do pozice {slot}."));
                        }
                        Err(message) => self.error(message),
                    }
                }
            }
            Action::DeletePreset(slot) => {
                if let Some(target) = self.controlled() {
                    match self.session.isolate(&target) {
                        Ok(id) => self.session.delete_preset(&id, slot),
                        Err(message) => self.error(message),
                    }
                }
            }
            Action::RecallLook(slot) => {
                // Prázdná pozice nechá obraz i výběr beze změny.
                if self.session.recall_look(slot) {
                    self.looks.selected = slot;
                    self.status = None;
                }
            }
            Action::CaptureLook => match self.session.capture_look(Some(self.looks.selected)) {
                Ok(slot) => {
                    self.looks.selected = slot;
                    self.info(format!(
                        "Vzhled zachycen do pozice {slot}. Úpravy do něj půjdou, až ho vyvoláš."
                    ));
                }
                Err(message) => self.error(message),
            },
            Action::UpdateLook(slot) => {
                if self.session.update_look(slot) {
                    self.info(format!("Vzhled {slot} aktualizován."));
                }
            }
            Action::DeleteLook(slot) => {
                self.session.delete_look(slot);
                self.info(format!("Vzhled {slot} smazán."));
            }
            Action::OpenWorkshop => self.open_workshop(),
            Action::CloseWorkshop => {
                if let Some(workshop) = &mut self.workshop {
                    if workshop.draft.is_changed() {
                        workshop.confirm_leave = true;
                    } else {
                        self.view = workshop.back;
                        self.workshop = None;
                    }
                }
            }
            Action::OpenShaderFile => self.open_shader_file(),
            Action::ImportShaders => self.import_shader_files(),
            Action::OpenScan => self.open_scan(),
            Action::CloseScan => self.close_scan(),
            Action::ScanAddPhotos => self.pick_photos(false),
            Action::ScanReplacePhoto => self.pick_photos(true),
            Action::ScanBuild => {
                if let Some(scan) = &mut self.scan {
                    scan.build();
                }
            }
            Action::ScanApply => self.apply_scan(),
            Action::ScanSaveModel => self.save_scan_model(),
            Action::ScanExport(kind) => self.export_scan(kind),
            Action::AddEffect => {
                if let Some(workshop) = &mut self.workshop {
                    workshop.note = match self.session.add_effect(&mut workshop.draft) {
                        Ok(name) => format!(
                            "Přidáno do efektů: {name}. Vybereš ho v Monster módu nebo u materiálu."
                        ),
                        Err(message) => message,
                    };
                }
            }
            Action::TryDraft => {
                if let Some(workshop) = &mut self.workshop {
                    workshop.note = if workshop.draft.try_compile() {
                        "Náhled odpovídá kódu v editoru.".into()
                    } else {
                        "Chyba v kódu; náhled ukazuje poslední funkční verzi.".into()
                    };
                }
            }
            Action::ApplyDraft => {
                if let Some(workshop) = &mut self.workshop
                    && let Some(target) = workshop.target.clone()
                {
                    workshop.note = match self.session.apply_draft_to(&mut workshop.draft, &target)
                    {
                        Ok(()) => format!(
                            "Použito jen na „{}“. Shader: {}.",
                            self.session.target_name(&target),
                            workshop.draft.name
                        ),
                        Err(message) => message,
                    };
                } else if let Some(workshop) = &mut self.workshop {
                    let material = workshop.draft.material.clone();
                    let places = self.session.material_places(&material);
                    if !workshop.draft.preview_is_current() {
                        workshop.note = "Kód se od náhledu liší. Nejdřív ho vyzkoušej.".into();
                    } else if places.len() > 1 {
                        workshop.choose_place = Some(places);
                    } else {
                        workshop.apply(&mut self.session, &material);
                    }
                }
            }
            // Při úpravě tvaru se mění krabice, takže musí jít vrátit i ty.
            Action::Undo if self.view == View::Projector && self.shaping.is_none() => {
                if !self.session.undo_projector() {
                    self.info("Ve fázi Projektor jde vrátit jen změny projektoru.");
                }
            }
            Action::Redo if self.view == View::Projector && self.shaping.is_none() => {
                if !self.session.redo_projector() {
                    self.info("Ve fázi Projektor jde zopakovat jen změny projektoru.");
                }
            }
            Action::Undo if self.view == View::Monster => {
                if !self.session.undo_live() {
                    self.info("V Monster módu jde vrátit jen změny vzhledu.");
                }
            }
            Action::Redo if self.view == View::Monster => {
                if !self.session.redo_live() {
                    self.info("V Monster módu jde zopakovat jen změny vzhledu.");
                }
            }
            Action::StepTarget(forward) => self.step_target(forward),
            Action::StepEffect(forward) => self.step_effect(forward),
            Action::PickGroup(slot) => self.pick_group(slot),
            Action::PickEffect(slot) => self.pick_effect(slot),
            Action::ToggleRecord => self.toggle_record(),
            Action::ToggleRideLoop => {
                if let Some(target) = self.controlled() {
                    if self.session.ride(&target).is_none() {
                        self.info("Na tomhle cíli zatím není co přehrát; nahraj jízdu (R).");
                    } else {
                        let playing = !self.session.ride_playing(&target);
                        self.session.play_ride(&target, playing);
                        self.info(if playing {
                            "Smyčka hraje."
                        } else {
                            "Smyčka stojí; cíl je zpátky, jaký byl před jízdou."
                        });
                    }
                }
            }
            Action::DeleteRide => {
                if let Some(target) = self.controlled() {
                    self.session.delete_ride(&target);
                    self.info("Nahrávka smazána.");
                }
            }
            Action::Undo => {
                if !self.session.undo() {
                    self.info("Není co vrátit.");
                }
            }
            Action::Redo => {
                if !self.session.redo() {
                    self.info("Není co zopakovat.");
                }
            }
            Action::AddObject(shape) => {
                if let Err(message) = self.session.add_object(shape) {
                    self.error(message);
                }
            }
            Action::Duplicate => match self.session.duplicate_selection() {
                Ok(count) => self.info(format!("Zkopírováno objektů: {count}.")),
                Err(message) => self.error(message),
            },
            Action::DeleteObjects => match self.session.remove_selection() {
                Ok(count) => self.info(format!("Smazáno objektů: {count}. Vrátí je Ctrl+Z.")),
                Err(message) => self.error(message),
            },
            Action::ResetProjector => {
                let resolution = self.session.project.projector.resolution;
                self.session.project.projector = Projector {
                    resolution,
                    ..Project::default().projector
                };
            }
        }
        false
    }

    fn end_align(&mut self) {
        self.align = None;
    }

    fn end_shaping(&mut self) {
        self.shaping = None;
    }

    fn jump_to_key(&mut self, forward: bool) {
        let now = self.session.time();
        let mut times = self.session.selection_key_times().into_iter();
        let target = if forward {
            times.find(|t| *t > now + 0.0005)
        } else {
            times.rfind(|t| *t < now - 0.0005)
        };
        if let Some(time) = target {
            self.session.pause();
            self.session.seek(time);
        }
    }
}

/// Index souseda v kruhovém seznamu; bez výchozí polohy první nebo poslední.
fn neighbour(len: usize, at: Option<usize>, forward: bool) -> Option<usize> {
    if len == 0 {
        return None;
    }
    Some(match (at, forward) {
        (Some(i), true) => (i + 1) % len,
        (Some(i), false) => (i + len - 1) % len,
        (None, true) => 0,
        (None, false) => len - 1,
    })
}

/// Smí se akce v této fázi provést? Objekty, klíče a skupiny se upravují jen
/// ve fázi Scéna a animace, projektor jen ve fázi Projektor.
pub fn allowed(view: View, action: Action) -> bool {
    match action {
        Action::SetMode(_)
        | Action::InsertKey
        | Action::DeleteKey
        | Action::PreviousKey
        | Action::NextKey
        | Action::ResetWorkView
        | Action::ViewFromProjector
        | Action::CreateGroup
        | Action::AddObject(_)
        | Action::Duplicate
        | Action::DeleteObjects => view == View::Work,
        Action::RecallPreset(_) | Action::SavePreset(_) | Action::DeletePreset(_) => {
            matches!(view, View::Work | View::Monster)
        }
        Action::ResetProjector
        | Action::ToggleProjectorControl
        | Action::ToggleAlign
        | Action::ToggleShaping => view == View::Projector,
        Action::StepTarget(_)
        | Action::StepEffect(_)
        | Action::PickGroup(_)
        | Action::PickEffect(_)
        | Action::ToggleRecord
        | Action::ToggleRideLoop
        | Action::DeleteRide => view == View::Monster,
        _ => true,
    }
}

/// Nativní dialog, který patří hlavnímu oknu: zůstane nad ním, okno se po dobu
/// jeho zobrazení chová jako zablokované a dialog se nemůže schovat za ně.
fn file_dialog(window: Option<&RawHandleWrapper>) -> rfd::FileDialog {
    let dialog = rfd::FileDialog::new().add_filter("Projekt TMS (*.json)", &["json"]);
    attached(dialog, window)
}

pub fn attached(mut dialog: rfd::FileDialog, window: Option<&RawHandleWrapper>) -> rfd::FileDialog {
    if let Some(window) = window {
        // SAFETY: voláno jen ze systému `run`, který běží na hlavním vlákně
        // (`NonSendMarker`), jak to platforma pro práci s oknem vyžaduje.
        let handle = unsafe { window.get_handle() };
        dialog = dialog.set_parent(&handle);
    }
    // Pokud aplikace běží ze složky repozitáře, začni u ukázek.
    // `canonicalize` na Windows přidává prefix `\\?\`, kterému dialog nerozumí.
    match std::path::absolute("examples") {
        Ok(path) if path.is_dir() => dialog.set_directory(path),
        _ => dialog,
    }
}

pub fn close_requests(
    mut requests: MessageReader<WindowCloseRequested>,
    mut editor: ResMut<Editor>,
    main: Single<Entity, With<PrimaryWindow>>,
) {
    if requests.read().filter(|r| r.window == *main).count() > 0 {
        editor.queue.push(Action::Quit);
    }
}

/// Vykoná frontu akcí. `NonSendMarker` drží systém na hlavním vlákně kvůli
/// nativním dialogům.
pub fn run(
    _main_thread: NonSendMarker,
    mut editor: ResMut<Editor>,
    mut exit: MessageWriter<AppExit>,
    mut window: Single<(&mut Window, &RawHandleWrapper), With<PrimaryWindow>>,
) {
    let (window, raw_handle) = &mut *window;
    editor.window = Some((*raw_handle).clone());
    if let Some((action, save_first)) = editor.confirmed.take()
        && (!save_first || editor.save(false))
        && editor.discard_and_run(action)
    {
        exit.write(AppExit::Success);
    }
    for action in std::mem::take(&mut editor.queue) {
        if editor.apply(action) {
            exit.write(AppExit::Success);
        }
    }
    let marker = if editor.session.is_dirty() { " *" } else { "" };
    let title = format!("TMS – {}{marker}", editor.file_name());
    if window.title != title {
        window.title = title;
    }
}

pub fn playback(time: Res<Time>, mut editor: ResMut<Editor>) {
    // Efekty běží i při pozastavené animační ose.
    if !editor.session.project.materials.is_empty() {
        editor.session.tick_effects(time.delta_secs_f64());
    }
    if editor.session.is_playing() {
        editor.session.tick(time.delta_secs_f64());
    }
    if let Some(workshop) = &mut editor.workshop {
        workshop.tick(time.delta_secs_f64());
    }
    editor.dex.tick(time.delta_secs_f64());
    // Rozbor hudby jednou za snímek; shadery si pak vezmou poslední stav.
    editor.audio.step(time.delta_secs_f64());
    // Nahrávání i smyčky jízd běží nezávisle na animační ose.
    editor.session.tick_rides(time.delta_secs_f64());
}

/// Co se na materiálu změnilo, jako zásahy do nahrávky. Přepnutý efekt si
/// nese i nové hodnoty, takže se smyčkou dosadí přesně tak, jak byly.
fn ride_diff(before: &Material, after: &Material) -> Vec<Change> {
    let mut moves = Vec::new();
    if before.effect != after.effect || before.shader != after.shader {
        moves.push(Change::Effect {
            effect: after.effect,
            shader: after.shader.clone(),
        });
    }
    for (key, value) in &after.params {
        if before.params.get(key) != Some(value) {
            moves.push(Change::Number {
                key: key.clone(),
                value: *value,
            });
        }
    }
    for (key, value) in &after.colors {
        if before.colors.get(key) != Some(value) {
            moves.push(Change::Color {
                key: key.clone(),
                value: *value,
            });
        }
    }
    if (before.color, before.background) != (after.color, after.background) {
        moves.push(Change::Pattern {
            color: after.color,
            background: after.background,
        });
    }
    moves
}

#[cfg(test)]
mod tests {
    use super::{Action, Editor, View, allowed};

    #[test]
    fn arrows_flip_effects_and_targets_and_undo_returns_them() {
        let mut editor = Editor {
            view: View::Monster,
            ..Editor::default()
        };
        editor.ensure_target();
        let first = editor.target.clone();
        editor.apply(Action::StepEffect(true));
        let painted = editor.session.project.clone();
        editor.session.commit_history();
        editor.apply(Action::StepEffect(true));
        assert_ne!(editor.session.project, painted);
        editor.session.commit_history();
        editor.apply(Action::Undo);
        assert_eq!(editor.session.project, painted);

        editor.apply(Action::StepTarget(true));
        assert_ne!(editor.target, first);
        editor.apply(Action::StepTarget(false));
        assert_eq!(editor.target, first);
    }

    #[test]
    fn aligning_keeps_the_picture_and_ends_with_the_phase() {
        let mut editor = Editor::default();
        editor.apply(Action::ToggleAlign);
        assert!(editor.align.is_none(), "jen ve fázi Projektor");
        editor.apply(Action::SetView(View::Projector));
        editor.apply(Action::ToggleAlign);
        // Přepnutí obrazem nehne: náhled animace zůstane zapnutý.
        assert!(editor.align.is_some() && editor.session.preview());
        // Rozjet animaci ale nejde, rohy by utekly.
        editor.apply(Action::TogglePlay);
        assert!(!editor.session.is_playing());
        editor.apply(Action::SetView(View::Monster));
        assert!(editor.align.is_none() && editor.session.preview());
        editor.apply(Action::TogglePlay);
        assert!(editor.session.is_playing());
    }

    #[test]
    fn shaping_keeps_the_picture_and_lets_a_running_animation_stop() {
        let mut editor = Editor::default();
        editor.apply(Action::SetView(View::Projector));
        editor.apply(Action::TogglePlay);
        assert!(editor.session.is_playing());
        editor.apply(Action::ToggleShaping);
        // Obraz zůstává, jak byl, i s běžící animací.
        assert!(editor.shaping.is_some());
        assert!(editor.session.preview() && editor.session.is_playing());
        editor.apply(Action::TogglePlay);
        assert!(!editor.session.is_playing(), "zastavit jde");
        editor.apply(Action::TogglePlay);
        assert!(!editor.session.is_playing(), "rozjet ne");
        editor.apply(Action::ToggleShaping);
        assert!(editor.shaping.is_none() && editor.session.preview());
    }

    #[test]
    fn the_pads_play_and_the_ride_records_what_they_do() {
        let mut editor = Editor::default();
        editor.apply(Action::SetView(View::Monster));
        editor.apply(Action::PickEffect(2));
        let target = editor.target.clone().expect("cíl");
        let effect = |editor: &Editor| {
            let id = editor.session.target_material(&target).unwrap();
            editor.session.project.material(&id).unwrap().effect
        };
        let second = effect(&editor);

        // Nahrávání zapsalo, co pady udělaly.
        editor.apply(Action::ToggleRecord);
        assert_eq!(editor.session.recording(), Some(&target));
        editor.apply(Action::PickEffect(4));
        assert_ne!(effect(&editor), second);
        editor.session.tick_rides(0.5);
        editor.apply(Action::PickEffect(2));
        editor.apply(Action::ToggleRecord);
        assert_eq!(editor.session.recording(), None);
        let ride = editor.session.ride(&target).expect("nahrávka");
        assert!(ride.moves.len() >= 2, "{:?}", ride.moves);
        assert!(editor.session.ride_playing(&target));

        // Smyčka dosadí zpátky efekt ze začátku jízdy.
        editor.session.tick_rides(0.2);
        assert_ne!(effect(&editor), second);
        editor.apply(Action::ToggleRideLoop);
        assert!(!editor.session.ride_playing(&target));
        editor.apply(Action::DeleteRide);
        assert!(editor.session.ride(&target).is_none());
        assert!(editor.session.project.validate().is_ok());
    }

    #[test]
    fn scene_edits_are_impossible_outside_the_scene_phase() {
        for view in [View::Projector, View::Monster, View::Workshop, View::Scan] {
            for action in [Action::DeleteObjects, Action::InsertKey, Action::Duplicate] {
                assert!(!allowed(view, action), "{view:?} {action:?}");
            }
        }
        assert!(allowed(View::Work, Action::DeleteObjects));
        assert!(!allowed(View::Monster, Action::ResetProjector));
        assert!(!allowed(View::Projector, Action::RecallPreset(1)));
        assert!(allowed(View::Monster, Action::RecallPreset(1)));
    }
}
