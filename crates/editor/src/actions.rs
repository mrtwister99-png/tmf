//! Stav editoru a pojmenované akce. Tlačítka i klávesové zkratky jen řadí
//! akce do fronty; budoucí vstupy (gamepad) mohou používat stejnou cestu.

use std::path::Path;

use bevy::ecs::system::NonSendMarker;
use bevy::prelude::*;
use bevy::window::{PrimaryWindow, RawHandleWrapper, WindowCloseRequested};
use tms_core::camera::Orbit;
use tms_core::{Draft, Mode, Place, Project, Session, Shape};

use crate::looks_ui::LookPanel;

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
    ToggleProjectorControl,
    CreateGroup,
    ResetProjector,
    SetView(View),
    /// Přepne pozici materiálu, který ovládají posuvníky.
    RecallPreset(u8),
    SavePreset(u8),
    DeletePreset(u8),
    /// Zobrazí vzhled v dané pozici (klávesa i tlačítko).
    RecallLook(u8),
    CaptureLook,
    UpdateLook(u8),
    DeleteLook(u8),
    DetachLook,
    /// Otevře shader aktivního materiálu v dílně.
    OpenWorkshop,
    CloseWorkshop,
    TryDraft,
    ApplyDraft,
    Undo,
    Redo,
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
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RenameTarget {
    Object(String),
    Group(String),
}

/// Rozepsané přejmenování v seznamu objektů.
pub struct Rename {
    pub target: RenameTarget,
    pub text: String,
    /// Pole ještě nedostalo fokus.
    pub focus: bool,
}

/// Záložka pravého panelu.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Projector,
    Material,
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
    /// Čeká se na rozhodnutí o neuloženém návrhu.
    pub confirm_leave: bool,
    /// Materiál je na více místech: kam shader použít.
    pub choose_place: Option<Vec<Place>>,
    /// Výsledek poslední akce pro uživatele.
    pub note: String,
}

impl Workshop {
    fn new(draft: Draft, back: View) -> Self {
        Self {
            draft,
            back,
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
    pub tab: Tab,
    pub materials: MaterialPanel,
    pub view: View,
    pub workshop: Option<Workshop>,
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
        if matches!(self.view, View::Monster | View::Workshop) {
            self.view = View::Work;
        }
        self.workshop = None;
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

    /// Vrací `true`, pokud se má aplikace ukončit.
    fn apply(&mut self, action: Action) -> bool {
        match action {
            Action::NewProject | Action::OpenProject | Action::Quit => {
                // Zahodila by se i póza, která ještě není v klíči, a návrh
                // shaderu v dílně.
                if self.session.is_dirty()
                    || self.session.has_drafts()
                    || self.workshop.as_ref().is_some_and(|w| w.draft.is_changed())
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
            Action::ToggleProjectorControl => {
                self.flying = !self.flying;
                if self.flying {
                    self.view = View::Projector;
                }
            }
            Action::CreateGroup => match self.session.create_group() {
                Ok(name) => self.info(format!("Vytvořena {name}.")),
                Err(message) => self.error(message),
            },
            Action::SetView(view) => {
                if view == View::Monster {
                    if self.materials.active.is_none() && self.session.project.looks.is_empty() {
                        self.tab = Tab::Material;
                        self.error(
                            "Monster mód potřebuje materiál. Vytvoř ho vpravo v záložce Materiál.",
                        );
                        return false;
                    }
                    // Aby šla mezerníkem spustit animace kostek.
                    self.session.set_mode(Mode::Animation);
                    self.session.set_preview(true);
                    self.status = None;
                }
                if view != View::Projector {
                    self.flying = false;
                }
                self.view = view;
            }
            Action::RecallPreset(slot) => {
                // Prázdná pozice nechá obraz beze změny.
                if let Some(id) = self.materials.active.clone()
                    && self.session.recall_preset(&id, slot)
                {
                    self.status = None;
                }
            }
            Action::SavePreset(slot) => {
                if let Some(id) = self.materials.active.clone() {
                    self.session.save_preset(&id, slot);
                    self.info(format!("Uloženo do pozice {slot}."));
                }
            }
            Action::DeletePreset(slot) => {
                if let Some(id) = self.materials.active.clone() {
                    self.session.delete_preset(&id, slot);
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
            Action::DetachLook => self.session.detach_look(),
            Action::OpenWorkshop => {
                let Some(id) = self.materials.active.clone() else {
                    return false;
                };
                match self.session.open_draft(&id) {
                    Ok(draft) => {
                        self.workshop = Some(Workshop::new(draft, self.view));
                        self.view = View::Workshop;
                        self.flying = false;
                        self.status = None;
                    }
                    Err(message) => self.error(format!("Dílnu nejde otevřít: {message}")),
                }
            }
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
                if let Some(workshop) = &mut self.workshop {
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
                self.session.project.projector = Project::default().projector;
            }
        }
        false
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

/// Nativní dialog, který patří hlavnímu oknu: zůstane nad ním, okno se po dobu
/// jeho zobrazení chová jako zablokované a dialog se nemůže schovat za ně.
fn file_dialog(window: Option<&RawHandleWrapper>) -> rfd::FileDialog {
    let mut dialog = rfd::FileDialog::new().add_filter("Projekt TMS (*.json)", &["json"]);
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
) {
    if requests.read().count() > 0 {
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
}
