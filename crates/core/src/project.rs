//! Uložitelný projekt: datový model, validace a práce se souborem.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt;
use std::fs;
use std::io::Write;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::look::{LOOK_SLOTS, Look};
use crate::material::{Effect, Face, Material};
use crate::math::Xform;
use crate::ride::{MAX_LENGTH_S, MAX_MOVES, MAX_RIDES, Ride};
use crate::scan::{ScanMeshAsset, export::MAX_GLB_BYTES};
use crate::shader::{self, ColorSpec, ParamSpec, ShaderAsset};
use crate::timeline::{self, quantize};

pub const FORMAT_NAME: &str = "tms-project";
/// Verze 2 přidala skupiny, verze 3 materiály, verze 4 koule, verze 5
/// vzhledy, verze 6 bubliny, kolečka a pozice materiálů, verze 7 vlastní shadery, verze 8 místní kopie materiálů pro cíl, verze 9 otáčení mezi klíči přesně
/// podle čísel, verze 10 nové efekty, verze 11 naskenované meshe, verze 12 válec, kužel a jehlany,
/// verze 13 posun objektivu projektoru. Starší soubory se
/// otevřou a uloží jako aktuální verze.
pub const FORMAT_VERSION: u32 = 13;
const OLDEST_VERSION: u32 = 1;
pub const FILE_EXTENSION: &str = "json";

pub const MIN_DURATION_S: f64 = 0.1;
pub const MAX_DURATION_S: f64 = 3600.0;
pub const MIN_SCALE: f32 = 0.01;
pub const MAX_SCALE: f32 = 100.0;
pub const MAX_POSITION: f32 = 1000.0;
pub const MAX_ROTATION_DEG: f32 = 36000.0;
pub const MIN_FOV_DEG: f32 = 5.0;
pub const MAX_FOV_DEG: f32 = 150.0;
/// Posun objektivu v polovinách rozměru obrazu.
pub const MAX_LENS_SHIFT: f32 = 3.0;
pub const MAX_OBJECTS: usize = 256;
pub const MAX_KEYS_PER_OBJECT: usize = 10_000;
pub const MAX_GROUPS: usize = 256;
pub const MAX_MATERIALS: usize = 256;
pub const MAX_MATERIAL_GROUPS: usize = 64;
pub const MAX_SHADERS: usize = 64;
pub const MAX_MESHES: usize = 256;
const MAX_FILE_BYTES: u64 = 16 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Project {
    pub format: String,
    pub version: u32,
    pub clip: Clip,
    pub projector: Projector,
    pub objects: Vec<Object>,
    /// Pojmenované skupiny objektů; objekt je nejvýše v jedné.
    #[serde(default)]
    pub groups: Vec<Group>,
    #[serde(default)]
    pub materials: Vec<Material>,
    /// Přihrádky v seznamu materiálů; materiál je nejvýše v jedné.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub material_groups: Vec<MaterialGroup>,
    /// Nahrané živé jízdy, nejvýše jedna na cíl.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rides: Vec<Ride>,
    /// Zachycené vzhledy v pozicích 1–9.
    #[serde(default)]
    pub looks: Vec<Look>,
    /// Vlastní shadery se zdrojovým kódem; soubor nezávisí na cestách na disku.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub shaders: Vec<ShaderAsset>,
    /// Naskenované modely; geometrie je v souborech `.glb` vedle projektu.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub meshes: Vec<ScanMeshAsset>,
}

/// Přihrádka v seznamu materiálů. Na vzhled nemá vliv, jen třídí dlouhý
/// seznam; materiál si svou skupinu pamatuje sám ([`Material::group`]).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MaterialGroup {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Group {
    pub id: String,
    pub name: String,
    /// ID objektů.
    pub members: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Clip {
    pub duration_s: f64,
    #[serde(rename = "loop")]
    pub looping: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Projector {
    pub position: [f32; 3],
    pub rotation_deg: [f32; 3],
    /// Svislý zorný úhel.
    pub fov_y_deg: f32,
    /// Posun obrazu objektivem doprava a nahoru v polovinách rozměru obrazu;
    /// `[0, 1]` = osa objektivu míří na spodní okraj, jak bývá u projektoru
    /// na stole.
    #[serde(default, skip_serializing_if = "no_shift")]
    pub lens_shift: [f32; 2],
    /// Rozlišení výstupu v pixelech; určuje poměr stran.
    pub resolution: [u32; 2],
}

fn no_shift(shift: &[f32; 2]) -> bool {
    *shift == [0.0; 2]
}

impl Projector {
    pub fn aspect(&self) -> f32 {
        self.resolution[0] as f32 / self.resolution[1].max(1) as f32
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Shape {
    /// Krychle o hraně 1 m se středem v počátku.
    Cube,
    /// Koule o průměru 1 m se středem v počátku. Nemá samostatné stěny.
    Sphere,
    /// Naskenovaný model v metrech. Nemá samostatné stěny.
    Mesh,
    /// Válec o průměru a výšce 1 m se středem v počátku.
    Cylinder,
    /// Kužel s podstavou o průměru 1 m a výškou 1 m.
    Cone,
    /// Čtyřboký jehlan s podstavou 1 × 1 m a výškou 1 m.
    Pyramid,
    /// Trojboký jehlan vepsaný do stejného kvádru.
    Pyramid3,
}

impl Shape {
    /// Tvar, který přibyl ve verzi 12.
    /// Stěny, kterým jde dát vlastní materiál. Koule a sken žádné nemají.
    pub fn faces(self) -> &'static [Face] {
        use Face::*;
        match self {
            Self::Cube => &Face::ALL,
            Self::Cylinder => &[Front, Top, Bottom],
            Self::Cone => &[Front, Bottom],
            Self::Pyramid => &[Front, Right, Back, Left, Bottom],
            Self::Pyramid3 => &[Front, Right, Left, Bottom],
            Self::Sphere | Self::Mesh => &[],
        }
    }

    /// Název stěny tak, jak ho tvar nazývá.
    pub fn face_label(self, face: Face) -> &'static str {
        match (self, face) {
            (Self::Cylinder | Self::Cone, Face::Front) => "Plášť",
            (Self::Cylinder | Self::Cone, Face::Bottom) => "Spodní podstava",
            (Self::Cylinder, Face::Top) => "Horní podstava",
            (Self::Pyramid, Face::Front) => "Strana +Z",
            (Self::Pyramid, Face::Back) => "Strana −Z",
            (Self::Pyramid, Face::Right) => "Strana +X",
            (Self::Pyramid, Face::Left) => "Strana −X",
            (Self::Pyramid3, Face::Front) => "Strana +Z",
            (Self::Pyramid3, Face::Right) => "Strana +X",
            (Self::Pyramid3, Face::Left) => "Strana −X",
            (Self::Pyramid | Self::Pyramid3, Face::Bottom) => "Podstava",
            _ => face.label(),
        }
    }

    fn since_12(self) -> bool {
        matches!(
            self,
            Self::Cylinder | Self::Cone | Self::Pyramid | Self::Pyramid3
        )
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Object {
    /// Stabilní identifikátor nezávislý na entitách enginu.
    pub id: String,
    pub name: String,
    pub shape: Shape,
    /// Základní (fyzická) poloha.
    pub base: Xform,
    /// Klíče s pózou relativní k `base`, seřazené podle času.
    pub keys: Vec<Keyframe>,
    /// ID materiálu celé kostky; bez něj je kostka bílá.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub material: Option<String>,
    /// Přepsání materiálu jednotlivých stěn.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub face_materials: BTreeMap<Face, String>,
    /// ID modelu z `meshes`; jen u tvaru `mesh`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mesh: Option<String>,
}

impl Object {
    /// ID materiálu, který se má na stěně zobrazit: přepsání stěny má
    /// přednost před materiálem kostky.
    pub fn face_material(&self, face: Face) -> Option<&str> {
        self.face_materials
            .get(&face)
            .or(self.material.as_ref())
            .map(String::as_str)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Keyframe {
    pub time_s: f64,
    pub offset: Xform,
}

#[derive(Debug)]
pub enum ProjectError {
    Io(String),
    Syntax(String),
    NotTms,
    UnsupportedVersion(u64),
    Invalid(String),
}

impl fmt::Display for ProjectError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(e) => write!(f, "Chyba při práci se souborem: {e}"),
            Self::Syntax(e) => write!(f, "Soubor je poškozený nebo má špatnou strukturu ({e})."),
            Self::NotTms => write!(
                f,
                "Soubor není projekt TMS (chybí \"format\": \"tms-project\")."
            ),
            Self::UnsupportedVersion(v) => write!(
                f,
                "Nepodporovaná verze formátu {v}. Tato aplikace umí verze {OLDEST_VERSION}–{FORMAT_VERSION}."
            ),
            Self::Invalid(e) => write!(f, "Neplatná data v projektu: {e}"),
        }
    }
}

impl std::error::Error for ProjectError {}

impl Default for Project {
    /// Nový projekt: čtyři kostky bez klíčů.
    fn default() -> Self {
        let cube = |id: &str, name: &str, x: f32, y: f32| Object {
            id: id.into(),
            name: name.into(),
            shape: Shape::Cube,
            base: Xform::at(x, y, 0.0),
            keys: Vec::new(),
            material: None,
            face_materials: BTreeMap::new(),
            mesh: None,
        };
        Self {
            format: FORMAT_NAME.into(),
            version: FORMAT_VERSION,
            clip: Clip {
                duration_s: 5.0,
                looping: false,
            },
            projector: Projector {
                position: [3.2, 1.9, 5.0],
                rotation_deg: [-8.5, 32.6, 0.0],
                fov_y_deg: 32.0,
                lens_shift: [0.0; 2],
                resolution: [1280, 720],
            },
            objects: vec![
                cube("cube-bottom-left", "Dolní levá", -0.52, 0.5),
                cube("cube-bottom-right", "Dolní pravá", 0.52, 0.5),
                cube("cube-top-left", "Horní levá", -0.52, 1.5),
                cube("cube-top-right", "Horní pravá", 0.52, 1.5),
            ],
            groups: Vec::new(),
            materials: Vec::new(),
            material_groups: Vec::new(),
            rides: Vec::new(),
            looks: Vec::new(),
            shaders: Vec::new(),
            meshes: Vec::new(),
        }
    }
}

impl Project {
    pub fn object(&self, id: &str) -> Option<&Object> {
        self.objects.iter().find(|o| o.id == id)
    }

    pub fn object_mut(&mut self, id: &str) -> Option<&mut Object> {
        self.objects.iter_mut().find(|o| o.id == id)
    }

    pub fn material_group(&self, id: &str) -> Option<&MaterialGroup> {
        self.material_groups.iter().find(|g| g.id == id)
    }

    pub fn material(&self, id: &str) -> Option<&Material> {
        self.materials.iter().find(|m| m.id == id)
    }

    pub fn material_mut(&mut self, id: &str) -> Option<&mut Material> {
        self.materials.iter_mut().find(|m| m.id == id)
    }

    pub fn mesh(&self, id: &str) -> Option<&ScanMeshAsset> {
        self.meshes.iter().find(|m| m.id == id)
    }

    pub fn look(&self, slot: u8) -> Option<&Look> {
        self.looks.iter().find(|l| l.slot == slot)
    }

    pub fn validate(&self) -> Result<(), ProjectError> {
        if self.format != FORMAT_NAME {
            return Err(ProjectError::NotTms);
        }
        let shaders = check_shaders(&self.shaders)?;
        if self.version != FORMAT_VERSION {
            return Err(ProjectError::UnsupportedVersion(self.version.into()));
        }
        let duration = self.clip.duration_s;
        check(
            duration.is_finite() && (MIN_DURATION_S..=MAX_DURATION_S).contains(&duration),
            || format!("délka klipu musí být {MIN_DURATION_S}–{MAX_DURATION_S} s."),
        )?;

        let p = &self.projector;
        check_range(
            "pozice projektoru",
            &p.position,
            -MAX_POSITION,
            MAX_POSITION,
        )?;
        check_range(
            "rotace projektoru",
            &p.rotation_deg,
            -MAX_ROTATION_DEG,
            MAX_ROTATION_DEG,
        )?;
        check_range(
            "zorný úhel projektoru",
            &[p.fov_y_deg],
            MIN_FOV_DEG,
            MAX_FOV_DEG,
        )?;
        check_range(
            "posun objektivu projektoru",
            &p.lens_shift,
            -MAX_LENS_SHIFT,
            MAX_LENS_SHIFT,
        )?;
        let [w, h] = p.resolution;
        check((16..=4096).contains(&w) && (16..=4096).contains(&h), || {
            "rozlišení projektoru musí být 16–4096 px v obou osách.".into()
        })?;

        check(
            !self.objects.is_empty() && self.objects.len() <= MAX_OBJECTS,
            || format!("počet objektů musí být 1–{MAX_OBJECTS}."),
        )?;
        let mut ids = HashSet::new();
        for object in &self.objects {
            check(!object.id.trim().is_empty(), || {
                "objekt má prázdné ID.".into()
            })?;
            check(ids.insert(object.id.as_str()), || {
                format!("ID „{}“ se opakuje.", object.id)
            })?;
            check(!object.name.trim().is_empty(), || {
                format!("objekt „{}“ má prázdný název.", object.id)
            })?;
            check_xform(&format!("{} / základ", object.name), &object.base)?;
            check(object.keys.len() <= MAX_KEYS_PER_OBJECT, || {
                format!("objekt „{}“ má příliš mnoho klíčů.", object.name)
            })?;
            let mut previous: Option<f64> = None;
            for key in &object.keys {
                let t = key.time_s;
                check(t.is_finite() && t >= 0.0 && t <= duration, || {
                    format!(
                        "{}: klíč v čase {t} s leží mimo klip 0–{duration} s.",
                        object.name
                    )
                })?;
                check(quantize(t) == t, || {
                    format!("{}: čas klíče {t} s je jemnější než 1 ms.", object.name)
                })?;
                check(previous.is_none_or(|prev| t > prev), || {
                    format!(
                        "{}: klíče nejsou seřazené podle času nebo se čas opakuje.",
                        object.name
                    )
                })?;
                previous = Some(t);
                check_xform(&format!("{} / klíč {t} s", object.name), &key.offset)?;
            }
        }
        check(self.materials.len() <= MAX_MATERIALS, || {
            format!("materiálů může být nejvýše {MAX_MATERIALS}.")
        })?;
        check(self.material_groups.len() <= MAX_MATERIAL_GROUPS, || {
            format!("skupin materiálů může být nejvýše {MAX_MATERIAL_GROUPS}.")
        })?;
        let mut group_ids = HashSet::new();
        for group in &self.material_groups {
            check(
                !group.id.trim().is_empty() && group_ids.insert(group.id.as_str()),
                || {
                    format!(
                        "ID skupiny materiálů „{}“ je prázdné nebo se opakuje.",
                        group.id
                    )
                },
            )?;
            check(!group.name.trim().is_empty(), || {
                format!("skupina materiálů „{}“ má prázdný název.", group.id)
            })?;
        }
        check(self.rides.len() <= MAX_RIDES, || {
            format!("nahraných jízd může být nejvýše {MAX_RIDES}.")
        })?;
        for (index, ride) in self.rides.iter().enumerate() {
            check(
                !self.rides[..index].iter().any(|r| r.target == ride.target),
                || "na jeden cíl patří nejvýš jedna nahraná jízda.".to_owned(),
            )?;
            check(
                ride.length_s.is_finite() && (0.0..=MAX_LENGTH_S).contains(&ride.length_s),
                || format!("nahraná jízda má nesmyslnou délku {}.", ride.length_s),
            )?;
            check(ride.moves.len() <= MAX_MOVES, || {
                format!("jedna jízda může mít nejvýše {MAX_MOVES} zásahů.")
            })?;
            let mut last = 0.0;
            for moment in &ride.moves {
                check(
                    moment.time_s.is_finite()
                        && moment.time_s >= last
                        && moment.time_s <= ride.length_s,
                    || {
                        format!(
                            "zásah v nahrané jízdě má čas {} mimo pořadí nebo mimo délku.",
                            moment.time_s
                        )
                    },
                )?;
                last = moment.time_s;
            }
        }
        let mut material_ids = HashSet::new();
        for material in &self.materials {
            check(
                !material.id.trim().is_empty() && material_ids.insert(material.id.as_str()),
                || format!("ID materiálu „{}“ je prázdné nebo se opakuje.", material.id),
            )?;
            if let Some(group) = &material.group {
                check(group_ids.contains(group.as_str()), || {
                    format!(
                        "materiál „{}“ patří do neznámé skupiny „{group}“.",
                        material.name
                    )
                })?;
            }
            check_material(material, &shaders)?;
        }
        for object in &self.objects {
            check(
                object
                    .face_materials
                    .keys()
                    .all(|f| object.shape.faces().contains(f)),
                || format!("objekt „{}“ nemá stěny k přepsání.", object.name),
            )?;
            check(
                (object.shape == Shape::Mesh) == object.mesh.is_some(),
                || format!("objekt „{}“: model patří právě k tvaru mesh.", object.name),
            )?;
            if let Some(id) = &object.mesh {
                check(self.mesh(id).is_some(), || {
                    format!(
                        "objekt „{}“ odkazuje na neexistující model „{id}“.",
                        object.name
                    )
                })?;
            }
            for id in object.material.iter().chain(object.face_materials.values()) {
                check(material_ids.contains(id.as_str()), || {
                    format!(
                        "objekt „{}“ odkazuje na neexistující materiál „{id}“.",
                        object.name
                    )
                })?;
            }
        }

        self.validate_looks(&shaders)?;
        self.validate_meshes()?;

        check(self.groups.len() <= MAX_GROUPS, || {
            format!("skupin může být nejvýše {MAX_GROUPS}.")
        })?;
        let mut group_ids = HashSet::new();
        let mut grouped = HashSet::new();
        for group in &self.groups {
            check(
                !group.id.trim().is_empty() && group_ids.insert(group.id.as_str()),
                || format!("ID skupiny „{}“ je prázdné nebo se opakuje.", group.id),
            )?;
            check(!group.name.trim().is_empty(), || {
                format!("skupina „{}“ má prázdný název.", group.id)
            })?;
            check(!group.members.is_empty(), || {
                format!("skupina „{}“ je prázdná.", group.name)
            })?;
            for member in &group.members {
                check(ids.contains(member.as_str()), || {
                    format!(
                        "skupina „{}“ odkazuje na neznámý objekt „{member}“.",
                        group.name
                    )
                })?;
                check(grouped.insert(member.as_str()), || {
                    format!("objekt „{member}“ je ve skupinách víckrát.")
                })?;
            }
        }
        Ok(())
    }

    fn validate_meshes(&self) -> Result<(), ProjectError> {
        check(self.meshes.len() <= MAX_MESHES, || {
            format!("modelů může být nejvýše {MAX_MESHES}.")
        })?;
        let mut ids = HashSet::new();
        for mesh in &self.meshes {
            check(
                !mesh.id.trim().is_empty() && ids.insert(mesh.id.as_str()),
                || format!("ID modelu „{}“ je prázdné nebo se opakuje.", mesh.id),
            )?;
            check(!mesh.name.trim().is_empty(), || {
                format!("model „{}“ má prázdný název.", mesh.id)
            })?;
            check(safe_mesh_path(&mesh.glb_path), || {
                format!("model „{}“ má neplatnou cestu k souboru.", mesh.name)
            })?;
            let size = [mesh.width_m, mesh.height_m, mesh.depth_m];
            check(size.iter().all(|v| v.is_finite() && *v >= 0.0), || {
                format!("model „{}“ má neplatné rozměry.", mesh.name)
            })?;
        }
        Ok(())
    }

    /// Soubory modelů musí existovat vedle projektu a mít přípustnou velikost.
    fn check_mesh_files(&self, project: &Path) -> Result<(), ProjectError> {
        let folder = project.parent().unwrap_or(Path::new(""));
        for mesh in &self.meshes {
            let meta = fs::metadata(folder.join(&mesh.glb_path));
            check(meta.as_ref().is_ok_and(|m| m.is_file()), || {
                format!("chybí soubor modelu „{}“.", mesh.glb_path)
            })?;
            check(meta.is_ok_and(|m| m.len() <= MAX_GLB_BYTES), || {
                format!("soubor modelu „{}“ je větší než 64 MB.", mesh.glb_path)
            })?;
        }
        Ok(())
    }

    fn validate_looks(&self, shaders: &Declarations) -> Result<(), ProjectError> {
        let mut slots = HashSet::new();
        for look in &self.looks {
            check(
                (1..=LOOK_SLOTS).contains(&look.slot) && slots.insert(look.slot),
                || format!("vzhled má neplatnou nebo opakovanou pozici {}.", look.slot),
            )?;
            check(!look.name.trim().is_empty(), || {
                format!("vzhled {} má prázdný název.", look.slot)
            })?;
            let mut ids = HashSet::new();
            for material in &look.materials {
                check(
                    !material.id.trim().is_empty() && ids.insert(material.id.as_str()),
                    || format!("vzhled {}: opakované ID materiálu.", look.slot),
                )?;
                check_material(material, shaders)?;
            }
            let mut objects = HashSet::new();
            for surface in &look.surfaces {
                let object = self.object(&surface.object);
                check(
                    object.is_some() && objects.insert(surface.object.as_str()),
                    || {
                        format!(
                            "vzhled {}: neznámý nebo opakovaný objekt „{}“.",
                            look.slot, surface.object
                        )
                    },
                )?;
                check(
                    surface
                        .faces
                        .keys()
                        .all(|f| object.is_some_and(|o| o.shape.faces().contains(f))),
                    || format!("vzhled {}: objekt nemá takové stěny.", look.slot),
                )?;
                for id in surface.material.iter().chain(surface.faces.values()) {
                    check(ids.contains(id.as_str()), || {
                        format!(
                            "vzhled {} odkazuje na neexistující materiál „{id}“.",
                            look.slot
                        )
                    })?;
                }
            }
        }
        Ok(())
    }

    /// Rozparsuje a zvaliduje text projektu.
    pub fn from_json(text: &str) -> Result<Self, ProjectError> {
        // Nejdřív jen hlavička, aby novější verze dala srozumitelnou hlášku.
        let header: serde_json::Value = serde_json::from_str(text).map_err(syntax_error)?;
        if header.get("format").and_then(|v| v.as_str()) != Some(FORMAT_NAME) {
            return Err(ProjectError::NotTms);
        }
        match header.get("version").and_then(|v| v.as_u64()) {
            Some(v) if (u64::from(OLDEST_VERSION)..=u64::from(FORMAT_VERSION)).contains(&v) => {}
            Some(v) => return Err(ProjectError::UnsupportedVersion(v)),
            None => return Err(ProjectError::Invalid("chybí číslo verze.".into())),
        }
        let mut project: Project = serde_json::from_str(text).map_err(syntax_error)?;
        if project.version < FORMAT_VERSION {
            let shared = |m: &Material| m.local.is_none();
            // Každá starší verze než 13.
            check(no_shift(&project.projector.lens_shift), || {
                "verze starší než 13 posun objektivu neobsahují.".into()
            })?;
            check(
                project.version >= 12 || !project.objects.iter().any(|o| o.shape.since_12()),
                || "verze starší než 12 válce, kužely ani jehlany neobsahují.".into(),
            )?;
            check(
                project.version >= 11
                    || (project.meshes.is_empty()
                        && project
                            .objects
                            .iter()
                            .all(|o| o.shape != Shape::Mesh && o.mesh.is_none())),
                || "verze starší než 11 naskenované modely neobsahují.".into(),
            )?;
            check(
                project.version >= 8
                    || (project.materials.iter().all(shared)
                        && project.looks.iter().all(|l| l.materials.iter().all(shared))),
                || "verze starší než 8 místní kopie materiálů neobsahují.".into(),
            )?;
            let built_in = |m: &Material| {
                m.effect != Effect::Custom
                    && m.shader.is_none()
                    && m.colors.is_empty()
                    && m.presets.iter().all(|p| p.shader.is_none())
            };
            check(
                project.version >= 7
                    || (project.shaders.is_empty()
                        && project.materials.iter().all(built_in)
                        && project
                            .looks
                            .iter()
                            .all(|l| l.materials.iter().all(built_in))),
                || "verze starší než 7 vlastní shadery neobsahují.".into(),
            )?;
            let plain = |m: &Material| {
                m.effect == Effect::Stripes && m.presets.is_empty() && m.preset.is_none()
            };
            check(
                project.version >= 6
                    || project.materials.iter().all(plain)
                        && project.looks.iter().all(|l| l.materials.iter().all(plain)),
                || "verze starší než 6 nové efekty ani pozice materiálů neobsahují.".into(),
            )?;
            check(project.version >= 5 || project.looks.is_empty(), || {
                "verze starší než 5 vzhledy neobsahují.".into()
            })?;
            check(
                project.version >= 4 || project.objects.iter().all(|o| o.shape == Shape::Cube),
                || "verze starší než 4 koule neobsahují.".into(),
            )?;
            check(project.version >= 2 || project.groups.is_empty(), || {
                "verze 1 skupiny neobsahuje.".into()
            })?;
            let no_materials = project.version >= 3
                || project.materials.is_empty()
                    && project
                        .objects
                        .iter()
                        .all(|o| o.material.is_none() && o.face_materials.is_empty());
            check(no_materials, || {
                "verze starší než 3 materiály neobsahují.".into()
            })?;
            let older = |m: &Material| {
                m.effect.source().is_none() && m.presets.iter().all(|p| p.effect.source().is_none())
            };
            check(
                project.version >= 10
                    || project.materials.iter().all(older)
                        && project.looks.iter().all(|l| l.materials.iter().all(older)),
                || "verze starší než 10 tyto efekty neobsahují.".into(),
            )?;
            if project.version < 9 {
                for object in &mut project.objects {
                    timeline::keep_shortest_turns(&mut object.keys);
                }
            }
            project.version = FORMAT_VERSION;
        }
        project.validate()?;
        Ok(project)
    }

    pub fn to_json(&self) -> Result<String, ProjectError> {
        self.validate()?;
        let mut text =
            serde_json::to_string_pretty(self).map_err(|e| ProjectError::Syntax(e.to_string()))?;
        text.push('\n');
        Ok(text)
    }

    /// Doplní posuvníky shaderům, které je nemají (viz `shader::with_controls`),
    /// a jejich výchozí hodnoty všude, kde se shader používá.
    pub fn add_controls(&mut self) {
        for index in 0..self.shaders.len() {
            let Some(source) = shader::with_controls(&self.shaders[index].source) else {
                continue;
            };
            let Ok((numbers, _)) = shader::declarations(&source) else {
                continue;
            };
            let id = self.shaders[index].id.clone();
            self.shaders[index].source = source;
            let fill = |shader: &Option<String>, params: &mut BTreeMap<String, f32>| {
                if shader.as_deref() == Some(id.as_str()) {
                    for p in &numbers {
                        params.entry(p.key.clone()).or_insert(p.default);
                    }
                }
            };
            let looks = self.looks.iter_mut().flat_map(|l| &mut l.materials);
            for material in self.materials.iter_mut().chain(looks) {
                fill(&material.shader, &mut material.params);
                for preset in &mut material.presets {
                    fill(&preset.shader, &mut preset.params);
                }
            }
        }
    }

    pub fn load(path: &Path) -> Result<Self, ProjectError> {
        let io = |e: std::io::Error| ProjectError::Io(e.to_string());
        let meta = fs::metadata(path).map_err(io)?;
        if meta.len() > MAX_FILE_BYTES {
            return Err(ProjectError::Invalid("soubor je větší než 16 MB.".into()));
        }
        let project = Self::from_json(&fs::read_to_string(path).map_err(io)?)?;
        project.check_mesh_files(path)?;
        Ok(project)
    }

    /// Zapíše nejdřív do dočasného souboru a pak ho přejmenuje, takže
    /// přerušené ukládání nepoškodí předchozí verzi.
    pub fn save(&self, path: &Path) -> Result<(), ProjectError> {
        let io = |e: std::io::Error| ProjectError::Io(e.to_string());
        let text = self.to_json()?;
        let mut tmp = path.as_os_str().to_owned();
        tmp.push(".tmp");
        let tmp = Path::new(&tmp);
        let mut file = fs::File::create(tmp).map_err(io)?;
        file.write_all(text.as_bytes()).map_err(io)?;
        file.sync_all().map_err(io)?;
        drop(file);
        fs::rename(tmp, path).map_err(|e| {
            let _ = fs::remove_file(tmp);
            io(e)
        })
    }
}

fn builtin_specs(effect: Effect) -> Vec<ParamSpec> {
    effect
        .params()
        .iter()
        .map(|p| ParamSpec {
            key: p.key.to_owned(),
            label: p.label.to_owned(),
            unit: p.unit.to_owned(),
            min: p.min,
            max: p.max,
            default: p.default,
            step: p.step,
        })
        .collect()
}

impl Project {
    pub fn shader(&self, id: &str) -> Option<&ShaderAsset> {
        self.shaders.iter().find(|s| s.id == id)
    }

    /// Číselné parametry materiálu – vestavěné i deklarované ve shaderu.
    pub fn param_specs(&self, material: &Material) -> Vec<ParamSpec> {
        match material.shader.as_deref().and_then(|id| self.shader(id)) {
            Some(asset) => shader::declarations(&asset.source)
                .map(|(numbers, _)| numbers)
                .unwrap_or_default(),
            None => builtin_specs(material.effect),
        }
    }

    pub fn color_specs(&self, material: &Material) -> Vec<ColorSpec> {
        material
            .shader
            .as_deref()
            .and_then(|id| self.shader(id))
            .and_then(|asset| shader::declarations(&asset.source).ok())
            .map(|(_, colors)| colors)
            .unwrap_or_default()
    }

    /// Jak se efekt materiálu jmenuje pro uživatele.
    pub fn effect_label(&self, effect: Effect, shader: Option<&str>) -> String {
        shader
            .and_then(|id| self.shader(id))
            .map_or_else(|| effect.label().to_owned(), |s| s.name.clone())
    }
}

/// Jen relativní cesta uvnitř složky projektu k souboru `.glb`.
fn safe_mesh_path(path: &str) -> bool {
    path.ends_with(".glb")
        && !path.contains(['\\', ':'])
        && path
            .split('/')
            .all(|part| !part.is_empty() && part != "." && part != "..")
}

fn syntax_error(e: serde_json::Error) -> ProjectError {
    let message = e.to_string();
    let detail = message.split(" at line ").next().unwrap_or_default();
    ProjectError::Syntax(format!(
        "řádek {}, sloupec {}: {detail}",
        e.line(),
        e.column()
    ))
}

type Declarations = HashMap<String, (Vec<ParamSpec>, Vec<ColorSpec>)>;

/// Každý uložený shader musí projít překladem, jinak se soubor neotevře
/// (ani neuloží).
fn check_shaders(shaders: &[ShaderAsset]) -> Result<Declarations, ProjectError> {
    check(shaders.len() <= MAX_SHADERS, || {
        format!("shaderů může být nejvýše {MAX_SHADERS}.")
    })?;
    let mut declared = Declarations::new();
    for asset in shaders {
        check(
            !asset.id.is_empty() && !asset.name.trim().is_empty(),
            || "shader musí mít ID a název.".into(),
        )?;
        let compiled = shader::compile(&asset.source)
            .map_err(|e| ProjectError::Invalid(format!("shader „{}“, {e}", asset.name)))?;
        check(
            declared
                .insert(asset.id.clone(), (compiled.numbers, compiled.colors))
                .is_none(),
            || format!("opakované ID shaderu „{}“.", asset.id),
        )?;
    }
    Ok(declared)
}

fn check_material(material: &Material, shaders: &Declarations) -> Result<(), ProjectError> {
    let mut slots = HashSet::new();
    for preset in &material.presets {
        check(
            (1..=LOOK_SLOTS).contains(&preset.slot) && slots.insert(preset.slot),
            || {
                format!(
                    "materiál „{}“: neplatná nebo opakovaná pozice {}.",
                    material.name, preset.slot
                )
            },
        )?;
        let mut as_material = material.without_presets();
        as_material.apply(preset);
        check_material(&as_material, shaders)?;
    }
    check(
        material.preset.is_none_or(|slot| slots.contains(&slot)),
        || format!("materiál „{}“ ukazuje na prázdnou pozici.", material.name),
    )?;
    check(!material.name.trim().is_empty(), || {
        format!("materiál „{}“ má prázdný název.", material.id)
    })?;
    let (specs, colors) = match (material.effect, &material.shader) {
        (Effect::Custom, Some(id)) => shaders.get(id).cloned().ok_or_else(|| {
            ProjectError::Invalid(format!(
                "materiál „{}“ odkazuje na neexistující shader „{id}“.",
                material.name
            ))
        })?,
        (Effect::Custom, None) => {
            return Err(ProjectError::Invalid(format!(
                "materiálu „{}“ chybí shader.",
                material.name
            )));
        }
        (effect, shader) => {
            check(shader.is_none(), || {
                format!("vestavěný efekt materiálu „{}“ nemá shader.", material.name)
            })?;
            (builtin_specs(effect), Vec::new())
        }
    };
    check(
        material.colors.len() == colors.len()
            && colors.iter().all(|c| material.colors.contains_key(&c.key)),
        || format!("materiál „{}“: barvy neodpovídají shaderu.", material.name),
    )?;
    for key in material.params.keys() {
        check(specs.iter().any(|p| p.key == *key), || {
            format!("materiál „{}“ má neznámý parametr „{key}“.", material.name)
        })?;
    }
    for def in &specs {
        check(
            material
                .params
                .get(&def.key)
                .is_some_and(|v| v.is_finite() && (def.min..=def.max).contains(v)),
            || {
                format!(
                    "materiál „{}“: parametr „{}“ chybí nebo není v rozsahu {}–{}.",
                    material.name, def.key, def.min, def.max
                )
            },
        )?;
    }
    Ok(())
}

fn check(ok: bool, message: impl FnOnce() -> String) -> Result<(), ProjectError> {
    if ok {
        Ok(())
    } else {
        Err(ProjectError::Invalid(message()))
    }
}

fn check_range(what: &str, values: &[f32], min: f32, max: f32) -> Result<(), ProjectError> {
    check(
        values
            .iter()
            .all(|v| v.is_finite() && *v >= min && *v <= max),
        || format!("{what}: hodnota musí být v rozsahu {min} až {max}."),
    )
}

fn check_xform(what: &str, x: &Xform) -> Result<(), ProjectError> {
    check_range(
        &format!("{what}: pozice"),
        &x.position,
        -MAX_POSITION,
        MAX_POSITION,
    )?;
    check_range(
        &format!("{what}: rotace"),
        &x.rotation_deg,
        -MAX_ROTATION_DEG,
        MAX_ROTATION_DEG,
    )?;
    check_range(&format!("{what}: měřítko"), &x.scale, MIN_SCALE, MAX_SCALE)
}
