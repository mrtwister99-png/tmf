//! Stav editoru nad projektem: výběr, režim, čas a přehrávání.
//! Do souboru se ukládá pouze [`Project`].

use std::path::{Path, PathBuf};

use crate::math::{Pose, Xform};
use crate::project::{MAX_DURATION_S, MIN_DURATION_S, Object, Project, ProjectError};
use crate::timeline::{self, quantize, same_time};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Úprava základní (fyzické) polohy.
    Layout,
    /// Úprava pózy relativní k základu a práce s klíči.
    Animation,
}

#[derive(Debug)]
pub struct Session {
    pub project: Project,
    /// Stav naposledy uložený / otevřený, pro zjištění neuložených změn.
    saved: Project,
    path: Option<PathBuf>,
    pub selected: Option<String>,
    mode: Mode,
    /// Zda se v režimu animace aplikuje animace na kostky.
    preview: bool,
    time_s: f64,
    playing: bool,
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
            project,
            path,
            selected: None,
            mode: Mode::Layout,
            preview: true,
            time_s: 0.0,
            playing: false,
        }
    }

    // --- soubor -----------------------------------------------------------

    pub fn new_project(&mut self) {
        *self = Self::default();
    }

    /// Načte a zvaliduje soubor; aktivní projekt nahradí jen při úspěchu.
    pub fn open(&mut self, path: &Path) -> Result<(), ProjectError> {
        let project = Project::load(path)?;
        *self = Self::with_project(project, Some(path.to_path_buf()));
        Ok(())
    }

    pub fn save_as(&mut self, path: &Path) -> Result<(), ProjectError> {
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

    // --- režim a čas ------------------------------------------------------

    pub fn mode(&self) -> Mode {
        self.mode
    }

    pub fn set_mode(&mut self, mode: Mode) {
        self.pause();
        self.mode = mode;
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

    // --- pózy a klíče -----------------------------------------------------

    pub fn selected_object(&self) -> Option<&Object> {
        self.project.object(self.selected.as_deref()?)
    }

    /// Transformace, se kterou se má objekt právě vykreslit v obou pohledech.
    pub fn displayed_pose(&self, object: &Object) -> Pose {
        let base = object.base.pose();
        if self.mode == Mode::Layout || !self.preview {
            return base;
        }
        let offset = timeline::evaluate(&object.keys, self.time_s);
        Pose::compose(&base, &offset)
    }

    /// Hodnoty pro inspektor: v rozmístění základ, v animaci relativní póza.
    pub fn editable_values(&self, id: &str) -> Option<Xform> {
        let object = self.project.object(id)?;
        Some(match self.mode {
            Mode::Layout => object.base,
            Mode::Animation => timeline::evaluate_xform(&object.keys, self.time_s),
        })
    }

    /// Zda lze právě upravovat hodnoty v inspektoru.
    pub fn can_edit(&self) -> bool {
        self.mode == Mode::Layout || (self.preview && !self.playing)
    }

    /// V rozmístění mění základ. V animaci rovnou zapíše klíč v aktuálním čase.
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
                // to není úprava a nesmí vytvořit klíč.
                if self
                    .editable_values(id)
                    .is_some_and(|current| !current.approx_eq(&values))
                {
                    self.write_key(id, values);
                }
            }
        }
    }

    /// Zapíše klíč v aktuálním čase. První klíč objektu mimo čas 0 doplní
    /// o klíč v čase 0 se základní pózou, aby bylo odkud animovat.
    /// Vrací `Some(true)`, pokud nahradil existující klíč.
    fn write_key(&mut self, id: &str, values: Xform) -> Option<bool> {
        let time = quantize(self.time_s);
        let keys = &mut self.project.object_mut(id)?.keys;
        if keys.is_empty() && time > 0.0 {
            timeline::insert(keys, 0.0, Xform::IDENTITY);
        }
        Some(timeline::insert(keys, time, values))
    }

    pub fn has_key_here(&self, id: &str) -> bool {
        self.project
            .object(id)
            .is_some_and(|o| o.keys.iter().any(|k| same_time(k.time_s, self.time_s)))
    }

    /// Vloží (nebo nahradí) klíč vybraného objektu v aktuálním čase s právě
    /// zobrazenou pózou. Vrací `Some(true)`, pokud nahradil existující klíč.
    pub fn insert_key(&mut self) -> Option<bool> {
        if self.mode != Mode::Animation || !self.preview {
            return None;
        }
        self.pause();
        let id = self.selected.clone()?;
        let values = self.editable_values(&id)?;
        self.write_key(&id, values)
    }

    /// Smaže klíč vybraného objektu v aktuálním čase.
    pub fn delete_key(&mut self) -> bool {
        if self.mode != Mode::Animation {
            return false;
        }
        self.pause();
        let time = self.time_s;
        let Some(id) = self.selected.as_deref() else {
            return false;
        };
        self.project
            .object_mut(id)
            .is_some_and(|object| timeline::remove(&mut object.keys, time))
    }
}
