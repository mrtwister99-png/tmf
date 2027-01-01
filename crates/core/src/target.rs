//! Cíl živého hraní: skupina, jeden objekt, nebo sdílený materiál.
//!
//! Skupina a objekt nesmějí měnit nic mimo sebe. Jejich „ovládaný materiál“ je
//! materiál celého povrchu; sdílí-li ho i něco jiného, vznikne při první
//! skutečné změně místní kopie pro cíl a ta se pak používá dál. Stěny s
//! vlastním přiřazením zůstávají, dokud je nepřepíše [`Session::cover_faces`].

use serde::{Deserialize, Serialize};

use crate::draft::Draft;
use crate::material::{Mapping, Preset};
use crate::project::Object;
use crate::session::Session;

/// V souboru se ukládá jen u nahraných jízd: `{"group": "…"}`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Target {
    Group(String),
    Object(String),
    Material(String),
}

impl Target {
    /// Značka místní kopie materiálu; sdílený materiál kopii nemá.
    fn key(&self) -> Option<String> {
        match self {
            Self::Group(id) => Some(format!("group:{id}")),
            Self::Object(id) => Some(format!("object:{id}")),
            Self::Material(_) => None,
        }
    }
}

impl Session {
    /// ID objektů, které cíl tvoří (u materiálu ty, které ho používají).
    pub fn target_members(&self, target: &Target) -> Vec<String> {
        match target {
            Target::Group(id) => self
                .project
                .groups
                .iter()
                .find(|g| g.id == *id)
                .map(|g| g.members.clone())
                .unwrap_or_default(),
            Target::Object(id) => self
                .project
                .object(id)
                .map(|o| vec![o.id.clone()])
                .unwrap_or_default(),
            Target::Material(id) => self
                .project
                .objects
                .iter()
                .filter(|o| uses(o, id))
                .map(|o| o.id.clone())
                .collect(),
        }
    }

    pub fn target_exists(&self, target: &Target) -> bool {
        match target {
            Target::Group(id) => self.project.groups.iter().any(|g| g.id == *id),
            Target::Object(id) => self.project.object(id).is_some(),
            Target::Material(id) => self.project.material(id).is_some(),
        }
    }

    pub fn target_name(&self, target: &Target) -> String {
        let name = match target {
            Target::Group(id) => self
                .project
                .groups
                .iter()
                .find(|g| g.id == *id)
                .map(|g| g.name.clone()),
            Target::Object(id) => self.project.object(id).map(|o| o.name.clone()),
            Target::Material(id) => self.project.material(id).map(|m| m.name.clone()),
        };
        name.unwrap_or_else(|| "?".into())
    }

    fn member_objects(&self, target: &Target) -> Vec<&Object> {
        self.target_members(target)
            .iter()
            .filter_map(|id| self.project.object(id))
            .collect()
    }

    /// Materiál, jehož hodnoty cíl právě ukazuje; `None` = bílé povrchy.
    pub fn target_material(&self, target: &Target) -> Option<String> {
        if let Target::Material(id) = target {
            return self.project.material(id).map(|m| m.id.clone());
        }
        self.member_objects(target)
            .iter()
            .find_map(|o| o.material.clone())
    }

    /// Mají členové na celém povrchu různé materiály?
    pub fn target_is_mixed(&self, target: &Target) -> bool {
        if matches!(target, Target::Material(_)) {
            return false;
        }
        let objects = self.member_objects(target);
        objects.windows(2).any(|w| w[0].material != w[1].material)
    }

    /// Je materiál použit jen na celém povrchu členů cíle (nikde jinde a na
    /// žádné výslovně přiřazené stěně)?
    fn only_in_target(&self, material: &str, members: &[String]) -> bool {
        self.project.objects.iter().all(|o| {
            let outside = !members.contains(&o.id);
            let as_surface = o.material.as_deref() == Some(material);
            let on_face = o.face_materials.values().any(|m| m == material);
            !on_face && !(outside && as_surface)
        })
    }

    /// Lze cíl měnit, aniž by vznikala kopie materiálu?
    pub fn target_is_private(&self, target: &Target) -> bool {
        if matches!(target, Target::Material(_)) {
            return true;
        }
        let Some(material) = self.target_material(target) else {
            return false;
        };
        let members = self.target_members(target);
        !self.target_is_mixed(target) && self.only_in_target(&material, &members)
    }

    /// Dřívější místní kopie cíle, kterou lze znovu použít.
    fn reusable(&self, target: &Target) -> Option<String> {
        let key = target.key()?;
        let members = self.target_members(target);
        self.project
            .materials
            .iter()
            .find(|m| {
                m.local.as_deref() == Some(key.as_str()) && self.only_in_target(&m.id, &members)
            })
            .map(|m| m.id.clone())
    }

    /// Uložené pozice, které cíl nabízí (tak, jak po nich sáhne klávesa).
    pub fn target_presets(&self, target: &Target) -> Vec<Preset> {
        let presets_of = |id: Option<String>| {
            id.and_then(|id| self.project.material(&id))
                .map(|m| m.presets.clone())
                .unwrap_or_default()
        };
        let lead = presets_of(self.target_material(target));
        if self.target_is_private(target) {
            return lead;
        }
        // Pozice místní kopie mají přednost před pozicemi výchozího materiálu.
        let mut presets = presets_of(self.reusable(target));
        for preset in lead {
            if presets.iter().all(|p| p.slot != preset.slot) {
                presets.push(preset);
            }
        }
        presets.sort_by_key(|p| p.slot);
        presets
    }

    /// Zajistí, že cíl má vlastní materiál, a vrátí jeho ID. Kopie vzniká jen
    /// tehdy, když je potřeba.
    pub fn isolate(&mut self, target: &Target) -> Result<String, String> {
        if !self.target_exists(target) {
            return Err("Cíl už neexistuje.".into());
        }
        if self.target_is_private(target) {
            return self
                .target_material(target)
                .ok_or_else(|| "Cíl nemá materiál.".to_owned());
        }
        let lead = self.target_material(target);
        let presets = self.target_presets(target);
        let members = self.target_members(target);
        let id = match self.reusable(target) {
            Some(own) => {
                if let Some(lead) = lead.as_deref().filter(|l| *l != own) {
                    self.copy_appearance(lead, &own);
                }
                own
            }
            None => {
                let id = match &lead {
                    Some(lead) => self.duplicate_material(lead)?,
                    None => {
                        let id = self.add_material()?;
                        if let Some(material) = self.project.material_mut(&id) {
                            // Ať vzor jede s objektem, když se animuje.
                            material.mapping = Mapping::Object;
                        }
                        id
                    }
                };
                let base = lead
                    .as_deref()
                    .and_then(|l| self.project.material(l))
                    .map_or("Materiál", |m| {
                        m.name.split(" · ").next().unwrap_or(&m.name)
                    });
                let name =
                    self.free_material_name(&format!("{base} · {}", self.target_name(target)));
                if let Some(material) = self.project.material_mut(&id) {
                    material.name = name;
                    material.local = target.key();
                }
                id
            }
        };
        if let Some(material) = self.project.material_mut(&id) {
            material.presets = presets;
            if material
                .preset
                .is_some_and(|slot| material.presets.iter().all(|p| p.slot != slot))
            {
                material.preset = None;
            }
        }
        for member in &members {
            if let Some(object) = self.project.object_mut(member) {
                object.material = Some(id.clone());
            }
        }
        Ok(id)
    }

    /// „Na celé objekty včetně stěn“: přepíše výjimky stěn, jen uvnitř cíle.
    pub fn cover_faces(&mut self, target: &Target) -> Result<String, String> {
        let id = self.isolate(target)?;
        if !matches!(target, Target::Material(_)) {
            for member in self.target_members(target) {
                if let Some(object) = self.project.object_mut(&member) {
                    object.face_materials.clear();
                }
            }
        }
        Ok(id)
    }

    /// Stěny členů cíle s vlastním materiálem: „objekt: stěna“.
    pub fn face_exceptions(&self, target: &Target) -> Vec<String> {
        if matches!(target, Target::Material(_)) {
            return Vec::new();
        }
        self.member_objects(target)
            .iter()
            .flat_map(|o| {
                o.face_materials
                    .keys()
                    .map(|face| format!("{}: {}", o.name, face.label()))
            })
            .collect()
    }

    fn copy_appearance(&mut self, from: &str, to: &str) {
        let Some(look) = self.project.material(from).map(|m| m.snapshot(0)) else {
            return;
        };
        if let Some(material) = self.project.material_mut(to) {
            material.apply(&look);
            material.preset = None;
        }
        self.follow_name(to);
        self.copy_phase(from, to);
    }

    /// Převezme do cíle podobu jiného materiálu (efekt, barvy, parametry).
    pub fn adopt_material(&mut self, target: &Target, source: &str) -> Result<(), String> {
        if self.project.material(source).is_none() {
            return Err("Materiál neexistuje.".into());
        }
        let id = self.isolate(target)?;
        if id != source {
            self.copy_appearance(source, &id);
        }
        Ok(())
    }

    /// Vyvolá uloženou pozici na cíli. Prázdná pozice neudělá nic.
    pub fn recall_target_preset(&mut self, target: &Target, slot: u8) -> Result<bool, String> {
        if self.target_presets(target).iter().all(|p| p.slot != slot) {
            return Ok(false);
        }
        let id = self.isolate(target)?;
        Ok(self.recall_preset(&id, slot))
    }

    /// „Použít na cíl“: ověřený návrh shaderu jen pro skupinu nebo objekt.
    pub fn apply_draft_to(&mut self, draft: &mut Draft, target: &Target) -> Result<(), String> {
        if !draft.preview_is_current() {
            return Err("Kód se od náhledu liší. Nejdřív ho vyzkoušej.".into());
        }
        self.commit_history();
        let id = self.isolate(target)?;
        self.apply_draft(draft, &id)
    }
}

fn uses(object: &Object, material: &str) -> bool {
    object.material.as_deref() == Some(material)
        || object.face_materials.values().any(|m| m == material)
}
