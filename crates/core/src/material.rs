//! Materiály: pojmenované varianty vestavěných efektů a jejich přiřazení.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Parametr, který lze ovládat živě. Efekt jimi popisuje, co vystaví
/// v Monster módu.
#[derive(Debug)]
pub struct ParamDef {
    pub key: &'static str,
    pub label: &'static str,
    pub unit: &'static str,
    pub min: f32,
    pub max: f32,
    pub default: f32,
    /// O kolik posune hodnotu jedno kliknutí na šipku.
    pub step: f32,
}

pub const SPEED: &str = "speed";
pub const DENSITY: &str = "density";
pub const WIDTH: &str = "width";

const STRIPES_PARAMS: &[ParamDef] = &[
    ParamDef {
        key: SPEED,
        label: "Rychlost",
        unit: "pruhů/s",
        min: 0.0,
        max: 3.0,
        default: 0.4,
        step: 0.05,
    },
    ParamDef {
        key: DENSITY,
        label: "Hustota",
        unit: "pruhů/m",
        min: 0.25,
        max: 6.0,
        default: 1.2,
        step: 0.1,
    },
    ParamDef {
        key: WIDTH,
        label: "Šířka pruhu",
        unit: "podíl periody",
        min: 0.05,
        max: 0.95,
        default: 0.4,
        step: 0.05,
    },
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Effect {
    /// Šikmé barevné pruhy.
    Stripes,
}

impl Effect {
    pub fn label(self) -> &'static str {
        match self {
            Self::Stripes => "Pruhy",
        }
    }

    pub fn params(self) -> &'static [ParamDef] {
        match self {
            Self::Stripes => STRIPES_PARAMS,
        }
    }

    pub fn param(self, key: &str) -> Option<&'static ParamDef> {
        self.params().iter().find(|p| p.key == key)
    }

    /// Který parametr určuje, o kolik period se za sekundu posune fáze.
    pub fn rate_param(self) -> &'static str {
        match self {
            Self::Stripes => SPEED,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mapping {
    /// Vzor je ukotvený v souřadnicích kostky.
    Object,
    /// Všechny kostky vyřezávají z jednoho pole ve světových souřadnicích.
    Assembly,
}

impl Mapping {
    pub fn label(self) -> &'static str {
        match self {
            Self::Object => "Na objektu",
            Self::Assembly => "Přes sestavu",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Material {
    pub id: String,
    pub name: String,
    pub effect: Effect,
    pub mapping: Mapping,
    /// Barva pruhu, sRGB.
    pub color: [u8; 3],
    /// Barva pozadí, sRGB.
    pub background: [u8; 3],
    /// Uložené výchozí hodnoty živých parametrů efektu.
    pub params: BTreeMap<String, f32>,
}

/// Barvy pruhů pro nové materiály, aby se hned lišily.
pub const PALETTE: [[u8; 3]; 6] = [
    [30, 170, 255],
    [255, 70, 40],
    [60, 220, 110],
    [255, 200, 30],
    [200, 80, 255],
    [255, 140, 0],
];

impl Material {
    pub fn stripes(id: String, name: String) -> Self {
        Self {
            id,
            name,
            effect: Effect::Stripes,
            mapping: Mapping::Assembly,
            color: [30, 170, 255],
            background: [12, 14, 40],
            params: Effect::Stripes
                .params()
                .iter()
                .map(|p| (p.key.to_owned(), p.default))
                .collect(),
        }
    }

    pub fn default_value(&self, key: &str) -> f32 {
        self.params
            .get(key)
            .copied()
            .or_else(|| self.effect.param(key).map(|p| p.default))
            .unwrap_or(0.0)
    }
}

/// Stěna kostky v jejích vlastních osách (otáčí se s ní).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Face {
    Front,
    Back,
    Right,
    Left,
    Top,
    Bottom,
}

impl Face {
    pub const ALL: [Face; 6] = [
        Face::Front,
        Face::Right,
        Face::Left,
        Face::Top,
        Face::Back,
        Face::Bottom,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Front => "Čelo (+Z)",
            Self::Back => "Zadní (−Z)",
            Self::Right => "Pravý bok (+X)",
            Self::Left => "Levý bok (−X)",
            Self::Top => "Horní (+Y)",
            Self::Bottom => "Spodní (−Y)",
        }
    }

    /// Pořadí, v jakém stěny očekává shader: +X, −X, +Y, −Y, +Z, −Z.
    pub fn shader_index(self) -> usize {
        match self {
            Self::Right => 0,
            Self::Left => 1,
            Self::Top => 2,
            Self::Bottom => 3,
            Self::Front => 4,
            Self::Back => 5,
        }
    }
}
