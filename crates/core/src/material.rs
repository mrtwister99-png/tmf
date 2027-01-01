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

const BUBBLES_PARAMS: &[ParamDef] = &[
    ParamDef {
        key: SPEED,
        label: "Rychlost",
        unit: "buněk/s",
        min: 0.0,
        max: 3.0,
        default: 0.5,
        step: 0.05,
    },
    ParamDef {
        key: DENSITY,
        label: "Hustota",
        unit: "bublin/m",
        min: 1.0,
        max: 8.0,
        default: 3.0,
        step: 0.25,
    },
    ParamDef {
        key: WIDTH,
        label: "Velikost bubliny",
        unit: "podíl buňky",
        min: 0.1,
        max: 0.95,
        default: 0.7,
        step: 0.05,
    },
];

const CIRCLES_PARAMS: &[ParamDef] = &[
    ParamDef {
        key: SPEED,
        label: "Rychlost",
        unit: "kruhů/s",
        min: 0.0,
        max: 3.0,
        default: 0.5,
        step: 0.05,
    },
    ParamDef {
        key: DENSITY,
        label: "Hustota",
        unit: "kruhů/m",
        min: 0.5,
        max: 8.0,
        default: 4.0,
        step: 0.1,
    },
    ParamDef {
        key: WIDTH,
        label: "Šířka kruhu",
        unit: "podíl periody",
        min: 0.05,
        max: 0.95,
        default: 0.35,
        step: 0.05,
    },
];

const WATER_PARAMS: &[ParamDef] = &[
    ParamDef {
        key: SPEED,
        label: "Rychlost",
        unit: "",
        min: 0.0,
        max: 3.0,
        default: 0.6,
        step: 0.05,
    },
    ParamDef {
        key: DENSITY,
        label: "Hustota vln",
        unit: "vln/m",
        min: 1.0,
        max: 8.0,
        default: 3.0,
        step: 0.25,
    },
    ParamDef {
        key: WIDTH,
        label: "Odlesky",
        unit: "",
        min: 0.05,
        max: 0.95,
        default: 0.45,
        step: 0.05,
    },
];

const FROST_PARAMS: &[ParamDef] = &[
    ParamDef {
        key: SPEED,
        label: "Rychlost mrznutí",
        unit: "cyklů/s",
        min: 0.0,
        max: 1.0,
        default: 0.12,
        step: 0.02,
    },
    ParamDef {
        key: DENSITY,
        label: "Jemnost krystalů",
        unit: "",
        min: 2.0,
        max: 16.0,
        default: 7.0,
        step: 0.5,
    },
    ParamDef {
        key: WIDTH,
        label: "Zamrznutí",
        unit: "",
        min: 0.05,
        max: 0.95,
        default: 0.7,
        step: 0.05,
    },
];

const SNOW_PARAMS: &[ParamDef] = &[
    ParamDef {
        key: SPEED,
        label: "Rychlost padání",
        unit: "",
        min: 0.0,
        max: 3.0,
        default: 0.5,
        step: 0.05,
    },
    ParamDef {
        key: DENSITY,
        label: "Hustota vloček",
        unit: "vloček/m",
        min: 2.0,
        max: 12.0,
        default: 5.0,
        step: 0.25,
    },
    ParamDef {
        key: WIDTH,
        label: "Velikost vloček",
        unit: "",
        min: 0.1,
        max: 0.95,
        default: 0.5,
        step: 0.05,
    },
];

const LAVA_PARAMS: &[ParamDef] = &[
    ParamDef {
        key: SPEED,
        label: "Rychlost",
        unit: "",
        min: 0.0,
        max: 2.0,
        default: 0.25,
        step: 0.05,
    },
    ParamDef {
        key: DENSITY,
        label: "Hustota",
        unit: "",
        min: 1.0,
        max: 8.0,
        default: 2.5,
        step: 0.25,
    },
    ParamDef {
        key: WIDTH,
        label: "Žhavost",
        unit: "",
        min: 0.05,
        max: 0.95,
        default: 0.5,
        step: 0.05,
    },
];

const FIRE_PARAMS: &[ParamDef] = &[
    ParamDef {
        key: SPEED,
        label: "Rychlost",
        unit: "",
        min: 0.0,
        max: 4.0,
        default: 1.4,
        step: 0.1,
    },
    ParamDef {
        key: DENSITY,
        label: "Jemnost plamenů",
        unit: "",
        min: 1.0,
        max: 8.0,
        default: 3.5,
        step: 0.25,
    },
    ParamDef {
        key: WIDTH,
        label: "Výška plamenů",
        unit: "",
        min: 0.05,
        max: 0.95,
        default: 0.6,
        step: 0.05,
    },
];

const PIXELS_PARAMS: &[ParamDef] = &[
    ParamDef {
        key: SPEED,
        label: "Rychlost blikání",
        unit: "změn/s",
        min: 0.0,
        max: 8.0,
        default: 2.0,
        step: 0.25,
    },
    ParamDef {
        key: DENSITY,
        label: "Pixelů na metr",
        unit: "",
        min: 2.0,
        max: 32.0,
        default: 8.0,
        step: 1.0,
    },
    ParamDef {
        key: WIDTH,
        label: "Podíl rozsvícených",
        unit: "",
        min: 0.05,
        max: 0.95,
        default: 0.45,
        step: 0.05,
    },
];

const NEON_PARAMS: &[ParamDef] = &[
    ParamDef {
        key: SPEED,
        label: "Rychlost pulzu",
        unit: "pulzů/s",
        min: 0.0,
        max: 3.0,
        default: 0.5,
        step: 0.05,
    },
    ParamDef {
        key: DENSITY,
        label: "Záře",
        unit: "",
        min: 0.0,
        max: 1.0,
        default: 0.45,
        step: 0.05,
    },
    ParamDef {
        key: WIDTH,
        label: "Tloušťka hran",
        unit: "",
        min: 0.05,
        max: 0.95,
        default: 0.25,
        step: 0.05,
    },
];

const STEEL_PARAMS: &[ParamDef] = &[
    ParamDef {
        key: SPEED,
        label: "Pohyb odlesku",
        unit: "",
        min: 0.0,
        max: 1.0,
        default: 0.08,
        step: 0.02,
    },
    ParamDef {
        key: DENSITY,
        label: "Jemnost broušení",
        unit: "",
        min: 1.0,
        max: 8.0,
        default: 3.0,
        step: 0.25,
    },
    ParamDef {
        key: WIDTH,
        label: "Lesk",
        unit: "",
        min: 0.05,
        max: 0.95,
        default: 0.55,
        step: 0.05,
    },
];

const MATTE_PARAMS: &[ParamDef] = &[
    ParamDef {
        key: SPEED,
        label: "Obíhání světla",
        unit: "otáček/s",
        min: 0.0,
        max: 1.0,
        default: 0.0,
        step: 0.02,
    },
    ParamDef {
        key: DENSITY,
        label: "Jemnost zrna",
        unit: "",
        min: 10.0,
        max: 120.0,
        default: 45.0,
        step: 5.0,
    },
    ParamDef {
        key: WIDTH,
        label: "Kontrast stínu",
        unit: "",
        min: 0.05,
        max: 0.95,
        default: 0.55,
        step: 0.05,
    },
];

const CONCRETE_PARAMS: &[ParamDef] = &[
    ParamDef {
        key: SPEED,
        label: "Obíhání světla",
        unit: "otáček/s",
        min: 0.0,
        max: 1.0,
        default: 0.0,
        step: 0.02,
    },
    ParamDef {
        key: DENSITY,
        label: "Jemnost struktury",
        unit: "",
        min: 1.0,
        max: 10.0,
        default: 3.5,
        step: 0.25,
    },
    ParamDef {
        key: WIDTH,
        label: "Póry",
        unit: "",
        min: 0.05,
        max: 0.95,
        default: 0.45,
        step: 0.05,
    },
];

const KALEIDO_PARAMS: &[ParamDef] = &[
    ParamDef {
        key: SPEED,
        label: "Rychlost",
        unit: "",
        min: 0.0,
        max: 3.0,
        default: 0.4,
        step: 0.05,
    },
    ParamDef {
        key: DENSITY,
        label: "Počet cípů",
        unit: "",
        min: 3.0,
        max: 12.0,
        default: 6.0,
        step: 1.0,
    },
    ParamDef {
        key: WIDTH,
        label: "Šířka prstenců",
        unit: "podíl periody",
        min: 0.05,
        max: 0.95,
        default: 0.5,
        step: 0.05,
    },
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Effect {
    /// Šikmé barevné pruhy.
    Stripes,
    /// Stoupající bubliny.
    Bubbles,
    /// Soustředné kruhy šířící se od středu.
    Circles,
    Water,
    /// Námraza.
    Frost,
    Snow,
    Lava,
    Fire,
    Pixels,
    /// Svítící hrany na tmě.
    Neon,
    /// Broušený kov.
    Steel,
    /// Pevná barva s měkkým stínem.
    Matte,
    /// Kámen se skvrnami a póry.
    Concrete,
    /// Do sebe vnořené točící se mnohoúhelníky.
    Kaleido,
    /// Vlastní shader uložený v projektu (`Material::shader`).
    Custom,
}

impl Effect {
    pub const ALL: [Effect; 14] = [
        Effect::Stripes,
        Effect::Bubbles,
        Effect::Circles,
        Effect::Water,
        Effect::Frost,
        Effect::Snow,
        Effect::Lava,
        Effect::Fire,
        Effect::Pixels,
        Effect::Neon,
        Effect::Steel,
        Effect::Matte,
        Effect::Concrete,
        Effect::Kaleido,
    ];

    /// Zdrojový kód efektu, který se kreslí stejnou cestou jako vlastní
    /// shadery. Barvy v něm se jmenují `vzor` a `pozadi`.
    pub fn source(self) -> Option<&'static str> {
        match self {
            Self::Water => Some(include_str!("templates/voda.wgsl")),
            Self::Frost => Some(include_str!("templates/mraz.wgsl")),
            Self::Snow => Some(include_str!("templates/snih.wgsl")),
            Self::Lava => Some(include_str!("templates/lava.wgsl")),
            Self::Fire => Some(include_str!("templates/ohen.wgsl")),
            Self::Pixels => Some(include_str!("templates/pixely.wgsl")),
            Self::Neon => Some(include_str!("templates/neon.wgsl")),
            Self::Steel => Some(include_str!("templates/ocel.wgsl")),
            Self::Matte => Some(include_str!("templates/matny.wgsl")),
            Self::Concrete => Some(include_str!("templates/beton.wgsl")),
            Self::Kaleido => Some(include_str!("templates/kaleidoskop.wgsl")),
            Self::Stripes | Self::Bubbles | Self::Circles | Self::Custom => None,
        }
    }

    /// Zdroj pro ukázku v Shaderdexu. Pruhy, Bubliny a Kolečka kreslí
    /// základní materiál, takže se ukazuje jejich shaderová podoba ze
    /// šablony: vypadá stejně, liší se jen vnitřkem.
    pub fn preview_source(self) -> Option<&'static str> {
        self.source().or(match self {
            Self::Stripes => Some(crate::shader::TEMPLATES[1].1),
            Self::Bubbles => Some(crate::shader::TEMPLATES[2].1),
            Self::Circles => Some(crate::shader::TEMPLATES[3].1),
            _ => None,
        })
    }

    /// Barvy (vzor, pozadí), které efekt dostane při výběru, aby hned
    /// vypadal jako to, podle čeho se jmenuje.
    pub fn theme(self) -> Option<([u8; 3], [u8; 3])> {
        match self {
            Self::Water => Some(([143, 233, 255], [4, 48, 110])),
            Self::Frost => Some(([232, 251, 255], [42, 111, 168])),
            Self::Snow => Some(([255, 255, 255], [11, 23, 54])),
            Self::Lava => Some(([255, 90, 0], [42, 6, 0])),
            Self::Fire => Some(([255, 85, 0], [8, 2, 4])),
            Self::Pixels => Some(([53, 255, 160], [6, 16, 28])),
            Self::Neon => Some(([0, 240, 255], [0, 0, 0])),
            Self::Steel => Some(([195, 204, 214], [43, 49, 56])),
            Self::Matte => Some(([185, 178, 168], [58, 52, 47])),
            Self::Concrete => Some(([154, 152, 145], [75, 74, 70])),
            Self::Kaleido => Some(([255, 43, 214], [7, 2, 26])),
            Self::Stripes | Self::Bubbles | Self::Circles | Self::Custom => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Stripes => "Pruhy",
            Self::Bubbles => "Bubliny",
            Self::Circles => "Kolečka",
            Self::Water => "Voda",
            Self::Frost => "Mráz",
            Self::Snow => "Sníh",
            Self::Lava => "Láva",
            Self::Fire => "Oheň",
            Self::Pixels => "Pixely",
            Self::Neon => "Neon hrany",
            Self::Steel => "Ocel",
            Self::Matte => "Matný",
            Self::Concrete => "Beton",
            Self::Kaleido => "Kaleidoskop",
            Self::Custom => "Vlastní",
        }
    }

    pub fn default_params(self) -> BTreeMap<String, f32> {
        self.params()
            .iter()
            .map(|p| (p.key.to_owned(), p.default))
            .collect()
    }

    pub fn params(self) -> &'static [ParamDef] {
        match self {
            Self::Stripes => STRIPES_PARAMS,
            Self::Bubbles => BUBBLES_PARAMS,
            Self::Circles => CIRCLES_PARAMS,
            Self::Water => WATER_PARAMS,
            Self::Frost => FROST_PARAMS,
            Self::Snow => SNOW_PARAMS,
            Self::Lava => LAVA_PARAMS,
            Self::Fire => FIRE_PARAMS,
            Self::Pixels => PIXELS_PARAMS,
            Self::Neon => NEON_PARAMS,
            Self::Steel => STEEL_PARAMS,
            Self::Matte => MATTE_PARAMS,
            Self::Concrete => CONCRETE_PARAMS,
            Self::Kaleido => KALEIDO_PARAMS,
            // Vlastní shader si parametry deklaruje ve zdrojovém kódu.
            Self::Custom => &[],
        }
    }

    pub fn param(self, key: &str) -> Option<&'static ParamDef> {
        self.params().iter().find(|p| p.key == key)
    }

    /// Který parametr určuje, o kolik period se za sekundu posune fáze.
    pub fn rate_param(self) -> &'static str {
        SPEED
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
    /// ID vlastního shaderu (jen u efektu `custom`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shader: Option<String>,
    /// Barvy, které si vlastní shader deklaruje.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub colors: BTreeMap<String, [u8; 3]>,
    /// Místní kopie vzniklá pro cíl hraní (`group:…` / `object:…`), aby se
    /// při dalším zásahu znovu použila.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub local: Option<String>,
    /// Vlastní pozice materiálu (1–9), mezi kterými se přepíná klávesami.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub presets: Vec<Preset>,
    /// Naposledy uložená nebo vyvolaná pozice; do ní míří „Aktualizovat“.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preset: Option<u8>,
    /// Přihrádka v seznamu materiálů (`MaterialGroup::id`); na vzhled
    /// nemá vliv.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
}

/// Uložená podoba jednoho materiálu.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Preset {
    pub slot: u8,
    pub effect: Effect,
    pub mapping: Mapping,
    pub color: [u8; 3],
    pub background: [u8; 3],
    pub params: BTreeMap<String, f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shader: Option<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub colors: BTreeMap<String, [u8; 3]>,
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
            params: Effect::Stripes.default_params(),
            shader: None,
            colors: BTreeMap::new(),
            local: None,
            presets: Vec::new(),
            preset: None,
            group: None,
        }
    }

    /// Současná podoba jako pozice.
    pub fn snapshot(&self, slot: u8) -> Preset {
        Preset {
            slot,
            effect: self.effect,
            mapping: self.mapping,
            color: self.color,
            background: self.background,
            params: self.params.clone(),
            shader: self.shader.clone(),
            colors: self.colors.clone(),
        }
    }

    pub fn apply(&mut self, preset: &Preset) {
        self.effect = preset.effect;
        self.mapping = preset.mapping;
        self.color = preset.color;
        self.background = preset.background;
        self.params = preset.params.clone();
        self.shader = preset.shader.clone();
        self.colors = preset.colors.clone();
    }

    pub fn preset_at(&self, slot: u8) -> Option<&Preset> {
        self.presets.iter().find(|p| p.slot == slot)
    }

    /// Kopie bez pozic – to, co patří do vzhledu celé sestavy.
    pub fn without_presets(&self) -> Self {
        Self {
            presets: Vec::new(),
            preset: None,
            ..self.clone()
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
