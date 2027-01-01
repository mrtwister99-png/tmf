//! Stav editoru nad projektem: výběr, skupiny, materiály, režim, čas a přehrávání.
//! Do souboru se ukládá pouze [`Project`].

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use glam::Vec3;

use crate::draft::Draft;
use crate::look::{Appearance, LOOK_SLOTS, Look, Surface};
use crate::material::{Effect, Face, Material, PALETTE, SPEED};
use crate::math::{Pose, Xform};
use crate::project::{
    Group, MAX_DURATION_S, MAX_GROUPS, MAX_MATERIAL_GROUPS, MAX_MATERIALS, MAX_MESHES, MAX_OBJECTS,
    MAX_POSITION, MAX_ROTATION_DEG, MAX_SCALE, MAX_SHADERS, MIN_DURATION_S, MIN_SCALE,
    MaterialGroup, Object, Project, ProjectError, Shape,
};
use crate::scan::{Anchor, ScanDraft, ScanMeshAsset, ScannedMesh, export};
use crate::shader::{self, ParamSpec, ShaderAsset, with_controls};
use crate::target::Target;
use crate::timeline::{self, quantize, same_time};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Úprava základní (fyzické) polohy.
    Layout,
    /// Úprava pózy relativní k základu a práce s klíči.
    Animation,
}

/// Společná úprava více objektů vůči stavu, ve kterém se úprava začala.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GroupDelta {
    /// Posun všech o stejný vektor.
    pub position: [f32; 3],
    /// Otočení každého kolem vlastního středu.
    pub rotation_deg: [f32; 3],
    /// Změna velikosti každého v procentech jeho vlastní velikosti
    /// (0 = beze změny, 100 = dvojnásobek, −50 = polovina).
    pub size_percent: f32,
}

impl GroupDelta {
    pub fn apply(&self, start: &Xform) -> Xform {
        let factor = 1.0 + self.size_percent / 100.0;
        let add = |a: [f32; 3], b: [f32; 3], limit: f32| {
            std::array::from_fn(|i| (a[i] + b[i]).clamp(-limit, limit))
        };
        Xform {
            position: add(start.position, self.position, MAX_POSITION),
            rotation_deg: add(start.rotation_deg, self.rotation_deg, MAX_ROTATION_DEG),
            scale: start
                .scale
                .map(|s| (s * factor).clamp(MIN_SCALE, MAX_SCALE)),
        }
    }

    fn approx_eq(&self, other: &GroupDelta) -> bool {
        let close = |a: f32, b: f32| (a - b).abs() < 6e-4;
        (0..3).all(|i| {
            close(self.position[i], other.position[i])
                && close(self.rotation_deg[i], other.rotation_deg[i])
        }) && close(self.size_percent, other.size_percent)
    }
}

/// Rozpracovaná skupinová úprava; neukládá se.
#[derive(Debug)]
struct GroupEdit {
    mode: Mode,
    time_s: f64,
    start: Vec<(String, Xform)>,
    delta: GroupDelta,
}

/// Přípona, kterou k druhu přidává sama aplikace.
fn generated_suffix(rest: &str) -> bool {
    rest.is_empty()
        || rest.starts_with(" · ")
        || rest.starts_with(" – ")
        || rest.strip_prefix(' ').is_some_and(|r| {
            r.split(' ')
                .next()
                .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
        })
}

/// Jedno místo, kde je materiál přiřazený.
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub object: String,
    pub face: Option<Face>,
    pub label: String,
}

/// Po kolika periodách se fáze efektu opakuje. Celé číslo, takže pruhy i
/// kruhy navazují; náhodné bubliny se opakují po stejném počtu buněk.
const PHASE_PERIOD: f64 = 1024.0;

/// Nejvyšší počet kroků Zpět.
const MAX_HISTORY: usize = 200;

/// Projekt a aktivní vzhled v jednom kroku historie.
type Step = (Project, Option<u8>);

#[derive(Debug)]
pub struct Session {
    pub project: Project,
    /// Stav naposledy uložený / otevřený, pro zjištění neuložených změn.
    saved: Project,
    path: Option<PathBuf>,
    /// ID označených objektů v pořadí označení.
    selection: Vec<String>,
    group_edit: Option<GroupEdit>,
    mode: Mode,
    /// Zda se v režimu animace aplikuje animace na kostky.
    preview: bool,
    time_s: f64,
    playing: bool,
    /// Upravené pózy, které ještě nejsou v klíči (ID objektu → relativní
    /// póza). Zůstávají i po změně času, dokud je uživatel nevloží nebo
    /// nezahodí. Neukládají se.
    drafts: BTreeMap<String, Xform>,
    /// Pózy, které zahodil krok Zpět. Krok Vpřed je vrátí, dokud nepřijde
    /// novější úprava. Neukládají se.
    discarded: BTreeMap<String, Xform>,
    /// Vyvolaný vzhled, do kterého se ukládají úpravy materiálů scény.
    active: Option<u8>,
    /// Fáze efektu každého materiálu v periodách (0..1). Neukládá se a běží
    /// nezávisle na animační ose.
    phases: BTreeMap<String, f64>,
    /// Čas efektů v sekundách pro vlastní shadery. Neukládá se.
    clock: f64,
    /// Stavy projektu pro Zpět a Znovu.
    undo: Vec<Step>,
    redo: Vec<Step>,
    /// Stav po posledním zapsaném kroku historie.
    committed: Step,
    /// Geometrie modelů podle ID. Zůstává i po smazání, aby fungovalo Zpět.
    mesh_data: BTreeMap<String, Arc<ScannedMesh>>,
    /// Probíhající nahrávání živé jízdy. Neukládá se.
    pub(crate) recording: Option<Recording>,
    /// Běžící smyčky. Neukládají se.
    pub(crate) running: Vec<Running>,
}

/// Probíhající nahrávání: na čem, jak dlouho a jak cíl vypadal předtím.
#[derive(Debug)]
pub(crate) struct Recording {
    pub(crate) target: Target,
    pub(crate) time_s: f64,
    /// Ovládaný materiál cíle před začátkem jízdy; po zastavení smyčky se
    /// vrátí, ať po představení zůstane projekt, jaký byl.
    pub(crate) baseline: Material,
}

/// Přehrávaná jízda: kde je ve smyčce a jak cíl vypadal před spuštěním.
#[derive(Debug)]
pub(crate) struct Running {
    pub(crate) target: Target,
    pub(crate) time_s: f64,
    /// Index zásahu, který přijde na řadu.
    pub(crate) next: usize,
    /// Ovládaný materiál cíle, jak vypadal před spuštěním; po zastavení se
    /// vrátí, aby po představení zůstal projekt, jaký byl.
    pub(crate) baseline: Material,
}

impl Default for Session {
    fn default() -> Self {
        Self::with_project(Project::default(), None)
    }
}

impl Session {
    fn with_project(project: Project, path: Option<PathBuf>) -> Self {
        Self {
            saved: project.clone(),
            committed: (project.clone(), None),
            undo: Vec::new(),
            redo: Vec::new(),
            project,
            path,
            selection: Vec::new(),
            group_edit: None,
            mode: Mode::Layout,
            preview: true,
            time_s: 0.0,
            playing: false,
            drafts: BTreeMap::new(),
            discarded: BTreeMap::new(),
            active: None,
            phases: BTreeMap::new(),
            clock: 0.0,
            recording: None,
            running: Vec::new(),
            mesh_data: BTreeMap::new(),
        }
    }

    // --- soubor -----------------------------------------------------------

    pub fn new_project(&mut self) {
        *self = Self::default();
    }

    /// Načte a zvaliduje soubor; aktivní projekt nahradí jen při úspěchu.
    pub fn open(&mut self, path: &Path) -> Result<(), ProjectError> {
        let mut project = Project::load(path)?;
        project.add_controls();
        let mut mesh_data = BTreeMap::new();
        let folder = path.parent().unwrap_or(Path::new(""));
        for asset in &project.meshes {
            let data = std::fs::read(folder.join(&asset.glb_path))
                .map_err(|e| ProjectError::Io(e.to_string()))?;
            let mesh = export::read_glb(&data)
                .map_err(|e| ProjectError::Invalid(format!("model „{}“: {e}", asset.name)))?;
            mesh_data.insert(asset.id.clone(), Arc::new(mesh));
        }
        *self = Self::with_project(project, Some(path.to_path_buf()));
        self.mesh_data = mesh_data;
        self.active = if self.project.materials.iter().any(|m| m.preset.is_some()) {
            None
        } else {
            self.matching_look()
        };
        self.committed.1 = self.active;
        Ok(())
    }

    pub fn save_as(&mut self, path: &Path) -> Result<(), ProjectError> {
        self.commit_history();
        self.project.validate()?;
        // Nejdřív modely: projekt nesmí ukazovat na soubor, který není.
        self.write_meshes(path)?;
        self.project.save(path)?;
        self.saved = self.project.clone();
        self.path = Some(path.to_path_buf());
        Ok(())
    }

    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    pub fn is_dirty(&self) -> bool {
        self.project != self.saved
    }

    // --- historie ----------------------------------------------------------

    /// Zapíše dosud nezapsané změny jako jeden krok Zpět. Pozice ani vzhledy
    /// se tím nepřepisují. Editor to volá, jakmile uživatel pustí myš a
    /// klávesy, takže celé tažení posuvníku je jediný krok.
    pub fn commit_history(&mut self) {
        // Při nahrávání a přehrávání jízdy se projekt mění několikrát za
        // vteřinu; historie by se zaplnila zásahy smyčky a Zpět by přestalo
        // dávat smysl. Celá jízda je proto jeden krok (viz `ride`).
        if self.recording.is_some() || !self.running.is_empty() {
            return;
        }
        if self.project == self.committed.0 {
            return;
        }
        let current = (self.project.clone(), self.active);
        let previous = std::mem::replace(&mut self.committed, current);
        self.undo.push(previous);
        if self.undo.len() > MAX_HISTORY {
            self.undo.remove(0);
        }
        self.redo.clear();
        self.discarded.clear();
    }

    pub fn can_undo(&self) -> bool {
        !self.drafts.is_empty() || !self.undo.is_empty() || self.project != self.committed.0
    }

    pub fn can_redo(&self) -> bool {
        let any = !self.redo.is_empty() || !self.discarded.is_empty();
        any && self.project == self.committed.0
    }

    /// Nejdřív zahodí pózy bez klíče (jsou to nejnovější úpravy), teprve
    /// potom vrací kroky projektu.
    pub fn undo(&mut self) -> bool {
        if !self.drafts.is_empty() {
            // Krok Vpřed je vrátí, dokud je nepřebije novější úprava.
            self.discarded = std::mem::take(&mut self.drafts);
            self.group_edit = None;
            return true;
        }
        self.commit_history();
        let Some(previous) = self.undo.pop() else {
            return false;
        };
        let current = (self.project.clone(), self.active);
        self.redo.push(current);
        self.restore(previous);
        true
    }

    /// Zpět ve fázi Projektor: vrátí jen krok, který měnil výhradně projektor,
    /// takže odtud nejde omylem vrátit úpravu objektů ani materiálů.
    pub fn undo_projector(&mut self) -> bool {
        self.commit_history();
        let only = self
            .undo
            .last()
            .is_some_and(|step| self.differs_in_projector(step));
        if !only {
            return false;
        }
        let Some(previous) = self.undo.pop() else {
            return false;
        };
        self.redo.push(self.committed.clone());
        self.project = previous.0.clone();
        self.committed = previous;
        true
    }

    pub fn redo_projector(&mut self) -> bool {
        self.commit_history();
        let only = self
            .redo
            .last()
            .is_some_and(|step| self.differs_in_projector(step));
        if !only {
            return false;
        }
        let Some(next) = self.redo.pop() else {
            return false;
        };
        self.undo.push(self.committed.clone());
        self.project = next.0.clone();
        self.committed = next;
        true
    }

    fn differs_in_projector(&self, (project, _): &Step) -> bool {
        let mut other = project.clone();
        other.projector = self.project.projector.clone();
        other == self.project && project.projector != self.project.projector
    }

    /// Zpět v Monster módu: vrátí jen krok, který měnil vzhled (materiály,
    /// shadery, vzhledy), takže při hraní nejde omylem vrátit stavbu scény.
    /// Pózy bez klíče zůstávají.
    pub fn undo_live(&mut self) -> bool {
        self.commit_history();
        if !self
            .undo
            .last()
            .is_some_and(|step| self.differs_in_look(step))
        {
            return false;
        }
        let Some(previous) = self.undo.pop() else {
            return false;
        };
        self.redo.push(self.committed.clone());
        self.restore_look(previous);
        true
    }

    pub fn redo_live(&mut self) -> bool {
        self.commit_history();
        if !self
            .redo
            .last()
            .is_some_and(|step| self.differs_in_look(step))
        {
            return false;
        }
        let Some(next) = self.redo.pop() else {
            return false;
        };
        self.undo.push(self.committed.clone());
        self.restore_look(next);
        true
    }

    /// Obnoví krok, který měnil jen vzhled: čas i přehrávání běží dál.
    fn restore_look(&mut self, step: Step) {
        self.project = step.0.clone();
        self.active = step.1;
        self.committed = step;
    }

    /// Liší se krok od současnosti jen materiály, shadery, vzhledy a tím,
    /// který materiál má který povrch?
    fn differs_in_look(&self, (project, _): &Step) -> bool {
        let mut other = project.clone();
        if other.objects.len() != self.project.objects.len() {
            return false;
        }
        other.materials = self.project.materials.clone();
        other.shaders = self.project.shaders.clone();
        other.looks = self.project.looks.clone();
        for (object, now) in other.objects.iter_mut().zip(&self.project.objects) {
            object.material = now.material.clone();
            object.face_materials = now.face_materials.clone();
        }
        other == self.project
    }

    pub fn redo(&mut self) -> bool {
        self.commit_history();
        // Zahozené pózy byly nejnovější úprava, takže se vracejí naposled.
        if self.redo.is_empty() {
            if self.discarded.is_empty() {
                return false;
            }
            self.drafts = std::mem::take(&mut self.discarded);
            return true;
        }
        let Some(next) = self.redo.pop() else {
            return false;
        };
        let current = (self.project.clone(), self.active);
        self.undo.push(current);
        self.restore(next);
        true
    }

    /// Obnoví krok historie a uvede stav editoru do souladu s ním.
    fn restore(&mut self, (project, active): Step) {
        self.project = project;
        self.active = active;
        self.committed = (self.project.clone(), active);
        self.pause();
        let selection = std::mem::take(&mut self.selection);
        self.set_selection(selection);
        self.group_edit = None;
        self.time_s = self.time_s.min(self.project.clip.duration_s);
    }

    // --- objekty -----------------------------------------------------------

    fn free_object_id(&self) -> String {
        (1..)
            .map(|n| format!("object-{n}"))
            .find(|id| self.project.object(id).is_none())
            .unwrap_or_default()
    }

    fn free_object_name(&self, base: &str) -> String {
        let taken = |name: &str| self.project.objects.iter().any(|o| o.name == name);
        (1..)
            .map(|n| format!("{base} {n}"))
            .find(|name| !taken(name))
            .unwrap_or_default()
    }

    fn room_for(&self, count: usize) -> Result<(), String> {
        if self.project.objects.len() + count > MAX_OBJECTS {
            return Err(format!("Objektů může být nejvýše {MAX_OBJECTS}."));
        }
        Ok(())
    }

    /// Přidá bílou kostku nebo kouli na podlahu vpravo od ostatních a označí ji.
    pub fn add_object(&mut self, shape: Shape) -> Result<(), String> {
        self.room_for(1)?;
        let rightmost = self
            .project
            .objects
            .iter()
            .map(|o| o.base.position[0])
            .reduce(f32::max);
        let x = rightmost.map_or(0.0, |x| (x + 1.2).min(MAX_POSITION));
        let base_name = match shape {
            Shape::Cube => "Krychle",
            Shape::Sphere => "Koule",
            Shape::Mesh => return Err("Model se přidává ze Scan dílny.".into()),
            Shape::Cylinder => "Válec",
            Shape::Cone => "Kužel",
            Shape::Pyramid => "Jehlan",
            Shape::Pyramid3 => "Trojboký jehlan",
        };
        let object = Object {
            id: self.free_object_id(),
            name: self.free_object_name(base_name),
            shape,
            base: Xform::at(x, 0.5, 0.0),
            keys: Vec::new(),
            material: None,
            face_materials: BTreeMap::new(),
            mesh: None,
        };
        let id = object.id.clone();
        self.project.objects.push(object);
        self.select_only(&id);
        Ok(())
    }

    /// Zkopíruje označené objekty včetně klíčů a materiálů. Kopie posune
    /// vedle originálů (vzájemné rozestupy zůstanou) a označí je. Kopie celé
    /// skupiny tvoří novou skupinu.
    pub fn duplicate_selection(&mut self) -> Result<usize, String> {
        let originals: Vec<Object> = self.selected_objects().cloned().collect();
        if originals.is_empty() {
            return Err("Nejdřív označ, co chceš duplikovat.".into());
        }
        self.room_for(originals.len())?;
        let xs = originals.iter().map(|o| o.base.position[0]);
        let span = xs.clone().reduce(f32::max).unwrap_or(0.0) - xs.reduce(f32::min).unwrap_or(0.0);
        let shift = span + 1.1;
        let group_name = self.selected_group().map(|g| g.name.clone());

        let mut copies = Vec::new();
        for mut copy in originals {
            copy.id = self.free_object_id();
            let wanted = format!("{} – kopie", copy.name);
            copy.name = if self.project.objects.iter().any(|o| o.name == wanted) {
                self.free_object_name(&wanted)
            } else {
                wanted
            };
            copy.base.position[0] = (copy.base.position[0] + shift).min(MAX_POSITION);
            copies.push(copy.id.clone());
            self.project.objects.push(copy);
        }
        let count = copies.len();
        self.set_selection(copies);
        if let Some(name) = group_name
            && self.create_group().is_ok()
            && let Some(group) = self.project.groups.last_mut()
        {
            group.name = format!("{name} – kopie");
        }
        Ok(count)
    }

    /// Smaže označené objekty. Aspoň jeden objekt musí zůstat.
    pub fn remove_selection(&mut self) -> Result<usize, String> {
        let doomed = std::mem::take(&mut self.selection);
        let count = doomed.len();
        if count == 0 {
            return Err("Nejdřív označ, co chceš smazat.".into());
        }
        if count >= self.project.objects.len() {
            self.selection = doomed;
            return Err("Ve scéně musí zůstat aspoň jeden objekt.".into());
        }
        self.project.objects.retain(|o| !doomed.contains(&o.id));
        self.drafts.retain(|id, _| !doomed.contains(id));
        for group in &mut self.project.groups {
            group.members.retain(|m| !doomed.contains(m));
        }
        self.project.groups.retain(|g| !g.members.is_empty());
        for look in &mut self.project.looks {
            look.surfaces.retain(|s| !doomed.contains(&s.object));
        }
        Ok(count)
    }

    /// Přejmenuje objekt; prázdný název se ignoruje.
    pub fn rename_object(&mut self, id: &str, name: &str) {
        if !name.trim().is_empty()
            && let Some(object) = self.project.object_mut(id)
        {
            object.name = name.trim().to_owned();
        }
    }

    // --- režim a čas ------------------------------------------------------

    pub fn mode(&self) -> Mode {
        self.mode
    }

    /// Přepnutí režimu zastaví přehrávání; volba stejného režimu nic nedělá.
    pub fn set_mode(&mut self, mode: Mode) {
        if mode != self.mode {
            self.pause();
            self.mode = mode;
        }
    }

    pub fn preview(&self) -> bool {
        self.preview
    }

    pub fn set_preview(&mut self, preview: bool) {
        if !preview {
            self.pause();
        }
        self.preview = preview;
    }

    pub fn time(&self) -> f64 {
        self.time_s
    }

    pub fn is_playing(&self) -> bool {
        self.playing
    }

    /// Přesune čas.
    pub fn seek(&mut self, time_s: f64) {
        if !time_s.is_finite() {
            return;
        }
        self.time_s = quantize(time_s.clamp(0.0, self.project.clip.duration_s));
    }

    pub fn play(&mut self) {
        if self.mode != Mode::Animation {
            return;
        }
        if !self.project.clip.looping && self.time_s >= self.project.clip.duration_s {
            self.time_s = 0.0;
        }
        self.preview = true;
        self.playing = true;
    }

    pub fn pause(&mut self) {
        if self.playing {
            self.playing = false;
            self.time_s = quantize(self.time_s);
        }
    }

    pub fn toggle_play(&mut self) {
        if self.playing {
            self.pause();
        } else {
            self.play();
        }
    }

    pub fn rewind(&mut self) {
        self.seek(0.0);
    }

    /// Posune přehrávání o `dt` sekund.
    pub fn tick(&mut self, dt: f64) {
        if !self.playing {
            return;
        }
        let duration = self.project.clip.duration_s;
        let next = self.time_s + dt.max(0.0);
        if self.project.clip.looping {
            self.time_s = next.rem_euclid(duration);
        } else if next >= duration {
            self.time_s = duration;
            self.playing = false;
        } else {
            self.time_s = next;
        }
    }

    /// Nastaví délku klipu. Odmítne zkrácení, které by odřízlo klíče.
    pub fn set_duration(&mut self, duration_s: f64) -> Result<(), String> {
        if !duration_s.is_finite() || !(MIN_DURATION_S..=MAX_DURATION_S).contains(&duration_s) {
            return Err(format!(
                "Délka klipu musí být {MIN_DURATION_S}–{MAX_DURATION_S} s."
            ));
        }
        let duration_s = quantize(duration_s);
        let latest = self
            .project
            .objects
            .iter()
            .filter_map(|o| o.keys.last().map(|k| (o, k.time_s)))
            .max_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((object, time)) = latest
            && time > duration_s
        {
            return Err(format!(
                "Klip nelze zkrátit na {duration_s} s: objekt „{}“ má klíč v čase {time} s. \
                 Nejdřív tento klíč smaž.",
                object.name
            ));
        }
        self.project.clip.duration_s = duration_s;
        if self.time_s > duration_s {
            self.seek(duration_s);
        }
        Ok(())
    }

    // --- výběr a skupiny --------------------------------------------------

    pub fn selection(&self) -> &[String] {
        &self.selection
    }

    pub fn is_selected(&self, id: &str) -> bool {
        self.selection.iter().any(|s| s == id)
    }

    pub fn selected_objects(&self) -> impl Iterator<Item = &Object> {
        self.selection
            .iter()
            .filter_map(|id| self.project.object(id))
    }

    /// Nahradí výběr; neznámá a opakovaná ID se přeskočí.
    pub fn set_selection(&mut self, ids: impl IntoIterator<Item = String>) {
        let mut selection: Vec<String> = Vec::new();
        for id in ids {
            if self.project.object(&id).is_some() && !selection.contains(&id) {
                selection.push(id);
            }
        }
        self.selection = selection;
    }

    pub fn select_only(&mut self, id: &str) {
        self.set_selection([id.to_owned()]);
    }

    pub fn toggle_selected(&mut self, id: &str) {
        if self.is_selected(id) {
            self.selection.retain(|s| s != id);
        } else if self.project.object(id).is_some() {
            self.selection.push(id.to_owned());
        }
    }

    pub fn clear_selection(&mut self) {
        self.selection.clear();
    }

    /// Skupina, jejíž členové jsou přesně právě označené objekty.
    pub fn selected_group(&self) -> Option<&Group> {
        self.project.groups.iter().find(|g| {
            g.members.len() == self.selection.len() && g.members.iter().all(|m| self.is_selected(m))
        })
    }

    pub fn select_group(&mut self, group_id: &str) {
        if let Some(group) = self.project.groups.iter().find(|g| g.id == group_id) {
            let members = group.members.clone();
            self.set_selection(members);
        }
    }

    /// Vytvoří skupinu z označených objektů (aspoň dvou). Objekty se přesunou
    /// z dosavadních skupin a vyprázdněné skupiny zaniknou.
    pub fn create_group(&mut self) -> Result<String, String> {
        if self.selection.len() < 2 {
            return Err("Pro skupinu označ aspoň dva objekty.".into());
        }
        if let Some(group) = self.selected_group() {
            return Err(format!("Tyto objekty už tvoří skupinu „{}“.", group.name));
        }
        // Pořadí členů podle pořadí objektů v projektu.
        let members: Vec<String> = self
            .project
            .objects
            .iter()
            .filter(|o| self.is_selected(&o.id))
            .map(|o| o.id.clone())
            .collect();
        for group in &mut self.project.groups {
            group.members.retain(|m| !members.contains(m));
        }
        self.project.groups.retain(|g| !g.members.is_empty());
        if self.project.groups.len() >= MAX_GROUPS {
            return Err(format!("Skupin může být nejvýše {MAX_GROUPS}."));
        }
        let number = (1..)
            .find(|n| {
                let id = format!("group-{n}");
                let name = format!("Skupina {n}");
                self.project
                    .groups
                    .iter()
                    .all(|g| g.id != id && g.name != name)
            })
            .unwrap_or_default();
        let name = format!("Skupina {number}");
        self.project.groups.push(Group {
            id: format!("group-{number}"),
            name: name.clone(),
            members,
        });
        Ok(name)
    }

    /// Zruší skupinu; objekty zůstanou.
    pub fn remove_group(&mut self, group_id: &str) {
        self.project.groups.retain(|g| g.id != group_id);
    }

    /// Přejmenuje skupinu.
    pub fn rename_group(&mut self, group_id: &str, name: String) {
        if let Some(group) = self.project.groups.iter_mut().find(|g| g.id == group_id) {
            group.name = name;
        }
    }

    // --- skupinová úprava -------------------------------------------------

    /// Platná rozpracovaná úprava: stejný výběr, režim i čas a objekty od té
    /// doby nikdo jiný nezměnil.
    fn current_group_edit(&self) -> Option<&GroupEdit> {
        self.group_edit.as_ref().filter(|edit| {
            edit.mode == self.mode
                && same_time(edit.time_s, self.time_s)
                && edit.start.len() == self.selection.len()
                && edit
                    .start
                    .iter()
                    .zip(&self.selection)
                    .all(|((id, start), selected)| {
                        id == selected
                            && self
                                .editable_values(id)
                                .is_some_and(|now| now.approx_eq(&edit.delta.apply(start)))
                    })
        })
    }

    /// Hodnoty, které mají skupinové ovládací prvky právě ukazovat.
    pub fn group_delta(&self) -> GroupDelta {
        self.current_group_edit()
            .map(|e| e.delta)
            .unwrap_or_default()
    }

    /// Upraví všechny označené objekty. V rozmístění mění základ, v animaci
    /// zapisuje klíče v aktuálním čase.
    pub fn set_group_delta(&mut self, delta: GroupDelta) {
        if !self.can_edit() || self.selection.is_empty() || delta.approx_eq(&self.group_delta()) {
            return;
        }
        let start = match self.current_group_edit() {
            Some(edit) => edit.start.clone(),
            None => self
                .selection
                .iter()
                .filter_map(|id| Some((id.clone(), self.editable_values(id)?)))
                .collect(),
        };
        for (id, values) in &start {
            self.set_values(id, delta.apply(values));
        }
        self.group_edit = Some(GroupEdit {
            mode: self.mode,
            time_s: self.time_s,
            start,
            delta,
        });
    }

    // --- materiály --------------------------------------------------------

    /// Kopie pokračuje ve stejné fázi, ať vzor neposkočí.
    pub(crate) fn copy_phase(&mut self, from: &str, to: &str) {
        let phase = self.phase(from);
        self.phases.insert(to.to_owned(), phase);
    }

    pub(crate) fn free_material_name(&self, wanted: &str) -> String {
        let taken = |name: &str| self.project.materials.iter().any(|m| m.name == name);
        if !taken(wanted) {
            return wanted.to_owned();
        }
        (2..)
            .map(|n| format!("{wanted} {n}"))
            .find(|name| !taken(name))
            .unwrap_or_default()
    }

    fn free_material_id(&self) -> String {
        (1..)
            .map(|n| format!("material-{n}"))
            .find(|id| {
                self.project.material(id).is_none()
                    && self.project.looks.iter().all(|l| l.material(id).is_none())
            })
            .unwrap_or_default()
    }

    fn push_material(&mut self, material: Material) -> Result<String, String> {
        if self.project.materials.len() >= MAX_MATERIALS {
            return Err(format!("Materiálů může být nejvýše {MAX_MATERIALS}."));
        }
        let id = material.id.clone();
        self.project.materials.push(material);
        Ok(id)
    }

    /// Vytvoří novou variantu efektu Pruhy a vrátí její ID.
    pub fn add_material(&mut self) -> Result<String, String> {
        let name = self.free_material_name("Pruhy");
        let mut material = Material::stripes(self.free_material_id(), name);
        material.color = PALETTE[self.project.materials.len() % PALETTE.len()];
        self.push_material(material)
    }

    /// Nezávislá kopie uložené podoby materiálu (bez přiřazení).
    pub fn duplicate_material(&mut self, id: &str) -> Result<String, String> {
        let mut copy = self
            .project
            .material(id)
            .cloned()
            .ok_or("Materiál neexistuje.")?;
        copy.name = self.free_material_name(&format!("{} – kopie", copy.name));
        copy.id = self.free_material_id();
        copy.local = None;
        // Kopie začne vypadat stejně jako originál právě teď.
        for def in self.project.param_specs(&copy) {
            let value = self.param(id, &def.key);
            copy.params.insert(def.key, value);
        }
        let new_id = self.push_material(copy)?;
        self.copy_phase(id, &new_id);
        Ok(new_id)
    }

    /// Smaže materiál a jeho přiřazení; dotčené plochy se vrátí k předchozí
    /// vrstvě (materiál kostky, jinak bílá).
    pub fn remove_material(&mut self, id: &str) {
        self.project.materials.retain(|m| m.id != id);
        for object in &mut self.project.objects {
            if object.material.as_deref() == Some(id) {
                object.material = None;
            }
            object.face_materials.retain(|_, m| m != id);
        }
        self.phases.remove(id);
    }

    // --- skupiny materiálů -------------------------------------------------

    /// Nová přihrádka v seznamu materiálů. Vrací její ID.
    pub fn add_material_group(&mut self) -> Result<String, String> {
        if self.project.material_groups.len() >= MAX_MATERIAL_GROUPS {
            return Err(format!(
                "Skupin materiálů může být nejvýše {MAX_MATERIAL_GROUPS}."
            ));
        }
        let id = (1..)
            .map(|n| format!("mgroup-{n}"))
            .find(|id| self.project.material_group(id).is_none())
            .unwrap_or_default();
        let taken = |name: &str| self.project.material_groups.iter().any(|g| g.name == name);
        let name = (1..)
            .map(|n| format!("Skupina {n}"))
            .find(|name| !taken(name))
            .unwrap_or_default();
        self.project.material_groups.push(MaterialGroup {
            id: id.clone(),
            name,
        });
        Ok(id)
    }

    /// Prázdný název se nepřijme; stejný jako jiná skupina taky ne, aby šly
    /// od sebe rozeznat.
    pub fn rename_material_group(&mut self, id: &str, name: &str) {
        let name = name.trim();
        let clash = self
            .project
            .material_groups
            .iter()
            .any(|g| g.id != id && g.name == name);
        if name.is_empty() || clash {
            return;
        }
        if let Some(group) = self.project.material_groups.iter_mut().find(|g| g.id == id) {
            group.name = name.to_owned();
        }
    }

    /// Zruší přihrádku. Materiály v ní zůstanou, jen bez skupiny.
    pub fn remove_material_group(&mut self, id: &str) {
        self.project.material_groups.retain(|g| g.id != id);
        for material in &mut self.project.materials {
            if material.group.as_deref() == Some(id) {
                material.group = None;
            }
        }
    }

    /// Přesune materiál do skupiny; `None` znamená bez skupiny.
    pub fn set_material_group(&mut self, material: &str, group: Option<&str>) {
        let known = group.is_none_or(|id| self.project.material_group(id).is_some());
        if !known {
            return;
        }
        if let Some(material) = self.project.materials.iter_mut().find(|m| m.id == material) {
            material.group = group.map(str::to_owned);
        }
    }

    /// Materiály v dané přihrádce (`None` = bez skupiny) v pořadí seznamu.
    pub fn materials_in_group(&self, group: Option<&str>) -> Vec<&Material> {
        self.project
            .materials
            .iter()
            .filter(|m| m.group.as_deref() == group)
            .collect()
    }

    /// Přiřadí materiál celým označeným kostkám. Přepsání stěn zůstanou.
    pub fn assign_material(&mut self, id: &str) {
        if self.project.material(id).is_none() {
            return;
        }
        for selected in &self.selection {
            if let Some(object) = self.project.object_mut(selected) {
                object.material = Some(id.to_owned());
            }
        }
    }

    /// Nastaví (`Some`) nebo odebere (`None`) materiál celého povrchu
    /// označených objektů. Přepsání stěn zůstanou.
    pub fn set_surface_material(&mut self, id: Option<&str>) {
        if id.is_some_and(|id| self.project.material(id).is_none()) {
            return;
        }
        for selected in self.selection.clone() {
            if let Some(object) = self.project.object_mut(&selected) {
                object.material = id.map(str::to_owned);
            }
        }
    }

    /// Nastaví (`Some`) nebo odebere (`None`) přepsání jedné stěny u všech
    /// označených krychlí.
    pub fn set_selection_face(&mut self, face: Face, id: Option<&str>) {
        for selected in self.selection.clone() {
            self.set_face_material(&selected, face, id);
        }
    }

    /// Vrátí označeným kostkám bílý vzhled včetně všech stěn.
    pub fn clear_materials(&mut self) {
        for selected in &self.selection {
            if let Some(object) = self.project.object_mut(selected) {
                object.material = None;
                object.face_materials.clear();
            }
        }
    }

    /// Přepíše (`Some`) nebo odebere přepsání (`None`) jedné stěny.
    pub fn set_face_material(&mut self, object_id: &str, face: Face, id: Option<&str>) {
        if id.is_some_and(|id| self.project.material(id).is_none()) {
            return;
        }
        let Some(object) = self.project.object_mut(object_id) else {
            return;
        };
        if !object.shape.faces().contains(&face) {
            return;
        }
        match id {
            Some(id) => object.face_materials.insert(face, id.to_owned()),
            None => object.face_materials.remove(&face),
        };
    }

    /// Kde je materiál použit: (název kostky, celá kostka, přepsané stěny).
    pub fn material_usage(&self, id: &str) -> Vec<(String, bool, Vec<Face>)> {
        self.project
            .objects
            .iter()
            .filter_map(|o| {
                let whole = o.material.as_deref() == Some(id);
                let faces: Vec<Face> = o
                    .face_materials
                    .iter()
                    .filter(|(_, m)| *m == id)
                    .map(|(f, _)| *f)
                    .collect();
                (whole || !faces.is_empty()).then(|| (o.name.clone(), whole, faces))
            })
            .collect()
    }

    // --- živé parametry a fáze efektů --------------------------------------

    /// Hodnota parametru, která se právě vykresluje.
    pub fn param(&self, id: &str, key: &str) -> f32 {
        self.shown_material(id)
            .map_or(0.0, |m| m.default_value(key))
    }

    /// Zásah posuvníkem: změní živý výsledek na materiálu (uloží se s
    /// projektem a jde vrátit). Pozice a vzhledy nepřepisuje.
    pub fn set_param(&mut self, id: &str, key: &str, value: f32) {
        let def = self.param_spec(id, key);
        let Some(material) = self.project.material_mut(id) else {
            return;
        };
        if let Some(def) = def
            && value.is_finite()
        {
            material
                .params
                .insert(key.to_owned(), value.clamp(def.min, def.max));
        }
    }

    /// Posune fáze efektů. Volá se stále, i když animační osa stojí.
    /// Fáze se přičítá po krocích, takže změna rychlosti nezpůsobí skok.
    pub fn tick_effects(&mut self, dt: f64) {
        if dt.is_nan() || dt <= 0.0 {
            return;
        }
        self.clock = (self.clock + dt).rem_euclid(PHASE_PERIOD);
        let ids: Vec<(String, bool)> = self
            .shown_materials()
            .iter()
            .map(|m| {
                // Vlastní shader bez parametru „speed“ má fázi = čas.
                let timed = m.effect == Effect::Custom && !m.params.contains_key(SPEED);
                (m.id.clone(), timed)
            })
            .collect();
        for (id, timed) in ids {
            let rate = if timed {
                1.0
            } else {
                f64::from(self.param(&id, SPEED))
            };
            let phase = self.phases.entry(id).or_insert(0.0);
            *phase = (*phase + rate * dt).rem_euclid(PHASE_PERIOD);
        }
    }

    /// Čas efektů v sekundách (běží stejně jako fáze).
    pub fn effect_time(&self) -> f64 {
        self.clock
    }

    fn param_spec(&self, id: &str, key: &str) -> Option<ParamSpec> {
        let material = self.project.material(id)?;
        self.project
            .param_specs(material)
            .into_iter()
            .find(|p| p.key == key)
    }

    pub fn phase(&self, id: &str) -> f64 {
        self.phases.get(id).copied().unwrap_or(0.0)
    }

    // --- pozice materiálu ---------------------------------------------------

    /// Liší se materiál od pozice, do které míří „Aktualizovat“?
    pub fn preset_modified(&self, id: &str) -> bool {
        self.project.material(id).is_some_and(|m| {
            m.preset
                .and_then(|slot| m.preset_at(slot))
                .is_some_and(|p| m.snapshot(p.slot) != *p)
        })
    }

    /// Název, který jen říká druh („Pruhy 7“, „Pruhy 7 · Koule 1“), jde s
    /// druhem. Vlastní název („Modré čelo“) zůstane.
    pub(crate) fn follow_name(&mut self, id: &str) {
        let Some(material) = self.project.material(id) else {
            return;
        };
        let kind = self
            .project
            .effect_label(material.effect, material.shader.as_deref());
        let name = material.name.clone();
        // Nejdelší shoda, ať „Kolečka – vlastní“ není „Kolečka“ s příponou.
        let rest = Effect::ALL
            .iter()
            .map(|e| e.label())
            .chain(self.project.shaders.iter().map(|s| s.name.as_str()))
            .filter_map(|label| name.strip_prefix(label))
            .filter(|rest| generated_suffix(rest))
            .min_by_key(|rest| rest.len());
        let Some(rest) = rest else {
            return;
        };
        let taken = |wanted: &str| {
            self.project
                .materials
                .iter()
                .any(|m| m.id != id && m.name == wanted)
        };
        let mut wanted = format!("{kind}{rest}");
        if taken(&wanted) {
            // Číslo je obsazené: vzít nejbližší volné, zbytek názvu nechat.
            let tail = rest.trim_start_matches(|c: char| c == ' ' || c.is_ascii_digit());
            let tail = if tail.is_empty() {
                String::new()
            } else {
                format!(" {tail}")
            };
            wanted = (2..)
                .map(|n| format!("{kind} {n}{tail}"))
                .find(|n| !taken(n))
                .unwrap_or_default();
        }
        if let Some(material) = self.project.material_mut(id) {
            material.name = wanted;
        }
    }

    /// Změní efekt materiálu; parametry dostanou výchozí hodnoty nového.
    pub fn set_effect(&mut self, id: &str, effect: Effect) {
        let Some(material) = self.project.material_mut(id) else {
            return;
        };
        if material.effect != effect {
            material.effect = effect;
            material.params = effect.default_params();
            if let Some((color, background)) = effect.theme() {
                material.color = color;
                material.background = background;
            }
            material.shader = None;
            material.colors.clear();
            self.follow_name(id);
        }
    }

    /// Výslovné „Uložit“ / „Aktualizovat“: zapíše současnou podobu do pozice.
    pub fn save_preset(&mut self, id: &str, slot: u8) {
        if !(1..=LOOK_SLOTS).contains(&slot) {
            return;
        }
        self.commit_history();
        let Some(material) = self.project.material_mut(id) else {
            return;
        };
        let current = material.snapshot(slot);
        material.presets.retain(|p| p.slot != slot);
        material.presets.push(current);
        material.presets.sort_by_key(|p| p.slot);
        material.preset = Some(slot);
        self.commit_history();
    }

    /// Přepne materiál na uloženou pozici. Prázdná pozice neudělá nic. Vzhled
    /// sestavy se tím odpojí, aby ho přepínání materiálu nepřepsalo.
    pub fn recall_preset(&mut self, id: &str, slot: u8) -> bool {
        let exists = |s: &Self| {
            s.project
                .material(id)
                .and_then(|m| m.preset_at(slot))
                .is_some()
        };
        if !exists(self) {
            return false;
        }
        self.commit_history();
        self.active = None;
        let clean = !self.is_dirty();
        // Podoba, která není v žádné pozici, musí jít vrátit.
        let keep_undo = self
            .project
            .material(id)
            .is_some_and(|m| !m.presets.iter().any(|p| m.snapshot(p.slot) == *p));
        let Some(material) = self.project.material_mut(id) else {
            return false;
        };
        let Some(preset) = material.preset_at(slot).cloned() else {
            return false;
        };
        material.apply(&preset);
        material.preset = Some(slot);
        self.follow_name(id);
        if clean {
            self.saved = self.project.clone();
        }
        let current = (self.project.clone(), self.active);
        if keep_undo && current.0 != self.committed.0 {
            let previous = std::mem::replace(&mut self.committed, current);
            self.undo.push(previous);
            self.redo.clear();
        } else {
            self.committed = current;
        }
        true
    }

    /// Smaže pozici; materiál vypadá dál stejně a ostatní čísla zůstanou.
    pub fn delete_preset(&mut self, id: &str, slot: u8) {
        self.commit_history();
        if let Some(material) = self.project.material_mut(id) {
            material.presets.retain(|p| p.slot != slot);
            if material.preset == Some(slot) {
                material.preset = None;
            }
        }
    }

    // --- vlastní shadery ----------------------------------------------------

    /// Nasadí na materiál shader, který už v projektu je. Hodnoty se stejným
    /// jménem zůstanou.
    pub fn set_shader(&mut self, id: &str, shader_id: &str) {
        let Some(asset) = self.project.shader(shader_id) else {
            return;
        };
        let Ok((numbers, colors)) = crate::shader::declarations(&asset.source) else {
            return;
        };
        let Some(material) = self.project.material_mut(id) else {
            return;
        };
        if material.shader.as_deref() == Some(shader_id) {
            return;
        }
        material.params = numbers
            .iter()
            .map(|p| {
                let value = material.params.get(&p.key).copied().unwrap_or(p.default);
                (p.key.clone(), value.clamp(p.min, p.max))
            })
            .collect();
        material.colors = colors
            .iter()
            .map(|c| {
                let value = material.colors.get(&c.key).copied().unwrap_or(c.default);
                (c.key.clone(), value)
            })
            .collect();
        if let Some(first) = colors.first() {
            material.color = material.colors[&first.key];
        }
        material.effect = Effect::Custom;
        material.shader = Some(shader_id.to_owned());
        self.follow_name(id);
    }

    /// Barva deklarovaná shaderem; první z nich je i barva materiálu v seznamech.
    pub fn set_color(&mut self, id: &str, key: &str, value: [u8; 3]) {
        let first = self
            .project
            .material(id)
            .map(|m| self.project.color_specs(m))
            .and_then(|c| c.into_iter().next())
            .is_some_and(|c| c.key == key);
        let Some(material) = self.project.material_mut(id) else {
            return;
        };
        if let Some(color) = material.colors.get_mut(key) {
            *color = value;
            if first {
                material.color = value;
            }
        }
    }

    /// Smí se shader upravit na místě, aniž se změní něco jiného než tento
    /// materiál (a vyvolaný vzhled, do kterého se jeho úpravy stejně ukládají)?
    fn shader_is_private(&self, shader_id: &str, material_id: &str) -> bool {
        let same = |s: &Option<String>| s.as_deref() == Some(shader_id);
        let others = self.project.materials.iter().all(|m| {
            let presets = m
                .presets
                .iter()
                .filter(|p| m.id != material_id || Some(p.slot) != m.preset)
                .any(|p| same(&p.shader));
            (m.id == material_id || !same(&m.shader)) && !presets
        });
        let looks = self
            .project
            .looks
            .iter()
            .filter(|l| Some(l.slot) != self.active)
            .all(|l| l.materials.iter().all(|m| !same(&m.shader)));
        others && looks
    }

    fn free_shader_name(&self, wanted: &str) -> String {
        let taken = |name: &str| self.project.shaders.iter().any(|s| s.name == name);
        if !taken(wanted) {
            return wanted.to_owned();
        }
        (2..)
            .map(|n| format!("{wanted} {n}"))
            .find(|name| !taken(name))
            .unwrap_or_default()
    }

    /// Přidá shadery ze souborů rovnou do efektů projektu, bez dílny.
    /// Scéna, materiály ani dílna se nemění. Celá dávka je jeden krok
    /// historie. Vrací přidaná jména a důvody u těch, které neprošly.
    pub fn import_shaders(&mut self, files: &[(String, String)]) -> (Vec<String>, Vec<String>) {
        let (mut added, mut skipped) = (Vec::new(), Vec::new());
        self.commit_history();
        for (name, source) in files {
            match self.import_shader(name, source) {
                Ok(name) => added.push(name),
                Err(message) => skipped.push(message),
            }
        }
        self.commit_history();
        (added, skipped)
    }

    /// Jeden soubor; chyba popisuje, proč se do efektů nedostal.
    fn import_shader(&mut self, name: &str, source: &str) -> Result<String, String> {
        let wanted = match name.trim() {
            "" => "Shader",
            name => name,
        };
        // Stejná úprava textu jako při otevření souboru v dílně.
        let text = source.trim_start_matches('\u{feff}').replace("\r\n", "\n");
        let text = with_controls(&text).unwrap_or(text);
        let compiled = shader::compile(&text).map_err(|e| format!("{wanted} – {e}"))?;
        if let Some(same) = self
            .project
            .shaders
            .iter()
            .find(|s| s.source == compiled.source)
        {
            return Err(format!(
                "{wanted} – stejný kód už je v efektech „{}“.",
                same.name
            ));
        }
        if self.project.shaders.len() >= MAX_SHADERS {
            return Err(format!(
                "{wanted} – shaderů může být nejvýše {MAX_SHADERS}."
            ));
        }
        let asset = ShaderAsset {
            id: (1..)
                .map(|n| format!("shader-{n}"))
                .find(|id| self.project.shader(id).is_none())
                .unwrap_or_default(),
            name: self.free_shader_name(wanted),
            source: compiled.source,
        };
        let name = asset.name.clone();
        self.project.shaders.push(asset);
        Ok(name)
    }

    /// „Přidat efekt“: ověřená verze návrhu přibude do seznamu efektů jako
    /// nová položka. Scéna ani jiné shadery se nemění. Vrací jméno efektu.
    pub fn add_effect(&mut self, draft: &mut Draft) -> Result<String, String> {
        if !draft.preview_is_current() {
            return Err("Kód se od náhledu liší. Nejdřív ho vyzkoušej.".into());
        }
        // Kód bez vlastního ovládání dostane obecné posuvníky.
        if let Some(source) = with_controls(&draft.compiled.source) {
            draft.text = source;
            draft.try_compile();
        }
        let wanted = match draft.name.trim() {
            "" => "Shader",
            name => name,
        };
        let source = &draft.compiled.source;
        if self
            .project
            .shaders
            .iter()
            .any(|s| s.name == wanted && &s.source == source)
        {
            return Err(format!("Efekt „{wanted}“ už v seznamu je."));
        }
        if self.project.shaders.len() >= MAX_SHADERS {
            return Err(format!("Shaderů může být nejvýše {MAX_SHADERS}."));
        }
        let asset = ShaderAsset {
            id: (1..)
                .map(|n| format!("shader-{n}"))
                .find(|id| self.project.shader(id).is_none())
                .unwrap_or_default(),
            name: self.free_shader_name(wanted),
            source: source.clone(),
        };
        let (id, name) = (asset.id.clone(), asset.name.clone());
        self.commit_history();
        self.project.shaders.push(asset);
        self.commit_history();
        draft.name.clone_from(&name);
        draft.mark_applied(draft.material.clone(), id);
        Ok(name)
    }

    /// „Použít na materiál“: přenese ověřenou verzi návrhu do scény. Odmítne
    /// se, pokud se text od posledního funkčního náhledu změnil. Animace, čas,
    /// klíče ani kamery se nemění.
    pub fn apply_draft(&mut self, draft: &mut Draft, material_id: &str) -> Result<(), String> {
        if !draft.preview_is_current() {
            return Err("Kód se od náhledu liší. Nejdřív ho vyzkoušej.".into());
        }
        if self.project.material(material_id).is_none() {
            return Err("Materiál už neexistuje.".into());
        }
        self.commit_history();
        let wanted = match draft.name.trim() {
            "" => "Shader".to_owned(),
            name => name.to_owned(),
        };
        let existing = draft
            .asset
            .as_deref()
            .and_then(|id| self.project.shader(id))
            .cloned();
        let unchanged = existing
            .as_ref()
            .is_some_and(|a| a.source == draft.compiled.source && a.name == wanted);
        let shader_id = match existing {
            Some(a) if unchanged || self.shader_is_private(&a.id, material_id) => a.id,
            _ => {
                if self.project.shaders.len() >= MAX_SHADERS {
                    return Err(format!("Shaderů může být nejvýše {MAX_SHADERS}."));
                }
                (1..)
                    .map(|n| format!("shader-{n}"))
                    .find(|id| self.project.shader(id).is_none())
                    .unwrap_or_default()
            }
        };
        let keeps_name = self
            .project
            .shader(&shader_id)
            .is_some_and(|a| a.name == wanted);
        let name = if keeps_name {
            wanted
        } else {
            self.free_shader_name(&wanted)
        };
        let asset = ShaderAsset {
            id: shader_id.clone(),
            name: name.clone(),
            source: draft.compiled.source.clone(),
        };
        match self.project.shaders.iter_mut().find(|s| s.id == shader_id) {
            Some(old) => *old = asset,
            None => self.project.shaders.push(asset),
        }
        let Some(material) = self.project.material_mut(material_id) else {
            return Err("Materiál už neexistuje.".into());
        };
        material.effect = Effect::Custom;
        material.shader = Some(shader_id.clone());
        material.mapping = draft.mapping;
        material.params = draft.values.clone();
        material.colors = draft.colors.clone();
        if let Some(first) = draft.compiled.colors.first() {
            material.color = draft.colors[&first.key];
        }
        self.follow_name(material_id);
        draft.name = name;
        draft.mark_applied(material_id.to_owned(), shader_id);
        self.commit_history();
        Ok(())
    }

    /// Jednotlivá přiřazení materiálu: celý povrch objektu nebo jedna stěna.
    pub fn material_places(&self, id: &str) -> Vec<Place> {
        let mut places = Vec::new();
        for object in &self.project.objects {
            let place = |face: Option<Face>| Place {
                object: object.id.clone(),
                face,
                label: format!(
                    "{}: {}",
                    object.name,
                    face.map_or("celý povrch", Face::label)
                ),
            };
            if object.material.as_deref() == Some(id) {
                places.push(place(None));
            }
            places.extend(
                object
                    .face_materials
                    .iter()
                    .filter(|(_, m)| *m == id)
                    .map(|(f, _)| place(Some(*f))),
            );
        }
        places
    }

    /// Samostatná kopie materiálu jen pro jedno přiřazení.
    pub fn split_material(&mut self, id: &str, place: &Place) -> Result<String, String> {
        let copy = self.duplicate_material(id)?;
        if let Some(object) = self.project.object_mut(&place.object) {
            match place.face {
                Some(face) => {
                    object.face_materials.insert(face, copy.clone());
                }
                None => object.material = Some(copy.clone()),
            }
        }
        Ok(copy)
    }

    // --- vzhledy -----------------------------------------------------------

    /// Vyvolaný vzhled, pokud překrývá scénu.
    pub fn shown_materials(&self) -> &[Material] {
        &self.project.materials
    }

    pub fn shown_material(&self, id: &str) -> Option<&Material> {
        self.project.material(id)
    }

    fn shown_surface(&self, object: &Object) -> Surface {
        Surface {
            object: object.id.clone(),
            material: object.material.clone(),
            faces: object.face_materials.clone(),
        }
    }

    /// Podoba stěny pro vykreslení a ID materiálu (pro parametry a fázi).
    pub fn shown_face(&self, object: &Object, face: Face) -> Option<(String, Appearance)> {
        let id = object.face_material(face)?;
        let material = self.project.material(id)?;
        Some((id.to_owned(), Appearance::from(material)))
    }

    /// To, co je právě vidět, ve tvaru vzhledu.
    fn current_look(&self, slot: u8, name: String) -> Look {
        let surfaces: Vec<Surface> = self
            .project
            .objects
            .iter()
            .map(|o| self.shown_surface(o))
            .collect();
        let used = |id: &String| {
            surfaces
                .iter()
                .any(|s| s.material.as_ref() == Some(id) || s.faces.values().any(|face| face == id))
        };
        let mut materials: Vec<Material> = Vec::new();
        for material in &self.project.materials {
            if used(&material.id) && materials.iter().all(|m| m.id != material.id) {
                let mut copy = material.without_presets();
                for def in self.project.param_specs(&copy) {
                    let value = self.param(&material.id, &def.key);
                    copy.params.insert(def.key, value);
                }
                materials.push(copy);
            }
        }
        materials.sort_by(|a, b| a.id.cmp(&b.id));
        Look {
            slot,
            name,
            materials,
            surfaces,
        }
    }

    pub fn first_free_slot(&self) -> Option<u8> {
        (1..=LOOK_SLOTS).find(|slot| self.project.look(*slot).is_none())
    }

    fn put_look(&mut self, look: Look) {
        let slot = look.slot;
        self.project.looks.retain(|l| l.slot != slot);
        self.project.looks.push(look);
        self.project.looks.sort_by_key(|l| l.slot);
    }

    /// Pozice, jejíž obsah odpovídá tomu, co je vidět.
    fn matching_look(&self) -> Option<u8> {
        self.project
            .looks
            .iter()
            .find(|look| {
                self.current_look(look.slot, look.name.clone())
                    .same_content(look)
            })
            .map(|look| look.slot)
    }

    /// Liší se scéna od naposledy vyvolaného vzhledu?
    pub fn look_modified(&self) -> bool {
        self.active
            .and_then(|slot| self.project.look(slot))
            .is_some_and(|look| {
                !self
                    .current_look(look.slot, look.name.clone())
                    .same_content(look)
            })
    }

    /// Zachytí viditelný stav do `preferred`, je-li prázdná, jinak do první
    /// volné pozice. Vzhled se tím neaktivuje, takže další úpravy ho nezmění,
    /// dokud ho uživatel nevyvolá.
    pub fn capture_look(&mut self, preferred: Option<u8>) -> Result<u8, String> {
        self.commit_history();
        let slot = preferred
            .filter(|s| (1..=LOOK_SLOTS).contains(s) && self.project.look(*s).is_none())
            .or_else(|| self.first_free_slot())
            .ok_or("Všech devět pozic je obsazených. Některý vzhled smaž nebo aktualizuj.")?;
        let look = self.current_look(slot, format!("Vzhled {slot}"));
        if look.materials.is_empty() {
            return Err("Není co zachytit: žádná plocha nemá materiál.".into());
        }
        self.put_look(look);
        self.active = None;
        Ok(slot)
    }

    /// Přepíše obsah vzhledu tím, co je vidět, a aktivuje ho.
    pub fn update_look(&mut self, slot: u8) -> bool {
        self.commit_history();
        let Some(name) = self.project.look(slot).map(|l| l.name.clone()) else {
            return false;
        };
        let look = self.current_look(slot, name);
        self.put_look(look);
        self.active = Some(slot);
        true
    }

    /// Nastaví materiály a přiřazení scény podle vzhledu. Další úpravy vzhled
    /// nepřepíšou, dokud uživatel nedá „Aktualizovat“. Nemění čas, přehrávání, klíče ani fázi pruhů.
    /// Prázdná pozice neudělá nic.
    pub fn recall_look(&mut self, slot: u8) -> bool {
        if self.project.look(slot).is_none() {
            return false;
        }
        self.commit_history();
        let Some(look) = self.project.look(slot).cloned() else {
            return false;
        };
        // Úpravy scény, které nejsou v žádném vzhledu, musí jít vrátit.
        let keep_undo = self.matching_look().is_none();
        let clean = !self.is_dirty();

        for wanted in &look.materials {
            match self.project.material_mut(&wanted.id) {
                Some(material) => {
                    // Pozice materiálu zůstanou, jen se do nich přestane ukládat.
                    let preset = wanted.snapshot(0);
                    material.apply(&preset);
                    material.preset = None;
                }
                None => self.project.materials.push(wanted.clone()),
            }
            self.follow_name(&wanted.id);
        }
        for surface in &look.surfaces {
            if let Some(object) = self.project.object_mut(&surface.object) {
                object.material = surface.material.clone();
                object.face_materials = surface.faces.clone();
            }
        }
        self.active = Some(slot);

        // Samotné přepnutí není neuložená změna ani krok Zpět.
        if clean {
            self.saved = self.project.clone();
        }
        let current = (self.project.clone(), self.active);
        if keep_undo && current.0 != self.committed.0 {
            let previous = std::mem::replace(&mut self.committed, current);
            self.undo.push(previous);
            self.redo.clear();
        } else {
            self.committed = current;
        }
        true
    }

    pub fn active_look(&self) -> Option<u8> {
        self.active
    }

    /// Smaže vzhled; ostatní pozice se nepřečíslují a obraz se nezmění.
    pub fn delete_look(&mut self, slot: u8) {
        self.commit_history();
        self.project.looks.retain(|l| l.slot != slot);
        if self.active == Some(slot) {
            self.active = None;
        }
    }

    pub fn rename_look(&mut self, slot: u8, name: &str) {
        if !name.trim().is_empty()
            && let Some(look) = self.project.looks.iter_mut().find(|l| l.slot == slot)
        {
            look.name = name.trim().to_owned();
        }
    }

    // --- pózy a klíče -----------------------------------------------------

    /// Transformace, se kterou se má objekt právě vykreslit v obou pohledech.
    /// Během přehrávání se ukazuje čistá animace bez rozpracovaných póz.
    pub fn displayed_pose(&self, object: &Object) -> Pose {
        let base = object.base.pose();
        if self.mode == Mode::Layout || !self.preview {
            return base;
        }
        let offset = match self.drafts.get(&object.id) {
            Some(draft) if !self.playing => draft.pose(),
            _ => timeline::evaluate(&object.keys, self.time_s),
        };
        Pose::compose(&base, &offset)
    }

    /// Hodnoty pro inspektor: v rozmístění základ, v animaci relativní póza.
    pub fn editable_values(&self, id: &str) -> Option<Xform> {
        let object = self.project.object(id)?;
        Some(match self.mode {
            Mode::Layout => object.base,
            Mode::Animation => match self.drafts.get(id) {
                Some(draft) if !self.playing => *draft,
                _ => timeline::evaluate_xform(&object.keys, self.time_s),
            },
        })
    }

    /// Zda lze právě upravovat hodnoty v inspektoru.
    pub fn can_edit(&self) -> bool {
        self.mode == Mode::Layout || (self.preview && !self.playing)
    }

    /// V rozmístění mění základ. V animaci jen rozpracovanou pózu; klíč
    /// vzniká výhradně přes [`Session::insert_key`].
    /// Úhly posledního klíče před aktuálním časem. Kolem nich má mít posuvník
    /// rozsah, aby šlo otáčet dál přes 180° bez skoku do minusu.
    pub fn rotation_anchor(&self, id: &str) -> [f32; 3] {
        if self.mode != Mode::Animation {
            return [0.0; 3];
        }
        let now = quantize(self.time_s);
        self.project
            .object(id)
            .and_then(|o| o.keys.iter().rev().find(|k| k.time_s < now))
            .map_or([0.0; 3], |k| k.offset.rotation_deg)
    }

    pub fn set_values(&mut self, id: &str, values: Xform) {
        if !self.can_edit() {
            return;
        }
        match self.mode {
            Mode::Layout => {
                if let Some(object) = self.project.object_mut(id) {
                    object.base = values;
                }
            }
            Mode::Animation => {
                // Číselné pole po opuštění vrací zaokrouhlené zobrazené číslo;
                // to není úprava.
                if self
                    .editable_values(id)
                    .is_none_or(|current| current.approx_eq(&values))
                {
                    return;
                }
                let Some(object) = self.project.object(id) else {
                    return;
                };
                // Nová póza je novější úprava než cokoli v historii, takže
                // větev Vpřed padá – stejně jako po zapsané změně.
                self.redo.clear();
                self.discarded.clear();
                if timeline::evaluate_xform(&object.keys, self.time_s).approx_eq(&values) {
                    self.drafts.remove(id);
                } else {
                    self.drafts.insert(id.to_owned(), values);
                }
            }
        }
    }

    /// Tažení za roh v projekčním náhledu: protější roh zůstane na místě
    /// a tvar se protáhne. `corner` je roh v souřadnicích objektu (složky
    /// −0,5…0,5), `delta` posun rohu ve světě v metrech.
    ///
    /// Počítá se v póze, kterou má uživatel před sebou (tedy i s animací),
    /// ale zapisuje se do základní (fyzické): rozměr krabice je skutečný
    /// a animace ho jen násobí a posouvá. Tažený roh tak jde přesně za myší
    /// bez ohledu na to, co zrovna ukazuje náhled animace.
    /// Vrací `true`, když se krabice opravdu změnila.
    pub fn stretch_object(&mut self, id: &str, corner: Vec3, delta: Vec3) -> bool {
        let Some(object) = self.project.object(id) else {
            return false;
        };
        let shown = self.displayed_pose(object);
        let physical = Vec3::from_array(object.base.scale);
        let base_position = Vec3::from_array(object.base.position);
        // Kolikrát animace rozměr násobí; 1 = vůbec.
        let mut factor = Vec3::ONE;
        for axis in 0..3 {
            if physical[axis].abs() > 1e-6 {
                factor[axis] = shown.scale[axis] / physical[axis];
            }
        }
        let local = shown.rotation.inverse() * delta;
        let mut stretched = shown.scale;
        for axis in 0..3 {
            // Roh uprostřed osy (třeba bok válce) tou osou nehýbe.
            if corner[axis].abs() > 1e-6 {
                let step = local[axis] / (2.0 * corner[axis]);
                // Meze platí pro fyzický rozměr, takže je animace násobí.
                let (a, b) = (MIN_SCALE * factor[axis], MAX_SCALE * factor[axis]);
                stretched[axis] = (shown.scale[axis] + step).clamp(a.min(b), a.max(b));
            }
        }
        // Posun dorovná protější roh zpět na jeho místo.
        let shift = shown.rotation * ((shown.scale - stretched) * -corner);
        let mut wanted = physical;
        for axis in 0..3 {
            if factor[axis].abs() > 1e-6 {
                wanted[axis] = stretched[axis] / factor[axis];
            }
        }
        let scale = wanted
            .clamp(Vec3::splat(MIN_SCALE), Vec3::splat(MAX_SCALE))
            .to_array();
        let position = (base_position + shift)
            .clamp(Vec3::splat(-MAX_POSITION), Vec3::splat(MAX_POSITION))
            .to_array();
        let Some(object) = self.project.object_mut(id) else {
            return false;
        };
        let changed = object.base.scale != scale || object.base.position != position;
        object.base.scale = scale;
        object.base.position = position;
        changed
    }

    pub fn has_draft(&self, id: &str) -> bool {
        self.drafts.contains_key(id)
    }

    pub fn has_drafts(&self) -> bool {
        !self.drafts.is_empty()
    }

    pub fn selection_has_draft(&self) -> bool {
        self.selection.iter().any(|id| self.has_draft(id))
    }

    /// Zahodí rozpracované pózy označených objektů.
    pub fn discard_selection_drafts(&mut self) {
        for id in &self.selection {
            self.drafts.remove(id);
        }
    }

    pub fn has_key_here(&self, id: &str) -> bool {
        self.project
            .object(id)
            .is_some_and(|o| o.keys.iter().any(|k| same_time(k.time_s, self.time_s)))
    }

    /// Zda má v aktuálním čase klíč aspoň jeden označený objekt.
    pub fn selection_has_key_here(&self) -> bool {
        self.selection.iter().any(|id| self.has_key_here(id))
    }

    /// Časy klíčů všech označených objektů, vzestupně a bez opakování.
    pub fn selection_key_times(&self) -> Vec<f64> {
        let mut times: Vec<f64> = self
            .selected_objects()
            .flat_map(|o| o.keys.iter().map(|k| k.time_s))
            .collect();
        times.sort_by(f64::total_cmp);
        times.dedup_by(|a, b| same_time(*a, *b));
        times
    }

    /// Vloží (nebo nahradí) klíče všech označených objektů v aktuálním čase
    /// s právě zobrazenou pózou. Vrací `Some(true)`, pokud některý nahradil.
    pub fn insert_key(&mut self) -> Option<bool> {
        if self.mode != Mode::Animation || !self.preview || self.selection.is_empty() {
            return None;
        }
        self.pause();
        let time = self.time_s;
        let mut replaced = false;
        for id in self.selection.clone() {
            let values = self.editable_values(&id)?;
            replaced |= timeline::insert(&mut self.project.object_mut(&id)?.keys, time, values);
            self.drafts.remove(&id);
        }
        Some(replaced)
    }

    /// Smaže klíče všech označených objektů v aktuálním čase.
    pub fn delete_key(&mut self) -> bool {
        if self.mode != Mode::Animation {
            return false;
        }
        self.pause();
        let time = self.time_s;
        let mut removed = false;
        for id in &self.selection {
            if let Some(object) = self.project.object_mut(id) {
                removed |= timeline::remove(&mut object.keys, time);
            }
        }
        removed
    }

    /// Přesune klíče označených objektů z času `from` na `to`. Cizí klíč
    /// nepřepíše. Vrací počet přesunutých klíčů.
    pub fn move_selection_keys(&mut self, from: f64, to: f64) -> Result<usize, String> {
        if self.mode != Mode::Animation || !to.is_finite() {
            return Ok(0);
        }
        self.pause();
        let to = quantize(to.clamp(0.0, self.project.clip.duration_s));
        if same_time(from, to) {
            return Ok(0);
        }
        let has =
            |object: &Object, time: f64| object.keys.iter().any(|k| same_time(k.time_s, time));
        if let Some(blocked) = self.selected_objects().find(|o| has(o, from) && has(o, to)) {
            return Err(format!(
                "Klíč nelze přesunout: „{}“ už v čase {to:.3} s klíč má.",
                blocked.name
            ));
        }
        let mut moved = 0;
        for id in &self.selection {
            let Some(object) = self.project.object_mut(id) else {
                continue;
            };
            if let Some(index) = object.keys.iter().position(|k| same_time(k.time_s, from)) {
                let key = object.keys.remove(index);
                timeline::insert(&mut object.keys, to, key.offset);
                moved += 1;
            }
        }
        Ok(moved)
    }
}

// --- naskenované modely ---------------------------------------------------

impl Session {
    pub fn mesh_data(&self, id: &str) -> Option<&Arc<ScannedMesh>> {
        self.mesh_data.get(id)
    }

    fn write_meshes(&self, project: &Path) -> Result<(), ProjectError> {
        let folder = project.parent().unwrap_or(Path::new(""));
        for asset in &self.project.meshes {
            self.write_mesh(folder, asset).map_err(ProjectError::Io)?;
        }
        Ok(())
    }

    /// Obsah modelu se pod jedním ID nemění, takže existující soubor zůstává.
    fn write_mesh(&self, folder: &Path, asset: &ScanMeshAsset) -> Result<(), String> {
        let path = folder.join(&asset.glb_path);
        if path.is_file() {
            return Ok(());
        }
        let mesh = self
            .mesh_data
            .get(&asset.id)
            .ok_or_else(|| format!("Chybí data modelu „{}“.", asset.name))?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        export::write_atomic(&path, &export::glb(mesh, &asset.name))
    }

    fn free_mesh_name(&self, wanted: &str) -> String {
        let wanted = match wanted.trim() {
            "" => "Sken",
            name => name,
        };
        let taken = |name: &str| self.project.meshes.iter().any(|m| m.name == name);
        if !taken(wanted) {
            return wanted.to_owned();
        }
        (2..)
            .map(|n| format!("{wanted} {n}"))
            .find(|name| !taken(name))
            .unwrap_or_default()
    }

    /// ID je jedinečné i mezi projekty v téže složce.
    fn free_mesh_id(&self) -> String {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        (0..)
            .map(|n| format!("mesh-{:x}", stamp + n))
            .find(|id| self.project.mesh(id).is_none() && !self.mesh_data.contains_key(id))
            .unwrap_or_default()
    }

    /// Zapíše ověřený náhled z dílny mezi modely projektu. Scénu nemění.
    pub fn save_model(&mut self, draft: &ScanDraft) -> Result<String, String> {
        let mesh = draft
            .last_mesh
            .as_ref()
            .filter(|_| draft.preview_is_current())
            .ok_or("Náhled je zastaralý. Nejdřív dej Sestavit.")?
            .clone();
        if self.project.meshes.len() >= MAX_MESHES {
            return Err(format!("Modelů může být nejvýše {MAX_MESHES}."));
        }
        if export::glb(&mesh, &draft.name).len() as u64 > export::MAX_GLB_BYTES {
            return Err("Model je větší než 64 MB. Sniž rozlišení.".into());
        }
        let id = self.free_mesh_id();
        let asset = ScanMeshAsset {
            id: id.clone(),
            name: self.free_mesh_name(&draft.name),
            glb_path: format!("meshes/{id}.glb"),
            width_m: mesh.width_m,
            height_m: mesh.height_m,
            depth_m: mesh.depth_m,
        };
        self.mesh_data.insert(id.clone(), mesh);
        self.project.meshes.push(asset.clone());
        if let Some(folder) = self.path.as_deref().and_then(Path::parent) {
            self.write_mesh(folder, &asset)?;
        }
        Ok(id)
    }

    /// Nový objekt s naskenovaným modelem vpravo od ostatních.
    pub fn apply_scan(&mut self, draft: &mut ScanDraft) -> Result<String, String> {
        self.room_for(1)?;
        let mesh_id = self.save_model(draft)?;
        let rightmost = self
            .project
            .objects
            .iter()
            .map(|o| o.base.position[0])
            .reduce(f32::max);
        let x = rightmost.map_or(0.0, |x| (x + 1.2).min(MAX_POSITION));
        // Spodek modelu na podlaze bez ohledu na zvolený střed.
        let y = match draft.settings.anchor {
            Anchor::Bottom => 0.0,
            Anchor::Center => self
                .project
                .mesh(&mesh_id)
                .map_or(0.0, |m| m.height_m * 0.5),
        };
        let name = self
            .project
            .mesh(&mesh_id)
            .map_or_else(|| "Sken".to_owned(), |m| m.name.clone());
        let object = Object {
            id: self.free_object_id(),
            name: if self.project.objects.iter().any(|o| o.name == name) {
                self.free_object_name(&name)
            } else {
                name
            },
            shape: Shape::Mesh,
            base: Xform::at(x, y, 0.0),
            keys: Vec::new(),
            material: None,
            face_materials: BTreeMap::new(),
            mesh: Some(mesh_id),
        };
        let id = object.id.clone();
        self.project.objects.push(object);
        self.select_only(&id);
        draft.mark_kept();
        Ok(id)
    }

    /// Kolik objektů sdílí model tohoto objektu.
    pub fn mesh_users(&self, object: &str) -> usize {
        let Some(mesh) = self.project.object(object).and_then(|o| o.mesh.as_deref()) else {
            return 0;
        };
        self.project
            .objects
            .iter()
            .filter(|o| o.mesh.as_deref() == Some(mesh))
            .count()
    }

    /// Nový sken místo modelu objektu: všude, kde se model používá, nebo jen tady.
    pub fn replace_mesh(
        &mut self,
        draft: &mut ScanDraft,
        object: &str,
        everywhere: bool,
    ) -> Result<(), String> {
        let old = self
            .project
            .object(object)
            .and_then(|o| o.mesh.clone())
            .ok_or("Objekt s modelem už ve scéně není.")?;
        let new = self.save_model(draft)?;
        for o in &mut self.project.objects {
            if o.id == object || everywhere && o.mesh.as_deref() == Some(old.as_str()) {
                o.mesh = Some(new.clone());
            }
        }
        draft.mark_kept();
        Ok(())
    }
}
