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
        let unnamed = |materials: &[Material]| -> Vec<Material> {
            materials
                .iter()
                .map(|m| Material {
                    name: String::new(),
                    ..m.clone()
                })
                .collect()
        };
        unnamed(&self.materials) == unnamed(&other.materials) && self.surfaces == other.surfaces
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
