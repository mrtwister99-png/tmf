//! Datové typy Scan dílny. Fotky a masky patří jen k návrhu; do projektu se
//! ukládá pouze hotový mesh ([`ScanMeshAsset`] a jeho `.glb`).

use std::path::Path;
use std::sync::Arc;

use image::RgbaImage;
use serde::{Deserialize, Serialize};

use super::segment::{self, Mask, MaskSettings};

/// Delší strana obrázku, na kterém se počítá a kreslí maska.
pub const MASK_SIZE: u32 = 1024;
pub const MAX_PHOTOS: usize = 64;
/// Největší přijímaná fotka v pixelech.
const MAX_PHOTO_PIXELS: u64 = 80_000_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScanPreset {
    Front,
    FrontLeft,
    Left,
    BackLeft,
    Back,
    BackRight,
    Right,
    FrontRight,
    Top,
    Bottom,
    TopFront,
    TopBack,
    Custom,
}

impl ScanPreset {
    pub const ALL: [Self; 13] = [
        Self::Front,
        Self::FrontLeft,
        Self::Left,
        Self::BackLeft,
        Self::Back,
        Self::BackRight,
        Self::Right,
        Self::FrontRight,
        Self::Top,
        Self::Bottom,
        Self::TopFront,
        Self::TopBack,
        Self::Custom,
    ];

    /// (azimut, elevace) ve stupních; vlastní pozice pevné úhly nemá.
    pub fn angles(self) -> Option<(f32, f32)> {
        Some(match self {
            Self::Front => (0.0, 0.0),
            Self::FrontLeft => (45.0, 0.0),
            Self::Left => (90.0, 0.0),
            Self::BackLeft => (135.0, 0.0),
            Self::Back => (180.0, 0.0),
            Self::BackRight => (225.0, 0.0),
            Self::Right => (270.0, 0.0),
            Self::FrontRight => (315.0, 0.0),
            Self::Top => (0.0, 90.0),
            Self::Bottom => (0.0, -90.0),
            Self::TopFront => (0.0, 45.0),
            Self::TopBack => (180.0, 45.0),
            Self::Custom => return None,
        })
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Front => "Předek",
            Self::FrontLeft => "Zleva zepředu",
            Self::Left => "Levý bok",
            Self::BackLeft => "Zleva zezadu",
            Self::Back => "Zezadu",
            Self::BackRight => "Zprava zezadu",
            Self::Right => "Pravý bok",
            Self::FrontRight => "Zprava zepředu",
            Self::Top => "Vršek",
            Self::Bottom => "Spodek",
            Self::TopFront => "Shora zepředu",
            Self::TopBack => "Shora zezadu",
            Self::Custom => "Vlastní",
        }
    }

    pub fn hint(self) -> &'static str {
        match self {
            Self::Front => "Celý předmět čelem k objektivu",
            Self::Left => "Profil zleva — předek směřuje doprava",
            Self::Right => "Profil zprava — předek směřuje doleva",
            Self::Back => "Celý předmět zezadu, stejná výška v záběru",
            Self::Top => "Pohled shora, předek předmětu dole ve fotce",
            Self::Bottom => "Pohled zespodu, předek předmětu nahoře ve fotce",
            Self::TopFront | Self::TopBack => "Šikmo shora v úhlu 45°",
            Self::Custom => "Úhly nastavíš posuvníky",
            _ => "Šikmý pohled",
        }
    }

    /// Sady fotek pro rychlé založení (4, 5, 8 nebo 12 pohledů).
    pub fn set(count: usize) -> Vec<Self> {
        let around = [
            Self::Front,
            Self::FrontLeft,
            Self::Left,
            Self::BackLeft,
            Self::Back,
            Self::BackRight,
            Self::Right,
            Self::FrontRight,
        ];
        match count {
            4 => vec![Self::Front, Self::Left, Self::Right, Self::Back],
            5 => vec![Self::Front, Self::Left, Self::Right, Self::Back, Self::Top],
            8 => around.into_iter().chain([Self::Top]).collect(),
            _ => around
                .into_iter()
                .chain([Self::Top, Self::Bottom, Self::TopFront, Self::TopBack])
                .collect(),
        }
    }
}

/// Ruční srovnání siluety jedné fotky. Posun je v podílech velikosti siluety.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PhotoAlign {
    pub offset_x: f32,
    pub offset_y: f32,
    pub scale: f32,
    pub rotation_deg: f32,
}

impl Default for PhotoAlign {
    fn default() -> Self {
        Self {
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0,
            rotation_deg: 0.0,
        }
    }
}

/// Dekódovaná fotka: plná pro barvy a zmenšená pro masku.
#[derive(Debug)]
pub struct PhotoImage {
    pub full: RgbaImage,
    pub work: RgbaImage,
}

impl PhotoImage {
    pub fn new(full: RgbaImage) -> Self {
        let (w, h) = full.dimensions();
        let long = w.max(h).max(1);
        let work = if long > MASK_SIZE {
            let size = |v: u32| (v * MASK_SIZE / long).max(1);
            image::imageops::resize(&full, size(w), size(h), image::imageops::Triangle)
        } else {
            full.clone()
        };
        Self { full, work }
    }

    pub fn load(path: &Path) -> Result<Self, String> {
        let text = |e: image::ImageError| format!("Fotku se nepodařilo načíst: {e}");
        let (w, h) = image::image_dimensions(path).map_err(text)?;
        if u64::from(w) * u64::from(h) > MAX_PHOTO_PIXELS {
            return Err("Fotka je příliš velká (nejvýše 80 Mpx).".into());
        }
        Ok(Self::new(image::open(path).map_err(text)?.to_rgba8()))
    }
}

#[derive(Clone, Debug)]
pub struct ScanPhoto {
    pub id: String,
    pub name: String,
    /// `None` = pozice ze sady, do které se fotka teprve doplní.
    pub image: Option<Arc<PhotoImage>>,
    pub azimuth_deg: f32,
    pub elevation_deg: f32,
    pub preset: ScanPreset,
    pub enabled: bool,
    pub align: PhotoAlign,
    /// Místo kliknutí na pozadí, poměrné souřadnice 0–1.
    pub bg_sample: Option<(f32, f32)>,
    pub mask: Option<Mask>,
    /// Maska upravená štětcem; automatika ji nepřepisuje.
    pub mask_painted: bool,
    /// Vlastní tolerance této fotky místo společné.
    pub tolerance: Option<f32>,
}

impl ScanPhoto {
    pub fn new(id: String, preset: ScanPreset) -> Self {
        let (azimuth_deg, elevation_deg) = preset.angles().unwrap_or((0.0, 0.0));
        Self {
            id,
            name: preset.label().to_owned(),
            image: None,
            azimuth_deg,
            elevation_deg,
            preset,
            enabled: true,
            align: PhotoAlign::default(),
            bg_sample: None,
            mask: None,
            mask_painted: false,
            tolerance: None,
        }
    }

    pub fn set_preset(&mut self, preset: ScanPreset) {
        self.preset = preset;
        if let Some((azimuth, elevation)) = preset.angles() {
            self.azimuth_deg = azimuth;
            self.elevation_deg = elevation;
        }
    }

    pub fn set_image(&mut self, name: String, image: Arc<PhotoImage>) {
        self.name = name;
        self.image = Some(image);
        self.mask = None;
        self.mask_painted = false;
        self.bg_sample = None;
    }

    pub fn mask_settings(&self, settings: &ScanSettings) -> MaskSettings {
        MaskSettings {
            tolerance: self.tolerance.unwrap_or(settings.tolerance),
            dilate_radius: settings.dilate_radius,
            erode_radius: settings.erode_radius,
            keep_largest: settings.keep_largest,
            fill_holes: settings.fill_holes,
            bg_sample: self.bg_sample,
        }
    }

    /// Přepočítá automatickou masku, když se změnilo nastavení nebo chybí.
    pub fn refresh_mask(&mut self, settings: &ScanSettings) {
        let Some(image) = &self.image else {
            self.mask = None;
            return;
        };
        if self.mask_painted && self.mask.is_some() {
            return;
        }
        let wanted = self.mask_settings(settings);
        if self.mask.as_ref().and_then(|m| m.made_with) != Some(wanted) {
            self.mask = Some(segment::auto_mask(&image.work, &wanted));
        }
    }

    /// Zahodí ruční úpravy a vrátí automatickou masku.
    pub fn reset_mask(&mut self, settings: &ScanSettings) {
        self.mask = None;
        self.mask_painted = false;
        self.refresh_mask(settings);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MinAgree {
    All,
    AllButOne,
    Majority,
}

impl MinAgree {
    /// Kolik siluet z `views` musí voxel obsahovat. Pod třemi fotkami vždy
    /// všechny, jinak by se skoro nic neořízlo.
    pub fn required(self, views: usize) -> usize {
        if views < 3 {
            return views;
        }
        match self {
            Self::All => views,
            Self::AllButOne => views - 1,
            Self::Majority => views / 2 + 1,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColorMode {
    VertexColors,
    White,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Anchor {
    Center,
    Bottom,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quality {
    Fast,
    Balanced,
    Fine,
}

pub const RESOLUTIONS: [usize; 5] = [64, 96, 128, 192, 256];
pub const MAX_SMOOTHING: u32 = 10;

#[derive(Clone, Debug, PartialEq)]
pub struct ScanSettings {
    pub resolution: usize,
    pub tolerance: f32,
    pub dilate_radius: u32,
    pub erode_radius: u32,
    pub keep_largest: bool,
    pub fill_holes: bool,
    pub min_agree: MinAgree,
    pub smoothing_iters: u32,
    pub smoothing_strength: f32,
    pub inflation_enabled: bool,
    pub color_mode: ColorMode,
    pub real_height_cm: f32,
    pub real_width_cm: Option<f32>,
    pub real_depth_cm: Option<f32>,
    pub anchor: Anchor,
}

impl Default for ScanSettings {
    fn default() -> Self {
        Self {
            resolution: 128,
            tolerance: 38.0,
            dilate_radius: 2,
            erode_radius: 2,
            keep_largest: true,
            fill_holes: true,
            min_agree: MinAgree::All,
            smoothing_iters: 6,
            smoothing_strength: 0.45,
            inflation_enabled: true,
            color_mode: ColorMode::VertexColors,
            real_height_cm: 30.0,
            real_width_cm: None,
            real_depth_cm: None,
            anchor: Anchor::Bottom,
        }
    }
}

impl ScanSettings {
    pub fn apply_quality(&mut self, quality: Quality) {
        (self.resolution, self.smoothing_iters, self.min_agree) = match quality {
            Quality::Fast => (64, 4, MinAgree::AllButOne),
            Quality::Balanced => (128, 6, MinAgree::All),
            Quality::Fine => (192, 8, MinAgree::All),
        };
    }
}

/// Hotová síť v metrech.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ScannedMesh {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    /// sRGB 0–1.
    pub colors: Vec<[f32; 3]>,
    pub indices: Vec<u32>,
    pub width_m: f32,
    pub height_m: f32,
    pub depth_m: f32,
    pub accuracy: f32,
    pub view_count: usize,
    pub used_inflation: bool,
    pub warnings: Vec<String>,
}

impl ScannedMesh {
    pub fn vertex_count(&self) -> usize {
        self.positions.len()
    }

    pub fn triangle_count(&self) -> usize {
        self.indices.len() / 3
    }

    /// Nejmenší a největší roh obalového kvádru.
    pub fn bounds(&self) -> ([f32; 3], [f32; 3]) {
        if self.positions.is_empty() {
            return ([0.0; 3], [0.0; 3]);
        }
        let mut min = [f32::MAX; 3];
        let mut max = [f32::MIN; 3];
        for p in &self.positions {
            for axis in 0..3 {
                min[axis] = min[axis].min(p[axis]);
                max[axis] = max[axis].max(p[axis]);
            }
        }
        (min, max)
    }
}

/// Model uložený v projektu; geometrie je v souboru vedle něj.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScanMeshAsset {
    pub id: String,
    pub name: String,
    /// Cesta k `.glb` relativně ke složce projektu, s lomítky `/`.
    pub glb_path: String,
    pub width_m: f32,
    pub height_m: f32,
    pub depth_m: f32,
}

/// Vše, co ovlivňuje výsledek; podle rovnosti se pozná zastaralý náhled.
#[derive(Clone, Debug, PartialEq)]
struct Inputs {
    settings: ScanSettings,
    photos: Vec<PhotoInputs>,
}

#[derive(Clone, Debug, PartialEq)]
struct PhotoInputs {
    id: String,
    image: usize,
    angles: (f32, f32),
    align: PhotoAlign,
    bg_sample: Option<(f32, f32)>,
    tolerance: Option<f32>,
    painted: Option<u64>,
}

/// Rozpracovaný sken. Do scény se z něj dostane jen přes `Session`.
#[derive(Clone, Debug)]
pub struct ScanDraft {
    pub name: String,
    pub photos: Vec<ScanPhoto>,
    pub settings: ScanSettings,
    /// Poslední úspěšně postavený mesh.
    pub last_mesh: Option<Arc<ScannedMesh>>,
    pub last_error: Option<String>,
    built: Option<Inputs>,
    /// Stav naposledy použitý nebo uložený.
    kept: Option<Inputs>,
    next_photo: u32,
}

impl Default for ScanDraft {
    fn default() -> Self {
        Self {
            name: "Sken".into(),
            photos: Vec::new(),
            settings: ScanSettings::default(),
            last_mesh: None,
            last_error: None,
            built: None,
            kept: None,
            next_photo: 0,
        }
    }
}

impl ScanDraft {
    /// Přidá pozici pro fotku a vrátí její index.
    pub fn add_photo(&mut self, preset: ScanPreset) -> Result<usize, String> {
        if self.photos.len() >= MAX_PHOTOS {
            return Err(format!("Fotek může být nejvýše {MAX_PHOTOS}."));
        }
        self.next_photo += 1;
        let id = format!("photo-{}", self.next_photo);
        self.photos.push(ScanPhoto::new(id, preset));
        Ok(self.photos.len() - 1)
    }

    pub fn duplicate_photo(&mut self, index: usize) -> Result<usize, String> {
        let Some(mut copy) = self.photos.get(index).cloned() else {
            return Err("Není co duplikovat.".into());
        };
        let at = self.add_photo(copy.preset)?;
        copy.id = self.photos[at].id.clone();
        self.photos[at] = copy;
        Ok(at)
    }

    /// Fotky, které vstupují do výpočtu.
    pub fn used_photos(&self) -> impl Iterator<Item = &ScanPhoto> {
        self.photos
            .iter()
            .filter(|p| p.enabled && p.image.is_some())
    }

    fn inputs(&self) -> Inputs {
        Inputs {
            settings: self.settings.clone(),
            photos: self
                .used_photos()
                .map(|p| PhotoInputs {
                    id: p.id.clone(),
                    image: p.image.as_ref().map_or(0, |i| Arc::as_ptr(i) as usize),
                    angles: (p.azimuth_deg, p.elevation_deg),
                    align: p.align,
                    bg_sample: p.bg_sample,
                    tolerance: p.tolerance,
                    painted: p
                        .mask
                        .as_ref()
                        .filter(|_| p.mask_painted)
                        .map(|m| m.revision),
                })
                .collect(),
        }
    }

    /// Převezme výsledek výpočtu spuštěného nad kopií `built_from`.
    pub fn finish_build(&mut self, built_from: &Self, result: Result<ScannedMesh, String>) {
        match result {
            Ok(mesh) => {
                self.last_mesh = Some(Arc::new(mesh));
                self.built = Some(built_from.inputs());
                self.last_error = None;
            }
            // Poslední funkční náhled zůstává.
            Err(message) => self.last_error = Some(message),
        }
    }

    pub fn preview_is_current(&self) -> bool {
        self.last_mesh.is_some() && self.built.as_ref() == Some(&self.inputs())
    }

    /// Je v dílně práce, která by se odchodem ztratila?
    pub fn is_unsaved(&self) -> bool {
        self.used_photos().next().is_some() && self.kept.as_ref() != Some(&self.inputs())
    }

    pub fn mark_kept(&mut self) {
        self.kept = Some(self.inputs());
    }
}
