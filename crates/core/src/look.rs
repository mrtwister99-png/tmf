//! Vzhledy: zachycené podoby materiálů na scéně v pozicích 1–9.
//!
//! Vzhled je soběstačný – nese vlastní kopii použitých materiálů včetně hodnot
//! parametrů, takže pozdější úpravy materiálu (ani jeho smazání) ho nezmění.
//! Neobsahuje transformace, klíče, kamery ani fázi pruhů.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::material::{Effect, Face, Mapping, Material};

/// Počet stálých pozic; číslují se od 1.
pub const LOOK_SLOTS: u8 = 9;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Look {
    /// Pozice 1–9. Smazání jiného vzhledu ji nemění.
    pub slot: u8,
    pub name: String,
    /// Materiály tak, jak byly vidět; `params` jsou tehdejší platné hodnoty.
    pub materials: Vec<Material>,
    /// Přiřazení objektům a stěnám.
    pub surfaces: Vec<Surface>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Surface {
    pub object: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub material: Option<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub faces: BTreeMap<Face, String>,
}

impl Look {
    pub fn material(&self, id: &str) -> Option<&Material> {
        self.materials.iter().find(|m| m.id == id)
    }

    pub fn surface(&self, object: &str) -> Option<&Surface> {
        self.surfaces.iter().find(|s| s.object == object)
    }

    /// Stejný obsah bez ohledu na pozici a název.
    pub fn same_content(&self, other: &Look) -> bool {
        self.materials == other.materials && self.surfaces == other.surfaces
    }
}

/// Podoba materiálu potřebná pro vykreslení.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Appearance {
    pub effect: Effect,
    pub mapping: Mapping,
    pub color: [u8; 3],
    pub background: [u8; 3],
}

impl From<&Material> for Appearance {
    fn from(m: &Material) -> Self {
        Self {
            effect: m.effect,
            mapping: m.mapping,
            color: m.color,
            background: m.background,
        }
    }
}

impl Look {
    /// Přenese do tohoto vzhledu změnu `old` → `new`, ale jen tam, kde měl
    /// stejnou hodnotu jako `old`. Společné věci tak zůstanou společné a to,
    /// čím se vzhledy liší, se nepřepíše.
    pub fn follow(&mut self, old: &Look, new: &Look) {
        fn update<T: PartialEq + Clone>(mine: &mut T, old: &T, new: &T) {
            if old != new && mine == old {
                *mine = new.clone();
            }
        }
        for material in &mut self.materials {
            let (Some(before), Some(after)) =
                (old.material(&material.id), new.material(&material.id))
            else {
                continue;
            };
            update(&mut material.name, &before.name, &after.name);
            // Jiný efekt nebo shader má jiné parametry; přenáší se jen celý.
            if (before.effect, &before.shader) != (after.effect, &after.shader) {
                if (material.effect, &material.shader) == (before.effect, &before.shader) {
                    material.effect = after.effect;
                    material.shader = after.shader.clone();
                    material.params = after.params.clone();
                    material.colors = after.colors.clone();
                }
                continue;
            }
            update(&mut material.mapping, &before.mapping, &after.mapping);
            update(&mut material.color, &before.color, &after.color);
            update(
                &mut material.background,
                &before.background,
                &after.background,
            );
            for (key, value) in &mut material.colors {
                if let (Some(b), Some(a)) = (before.colors.get(key), after.colors.get(key)) {
                    update(value, b, a);
                }
            }
            for (key, value) in &mut material.params {
                if let (Some(b), Some(a)) = (before.params.get(key), after.params.get(key)) {
                    update(value, b, a);
                }
            }
        }
        for surface in &mut self.surfaces {
            let (Some(before), Some(after)) =
                (old.surface(&surface.object), new.surface(&surface.object))
            else {
                continue;
            };
            update(&mut surface.material, &before.material, &after.material);
            for face in Face::ALL {
                let (b, a) = (before.faces.get(&face), after.faces.get(&face));
                if b != a && surface.faces.get(&face) == b {
                    match a {
                        Some(id) => surface.faces.insert(face, id.clone()),
                        None => surface.faces.remove(&face),
                    };
                }
            }
        }
        // Materiály: přidat nově použité, vyřadit nepoužité.
        let used: Vec<String> = self
            .surfaces
            .iter()
            .flat_map(|s| s.material.iter().chain(s.faces.values()))
            .cloned()
            .collect();
        for id in &used {
            if self.material(id).is_none()
                && let Some(material) = new.material(id)
            {
                self.materials.push(material.clone());
            }
        }
        self.materials.retain(|m| used.contains(&m.id));
        self.materials.sort_by(|a, b| a.id.cmp(&b.id));
    }
}
