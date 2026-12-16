//! Rozpracovaný shader v dílně. Návrh scénu nemění: tři stavy jsou napsaný
//! text, poslední funkční překlad (náhled) a verze použitá na materiálu.

use std::collections::BTreeMap;

use crate::material::{Effect, Mapping};
use crate::session::Session;
use crate::shader::{self, Compiled, ShaderError, TEMPLATES};

#[derive(Clone, Debug, PartialEq)]
pub struct Draft {
    /// Materiál, pro který se dílna otevřela.
    pub material: String,
    /// Shader projektu, který návrh upravuje; `None` = vznikne nový.
    pub asset: Option<String>,
    pub name: String,
    /// Text v editoru.
    pub text: String,
    /// Poslední úspěšný překlad; jen ten se kreslí v náhledu.
    pub compiled: Compiled,
    /// Diagnostika posledního neúspěšného pokusu.
    pub error: Option<ShaderError>,
    /// Hodnoty posuvníků a barev v dílně.
    pub values: BTreeMap<String, f32>,
    pub colors: BTreeMap<String, [u8; 3]>,
    pub mapping: Mapping,
    /// Stav při otevření, pro zjištění neuloženého návrhu.
    opened: Snapshot,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Snapshot {
    asset: Option<String>,
    name: String,
    text: String,
    values: BTreeMap<String, f32>,
    colors: BTreeMap<String, [u8; 3]>,
    mapping: Option<Mapping>,
}

fn template_for(effect: Effect) -> (&'static str, &'static str) {
    TEMPLATES[match effect {
        Effect::Stripes | Effect::Custom => 1,
        Effect::Bubbles => 2,
        Effect::Circles => 3,
        Effect::Water => 4,
        Effect::Frost => 5,
        Effect::Snow => 6,
        Effect::Lava => 7,
        Effect::Fire => 8,
        Effect::Pixels => 9,
        Effect::Neon => 10,
        Effect::Steel => 11,
        Effect::Matte => 12,
        Effect::Concrete => 13,
        Effect::Kaleido => 14,
    }]
}

impl Draft {
    /// Ponechá hodnoty, které nový kód stále zná, a doplní výchozí.
    fn reconcile(&mut self) {
        let mut values = BTreeMap::new();
        for p in &self.compiled.numbers {
            let value = self.values.get(&p.key).copied().unwrap_or(p.default);
            values.insert(p.key.clone(), value.clamp(p.min, p.max));
        }
        self.values = values;
        let mut colors = BTreeMap::new();
        for c in &self.compiled.colors {
            let value = self.colors.get(&c.key).copied().unwrap_or(c.default);
            colors.insert(c.key.clone(), value);
        }
        self.colors = colors;
    }

    /// „Vyzkoušet“: přeloží text jen pro náhled. Při chybě zůstane poslední
    /// funkční verze i napsaný text.
    pub fn try_compile(&mut self) -> bool {
        match shader::compile(&self.text) {
            Ok(compiled) => {
                self.compiled = compiled;
                self.error = None;
                self.reconcile();
                true
            }
            Err(e) => {
                self.error = Some(e);
                false
            }
        }
    }

    /// Náhled odpovídá tomu, co je právě v editoru.
    pub fn preview_is_current(&self) -> bool {
        self.compiled.source == self.text
    }

    fn snapshot(&self) -> Snapshot {
        Snapshot {
            asset: self.asset.clone(),
            name: self.name.clone(),
            text: self.text.clone(),
            values: self.values.clone(),
            colors: self.colors.clone(),
            mapping: Some(self.mapping),
        }
    }

    /// Je co ztratit odchodem z dílny?
    pub fn is_changed(&self) -> bool {
        self.snapshot() != self.opened
    }

    /// Po použití na materiál je návrh čistý.
    pub(crate) fn mark_applied(&mut self, material: String, asset: String) {
        self.material = material;
        self.asset = Some(asset);
        self.opened = self.snapshot();
    }

    /// „Nový ze šablony“: nový shader, scény se zatím nedotkne.
    pub fn use_template(&mut self, index: usize) {
        let Some((name, source)) = TEMPLATES.get(index) else {
            return;
        };
        self.asset = None;
        // Ať se vlastní kopie v seznamu efektů neplete s vestavěným efektem.
        self.name = if Effect::ALL.iter().any(|e| e.label() == *name) {
            format!("{name} – vlastní")
        } else {
            (*name).to_owned()
        };
        self.text = (*source).to_owned();
        self.values.clear();
        self.colors.clear();
        self.try_compile();
    }

    /// „Otevřít soubor“: nový shader z textu souboru, scény se zatím nedotkne.
    /// Text s chybou zůstane v editoru k opravě; vrací `false`.
    pub fn use_file(&mut self, name: &str, source: &str) -> bool {
        self.asset = None;
        self.name = name.to_owned();
        // Značku pořadí bajtů a konce řádků z Windows editor nepotřebuje.
        self.text = source.trim_start_matches('\u{feff}').replace("\r\n", "\n");
        self.values.clear();
        self.colors.clear();
        // Soubor bez vlastního ovládání dostane obecné posuvníky.
        if let Some(source) = shader::with_controls(&self.text) {
            self.text = source;
        }
        self.try_compile()
    }

    /// „Duplikovat“: další úpravy půjdou do nového shaderu.
    pub fn make_copy(&mut self) {
        self.asset = None;
        self.name = format!("{} – kopie", self.name);
    }
}

impl Session {
    /// Otevře dílnu pro materiál. Vlastní shader se načte z projektu;
    /// vestavěný efekt jako jeho vlastní kopie s hodnotami materiálu.
    pub fn open_draft(&self, id: &str) -> Result<Draft, String> {
        let material = self.project.material(id).ok_or("Materiál neexistuje.")?;
        let asset = material
            .shader
            .as_deref()
            .and_then(|id| self.project.shader(id));
        let (asset_id, name, source) = match asset {
            Some(a) => (Some(a.id.clone()), a.name.clone(), a.source.clone()),
            None => {
                let (name, source) = template_for(material.effect);
                (None, format!("{name} – vlastní"), source.to_owned())
            }
        };
        let compiled = shader::compile(&source).map_err(|e| e.to_string())?;
        let values = material
            .params
            .keys()
            .map(|key| (key.clone(), self.param(id, key)))
            .collect();
        let mut colors = material.colors.clone();
        if asset.is_none() {
            colors.insert("vzor".into(), material.color);
            colors.insert("pozadi".into(), material.background);
        }
        let mut draft = Draft {
            material: id.to_owned(),
            asset: asset_id,
            name,
            text: source,
            compiled,
            error: None,
            values,
            colors,
            mapping: material.mapping,
            opened: Snapshot::default(),
        };
        draft.reconcile();
        draft.opened = draft.snapshot();
        Ok(draft)
    }
}
