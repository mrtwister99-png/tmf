//! Rekonstrukce z libovolného počtu fotek. Port `pipeline.ts` z projektu
//! grokko, zobecněný z pěti pevných pohledů na azimut a elevaci. Na rozdíl od
//! předlohy se povrch nebere z obsazených kostiček, ale ze vzdáleností od
//! obrysů, takže na něm nejsou schody.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};

use glam::Vec3;
use rayon::prelude::*;

use super::segment::{self, Bounds, Mask};
use super::types::{Anchor, PhotoAlign, PhotoImage, ScanDraft, ScannedMesh};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Masking,
    Sdf,
    Voxels,
    Meshing,
    Smoothing,
}

impl Stage {
    pub const ALL: [Self; 5] = [
        Self::Masking,
        Self::Sdf,
        Self::Voxels,
        Self::Meshing,
        Self::Smoothing,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Masking => "Čtu masky",
            Self::Sdf => "Počítám vzdálenosti od obrysů",
            Self::Voxels => "Řežu objem ze siluet",
            Self::Meshing => "Sestavuju povrch",
            Self::Smoothing => "Vyhlazuju a barvím",
        }
    }

    /// Kde na ukazateli průběhu fáze začíná.
    pub fn start(self) -> f32 {
        match self {
            Self::Masking => 0.02,
            Self::Sdf => 0.15,
            Self::Voxels => 0.3,
            Self::Meshing => 0.65,
            Self::Smoothing => 0.82,
        }
    }
}

pub const CANCELLED: &str = "Výpočet zrušen.";

/// Směr ke kameře, doprava a nahoru ve fotce. Azimut 0 = zepředu (+Z),
/// 90 = z levé strany diváka (−X). Při pohledu shora je předek dole.
pub fn view_axes(azimuth_deg: f32, elevation_deg: f32) -> (Vec3, Vec3, Vec3) {
    let (sa, ca) = azimuth_deg.to_radians().sin_cos();
    let (se, ce) = elevation_deg.to_radians().sin_cos();
    let toward = Vec3::new(-sa * ce, se, ca * ce);
    let right = Vec3::new(ca, 0.0, sa);
    let up = Vec3::new(sa * se, ce, -ca * se);
    (toward, right, up)
}

/// Rozměr kvádru objektu promítnutý do směru `axis`.
fn span(size: Vec3, axis: Vec3) -> f32 {
    size.dot(axis.abs())
}

/// Připravená fotka: silueta a to, jak na ni promítnout bod objektu.
struct View<'a> {
    image: &'a PhotoImage,
    mask: &'a Mask,
    bounds: Bounds,
    toward: Vec3,
    right: Vec3,
    up: Vec3,
    align: PhotoAlign,
    azimuth: f32,
    elevation: f32,
    /// Pixelů masky na metr vodorovně a svisle.
    scale: (f32, f32),
    /// Vzdálenost pixelu od obrysu v pixelech, uvnitř záporná.
    field: Vec<f32>,
}

impl View<'_> {
    fn is_axis_aligned(&self) -> bool {
        let right_angle = |a: f32| (a / 90.0 - (a / 90.0).round()).abs() < 0.01;
        right_angle(self.azimuth) && right_angle(self.elevation)
    }

    /// Měřítko podle rozměrů objektu. Čelní, boční a horní pohled roztáhne
    /// siluetu na celý kvádr jako grokko, šikmý má jedno měřítko pro obě osy.
    fn fit(&mut self, size: Vec3) {
        let x = self.bounds.w.saturating_sub(1).max(1) as f32 / span(size, self.right);
        let y = self.bounds.h.saturating_sub(1).max(1) as f32 / span(size, self.up);
        self.scale = if self.is_axis_aligned() {
            (x, y)
        } else if self.elevation.abs() < 0.01 {
            (y, y)
        } else {
            (x.max(y), x.max(y))
        };
    }

    /// Bod vůči středu objektu → pixel masky.
    fn pixel(&self, p: Vec3) -> (f32, f32) {
        // Posun, měřítko a otočení siluety se na bodu vrací zpět.
        let mut x = p.dot(self.right) * self.scale.0 - self.align.offset_x * self.bounds.w as f32;
        let mut y = -p.dot(self.up) * self.scale.1 - self.align.offset_y * self.bounds.h as f32;
        if self.align.rotation_deg != 0.0 {
            let (s, c) = self.align.rotation_deg.to_radians().sin_cos();
            (x, y) = (x * c + y * s, -x * s + y * c);
        }
        let zoom = self.align.scale.max(0.01);
        let half = |v: usize| v.saturating_sub(1) as f32 * 0.5;
        (
            self.bounds.x as f32 + half(self.bounds.w) + x / zoom,
            self.bounds.y as f32 + half(self.bounds.h) + y / zoom,
        )
    }

    fn inside(&self, p: Vec3) -> bool {
        let (x, y) = self.pixel(p);
        let (ix, iy) = (x.round(), y.round());
        ix >= 0.0
            && iy >= 0.0
            && (ix as usize) < self.mask.width
            && (iy as usize) < self.mask.height
            && self.mask.at(ix as usize, iy as usize)
    }

    /// Vzdálenost bodu od siluety v metrech, uvnitř záporná.
    fn distance(&self, p: Vec3) -> f32 {
        let (x, y) = self.pixel(p);
        let (w, h) = (self.mask.width, self.mask.height);
        // Za okrajem fotky se vzdálenost dál zvětšuje.
        let beyond = (-x)
            .max(x - (w - 1) as f32)
            .max(-y)
            .max(y - (h - 1) as f32)
            .max(0.0);
        let pixels = bilinear(&self.field, w, h, x, y) + beyond;
        pixels * self.align.scale.max(0.01) / ((self.scale.0 + self.scale.1) * 0.5)
    }

    /// Barva plné fotky v místě bodu (bilineárně).
    fn color(&self, p: Vec3) -> [f32; 3] {
        let (x, y) = self.pixel(p);
        let full = &self.image.full;
        let (w, h) = full.dimensions();
        let x = (x * w as f32 / self.mask.width as f32).clamp(0.0, (w - 1) as f32);
        let y = (y * h as f32 / self.mask.height as f32).clamp(0.0, (h - 1) as f32);
        let (x0, y0) = (x as u32, y as u32);
        let (x1, y1) = ((x0 + 1).min(w - 1), (y0 + 1).min(h - 1));
        let (tx, ty) = (x - x0 as f32, y - y0 as f32);
        [0, 1, 2].map(|c| {
            let at = |x, y| f32::from(full.get_pixel(x, y)[c]) / 255.0;
            (at(x0, y0) * (1.0 - tx) + at(x1, y0) * tx) * (1.0 - ty)
                + (at(x0, y1) * (1.0 - tx) + at(x1, y1) * tx) * ty
        })
    }
}

/// Hodnota rastru mezi pixely; mimo obrázek platí nejbližší okraj.
fn bilinear(data: &[f32], w: usize, h: usize, x: f32, y: f32) -> f32 {
    let x = x.clamp(0.0, (w - 1) as f32);
    let y = y.clamp(0.0, (h - 1) as f32);
    let (x0, y0) = (x as usize, y as usize);
    let (x1, y1) = ((x0 + 1).min(w - 1), (y0 + 1).min(h - 1));
    let (tx, ty) = (x - x0 as f32, y - y0 as f32);
    let row = |y: usize| data[y * w + x0] * (1.0 - tx) + data[y * w + x1] * tx;
    row(y0) * (1.0 - ty) + row(y1) * ty
}

/// Vzdálenost od obrysu masky v pixelech: uvnitř záporná, venku kladná,
/// nula leží mezi posledním pixelem uvnitř a prvním venku.
fn signed_field(mask: &Mask) -> Vec<f32> {
    let (w, h) = (mask.width, mask.height);
    let inverted: Vec<u8> = mask.data.iter().map(|v| 255 - *v).collect();
    let inner = segment::distance_transform(&mask.data, w, h);
    let outer = segment::distance_transform(&inverted, w, h);
    inner
        .iter()
        .zip(&outer)
        .map(|(inner, outer)| {
            if *inner > 0.0 {
                0.5 - inner
            } else {
                outer - 0.5
            }
        })
        .collect()
}

/// Rozdíl dvou úhlů ve stupních, 0 až 180.
fn angle_between(a: f32, b: f32) -> f32 {
    let d = (a - b).rem_euclid(360.0);
    d.min(360.0 - d)
}

fn find<'v, 'a>(views: &'v [View<'a>], azimuth: f32) -> Option<&'v View<'a>> {
    views
        .iter()
        .find(|v| v.elevation.abs() <= 15.0 && angle_between(v.azimuth, azimuth) <= 15.0)
}

/// Šířka, výška a hloubka objektu v centimetrech.
fn estimate_axes(views: &[View], height: f32, width: Option<f32>, depth: Option<f32>) -> Vec3 {
    let front = find(views, 0.0).or_else(|| find(views, 180.0));
    let side = find(views, 90.0).or_else(|| find(views, 270.0));
    let top = views.iter().find(|v| v.elevation.abs() >= 75.0);
    let aspect = |v: &View| v.bounds.w as f32 / v.bounds.h.max(1) as f32;
    let mut width = width.or_else(|| front.map(|v| height * aspect(v)));
    let mut depth = depth.or_else(|| side.map(|v| height * aspect(v)));
    if let Some(top) = top {
        width = width.or_else(|| depth.map(|d| d * aspect(top)));
        depth = depth.or_else(|| width.map(|w| w / aspect(top)));
    }
    let width = width.unwrap_or(height * 0.42);
    let depth = depth.unwrap_or(width * 0.48);
    Vec3::new(width.max(0.2), height, depth.max(0.2))
}

/// Říkají fotky něco o hloubce? Stačí dvě, jejichž směry svírají 30–150°.
fn has_depth_information(views: &[View]) -> bool {
    let limit = 30f32.to_radians().cos();
    views.iter().enumerate().any(|(i, a)| {
        views[i + 1..]
            .iter()
            .any(|b| a.toward.dot(b.toward).abs() < limit)
    })
}

/// Vypouklost ze siluety: kruhový průřez podle vzdálenosti od okraje.
struct Inflation {
    field: Vec<f32>,
    view: usize,
}

impl Inflation {
    fn new(views: &[View]) -> Self {
        let view = views
            .iter()
            .position(|v| v.elevation.abs() <= 15.0)
            .unwrap_or(0);
        let mask = views[view].mask;
        let mut field = segment::distance_transform(&mask.data, mask.width, mask.height);
        let max = field.iter().copied().fold(0.001, f32::max);
        for d in &mut field {
            *d = (*d * (2.0 * max - *d)).max(0.0).sqrt() / max;
        }
        Self { field, view }
    }

    /// O kolik metrů bod přesahuje vypouklost (záporné = uvnitř).
    fn distance(&self, views: &[View], size: Vec3, p: Vec3) -> f32 {
        let view = &views[self.view];
        let (x, y) = view.pixel(p);
        let radius = bilinear(&self.field, view.mask.width, view.mask.height, x, y);
        p.dot(view.toward).abs() - (radius + 0.02) * span(size, view.toward) * 0.5
    }
}

const TETS: [[usize; 4]; 6] = [
    [0, 1, 2, 6],
    [0, 2, 3, 6],
    [0, 3, 7, 6],
    [0, 7, 4, 6],
    [0, 4, 5, 6],
    [0, 5, 1, 6],
];

const CORNER: [[usize; 3]; 8] = [
    [0, 0, 0],
    [1, 0, 0],
    [1, 1, 0],
    [0, 1, 0],
    [0, 0, 1],
    [1, 0, 1],
    [1, 1, 1],
    [0, 1, 1],
];

/// Povrch v souřadnicích mřížky. Trojúhelníky míří ven (od záporných hodnot).
fn marching_tetra(sdf: &[f32], n: usize) -> (Vec<Vec3>, Vec<u32>) {
    let mut positions: Vec<Vec3> = Vec::new();
    let mut indices = Vec::new();
    let mut cache: HashMap<u64, u32> = HashMap::new();
    let offsets = CORNER.map(|[x, y, z]| x + y * n + z * n * n);
    for z in 0..n - 1 {
        for y in 0..n - 1 {
            for x in 0..n - 1 {
                let base = x + y * n + z * n * n;
                let ids = offsets.map(|o| base + o);
                let vals = ids.map(|i| sdf[i]);
                let inside = vals.iter().filter(|v| **v < 0.0).count();
                if inside == 0 || inside == 8 {
                    continue;
                }
                let pos = CORNER.map(|[dx, dy, dz]| {
                    Vec3::new((x + dx) as f32, (y + dy) as f32, (z + dz) as f32)
                });
                for tet in TETS {
                    let mut inn = [0; 4];
                    let mut out = [0; 4];
                    let (mut ni, mut no) = (0, 0);
                    for c in tet {
                        if vals[c] < 0.0 {
                            inn[ni] = c;
                            ni += 1;
                        } else {
                            out[no] = c;
                            no += 1;
                        }
                    }
                    if ni == 0 || no == 0 {
                        continue;
                    }
                    let mut edge = |p: usize, q: usize| {
                        let (lo, hi) = (ids[p].min(ids[q]), ids[p].max(ids[q]));
                        let key = (lo as u64) << 32 | hi as u64;
                        *cache.entry(key).or_insert_with(|| {
                            let t = (vals[p] / (vals[p] - vals[q])).clamp(0.0, 1.0);
                            positions.push(pos[p].lerp(pos[q], t));
                            (positions.len() - 1) as u32
                        })
                    };
                    let mut triangles = [[0; 3]; 2];
                    let count = match (ni, no) {
                        (1, _) => {
                            triangles[0] = [0, 1, 2].map(|i| edge(inn[0], out[i]));
                            1
                        }
                        (_, 1) => {
                            triangles[0] = [0, 1, 2].map(|i| edge(inn[i], out[0]));
                            1
                        }
                        _ => {
                            let q = [
                                edge(inn[0], out[0]),
                                edge(inn[0], out[1]),
                                edge(inn[1], out[1]),
                                edge(inn[1], out[0]),
                            ];
                            triangles = [[q[0], q[1], q[2]], [q[0], q[2], q[3]]];
                            2
                        }
                    };
                    let centre = |list: &[usize]| {
                        list.iter().map(|c| pos[*c]).sum::<Vec3>() / list.len() as f32
                    };
                    let outward = centre(&out[..no]) - centre(&inn[..ni]);
                    for [a, b, c] in triangles.into_iter().take(count) {
                        let [pa, pb, pc] = [a, b, c].map(|i| positions[i as usize]);
                        if (pb - pa).cross(pc - pa).dot(outward) < 0.0 {
                            indices.extend([a, c, b]);
                        } else {
                            indices.extend([a, b, c]);
                        }
                    }
                }
            }
        }
    }
    (positions, indices)
}

pub fn compute_normals(positions: &[Vec3], indices: &[u32]) -> Vec<Vec3> {
    let mut normals = vec![Vec3::ZERO; positions.len()];
    for tri in indices.chunks_exact(3) {
        let [a, b, c] = [tri[0], tri[1], tri[2]].map(|i| i as usize);
        let n = (positions[b] - positions[a]).cross(positions[c] - positions[a]);
        for i in [a, b, c] {
            normals[i] += n;
        }
    }
    normals
        .into_iter()
        .map(|n| n.try_normalize().unwrap_or(Vec3::Y))
        .collect()
}

fn laplacian_smooth(positions: &mut Vec<Vec3>, indices: &[u32], iterations: u32, strength: f32) {
    if iterations == 0 {
        return;
    }
    let mut edges: Vec<(u32, u32)> = indices
        .chunks_exact(3)
        .flat_map(|t| [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])])
        .flat_map(|(a, b)| [(a, b), (b, a)])
        .collect();
    edges.par_sort_unstable();
    edges.dedup();
    // Sousedé vrcholu `i` jsou v `edges[start[i]..start[i + 1]]`.
    let mut start = vec![0_usize; positions.len() + 1];
    for (a, _) in &edges {
        start[*a as usize + 1] += 1;
    }
    for i in 1..start.len() {
        start[i] += start[i - 1];
    }
    for _ in 0..iterations {
        let next: Vec<Vec3> = positions
            .par_iter()
            .enumerate()
            .map(|(i, p)| {
                let near = &edges[start[i]..start[i + 1]];
                if near.is_empty() {
                    return *p;
                }
                let sum: Vec3 = near.iter().map(|(_, b)| positions[*b as usize]).sum();
                p.lerp(sum / near.len() as f32, strength)
            })
            .collect();
        *positions = next;
    }
}

fn accuracy_and_warnings(views: &[View], used_inflation: bool) -> (f32, Vec<String>) {
    let front = find(views, 0.0).is_some();
    let back = find(views, 180.0).is_some();
    let left = find(views, 90.0).is_some();
    let right = find(views, 270.0).is_some();
    let top = views.iter().any(|v| v.elevation >= 40.0);
    // Největší mezera mezi azimuty vodorovných pohledů.
    let mut azimuths: Vec<f32> = views
        .iter()
        .filter(|v| v.elevation.abs() < 60.0)
        .map(|v| v.azimuth.rem_euclid(360.0))
        .collect();
    azimuths.sort_by(f32::total_cmp);
    let wrap = azimuths
        .first()
        .zip(azimuths.last())
        .map_or(360.0, |(first, last)| 360.0 - (last - first));
    let gap = azimuths
        .windows(2)
        .map(|w| w[1] - w[0])
        .fold(wrap, f32::max);

    let (xy, zy) = (front || back, left || right);
    let mut score = 0.28 + views.len() as f32 * 0.14;
    for (applies, bonus) in [
        (xy && zy, 0.16),
        (top && (xy || zy), 0.08),
        (front && back, 0.04),
        (left && right, 0.04),
        (views.len() > 2 && gap > 150.0, -0.04),
        (used_inflation, -0.12),
    ] {
        if applies {
            score += bonus;
        }
    }
    let mut warnings = Vec::new();
    let mut warn = |text: &str| warnings.push(text.to_owned());
    if views.len() == 1 {
        warn("Jen 1 fotka – hloubka je odhad ze siluety.");
    } else if !zy {
        warn("Chybí boční pohled – hloubka je odhad.");
    }
    if !xy {
        warn("Chybí pohled zepředu nebo zezadu – šířka je odhad.");
    }
    if !top {
        warn("Chybí pohled shora.");
    }
    (score.clamp(0.22, 0.96), warnings)
}

/// Souřadnice mřížky → poměrná poloha 0–1 uvnitř kvádru.
fn relative(v: f32, n: usize) -> f32 {
    (v - 1.0) / (n - 3) as f32
}

/// Postaví mesh z návrhu. Volá se na pozadí; `cancel` se kontroluje průběžně.
pub fn reconstruct(
    draft: &ScanDraft,
    progress: &(dyn Fn(Stage) + Sync),
    cancel: &AtomicBool,
) -> Result<ScannedMesh, String> {
    let check = || {
        if cancel.load(Ordering::Relaxed) {
            Err(CANCELLED.to_owned())
        } else {
            Ok(())
        }
    };
    let settings = &draft.settings;
    let height_cm = settings.real_height_cm;
    let valid = |v: f32| v.is_finite() && (0.5..=10_000.0).contains(&v);
    if !valid(height_cm)
        || [settings.real_width_cm, settings.real_depth_cm]
            .iter()
            .flatten()
            .any(|v| !valid(*v))
    {
        return Err("Zadej skutečné rozměry v rozsahu 0,5 cm až 100 m.".into());
    }

    progress(Stage::Masking);
    let mut photos: Vec<_> = draft.used_photos().cloned().collect();
    if photos.is_empty() {
        return Err("Nahraj aspoň jednu fotku předmětu.".into());
    }
    photos.par_iter_mut().for_each(|p| p.refresh_mask(settings));
    check()?;

    let mut views = Vec::with_capacity(photos.len());
    for photo in &photos {
        let (Some(image), Some(mask)) = (&photo.image, &photo.mask) else {
            continue;
        };
        let Some(bounds) = segment::mask_bounds(&mask.data, mask.width, mask.height, 2) else {
            return Err(format!(
                "Na fotce „{}“ není vidět předmět — uprav masku.",
                photo.name
            ));
        };
        let (toward, right, up) = view_axes(photo.azimuth_deg, photo.elevation_deg);
        views.push(View {
            image,
            mask,
            bounds,
            toward,
            right,
            up,
            align: photo.align,
            azimuth: photo.azimuth_deg,
            elevation: photo.elevation_deg,
            scale: (1.0, 1.0),
            field: Vec::new(),
        });
    }
    progress(Stage::Sdf);
    views
        .par_iter_mut()
        .for_each(|view| view.field = signed_field(view.mask));
    check()?;

    let size = estimate_axes(
        &views,
        height_cm,
        settings.real_width_cm,
        settings.real_depth_cm,
    ) * 0.01;
    for view in &mut views {
        view.fit(size);
    }
    let used_inflation = settings.inflation_enabled && !has_depth_information(&views);
    let inflation = used_inflation.then(|| Inflation::new(&views));
    let required = settings.min_agree.required(views.len());

    progress(Stage::Voxels);
    let n = settings.resolution.clamp(16, 256);
    // Daleko od povrchu na přesné hodnotě nezáleží.
    let band = size.max_element() / (n - 3) as f32 * 2.0;
    let mut sdf = vec![band; n * n * n];
    sdf.par_chunks_mut(n * n)
        .enumerate()
        .for_each(|(z, slice)| {
            if z == 0 || z == n - 1 || cancel.load(Ordering::Relaxed) {
                return;
            }
            let mut distances = vec![0.0; views.len()];
            for y in 1..n - 1 {
                for x in 1..n - 1 {
                    // Bod vůči středu objektu.
                    let cell = Vec3::new(x as f32, y as f32, z as f32);
                    let p = (cell.map(|v| relative(v, n)) - 0.5) * size;
                    // Bod patří dovnitř, když je v `required` siluetách: rozhoduje
                    // tedy `required`-tá nejmenší vzdálenost.
                    let mut spare = views.len() - required;
                    let mut value = band;
                    let mut outside = false;
                    for (view, distance) in views.iter().zip(&mut distances) {
                        *distance = view.distance(p);
                        if *distance >= band {
                            if spare == 0 {
                                outside = true;
                                break;
                            }
                            spare -= 1;
                        }
                    }
                    if !outside {
                        distances.sort_unstable_by(f32::total_cmp);
                        value = distances[required - 1];
                        if let Some(inflation) = &inflation {
                            value = value.max(inflation.distance(&views, size, p));
                        }
                    }
                    // Přesná nula by dala trojúhelníky bez plochy.
                    let value = value.clamp(-band, band);
                    slice[y * n + x] = if value == 0.0 { band * 1e-4 } else { value };
                }
            }
        });
    check()?;
    if sdf.iter().filter(|v| **v < 0.0).count() < 24 {
        return Err("Objem vyšel prázdný. Uprav masky, nebo přidej další pohled.".into());
    }

    progress(Stage::Meshing);
    let (mut positions, indices) = marching_tetra(&sdf, n);
    drop(sdf);
    if indices.len() < 9 {
        return Err("Povrch se nepodařilo sestavit. Zkus jinou masku nebo další pohled.".into());
    }
    for p in &mut positions {
        *p = (p.map(|v| relative(v, n)) - 0.5) * size;
    }
    check()?;

    progress(Stage::Smoothing);
    laplacian_smooth(
        &mut positions,
        &indices,
        settings.smoothing_iters,
        settings.smoothing_strength.clamp(0.0, 1.0),
    );
    check()?;

    // Barva z nejlépe natočené fotky, ještě v souřadnicích před přeměřením.
    let normals = compute_normals(&positions, &indices);
    let colors: Vec<[f32; 3]> = positions
        .par_iter()
        .zip(&normals)
        .map(|(p, normal)| {
            let mut best: Option<(f32, &View)> = None;
            for view in &views {
                let facing = normal.dot(view.toward);
                if facing >= 0.02 && best.is_none_or(|(f, _)| facing >= f) && view.inside(*p) {
                    best = Some((facing, view));
                }
            }
            best.map_or([0.72, 0.71, 0.68], |(_, view)| view.color(*p))
        })
        .collect();

    // Výška přesně podle zadání; šířka a hloubka jen když je uživatel zadal.
    let (mut min, mut max) = (Vec3::MAX, Vec3::MIN);
    for p in &positions {
        min = min.min(*p);
        max = max.max(*p);
    }
    let extent = (max - min).max(Vec3::splat(1e-6));
    let uniform = height_cm * 0.01 / extent.y;
    let factor = Vec3::new(
        settings
            .real_width_cm
            .map_or(uniform, |w| w * 0.01 / extent.x),
        uniform,
        settings
            .real_depth_cm
            .map_or(uniform, |d| d * 0.01 / extent.z),
    );
    let lift = match settings.anchor {
        Anchor::Bottom => 0.0,
        Anchor::Center => extent.y * factor.y * 0.5,
    };
    let middle = Vec3::new((min.x + max.x) * 0.5, min.y, (min.z + max.z) * 0.5);
    for p in &mut positions {
        *p = (*p - middle) * factor - Vec3::Y * lift;
    }
    let normals = compute_normals(&positions, &indices);
    let out = extent * factor;
    let (accuracy, warnings) = accuracy_and_warnings(&views, used_inflation);

    Ok(ScannedMesh {
        positions: positions.iter().map(Vec3::to_array).collect(),
        normals: normals.iter().map(Vec3::to_array).collect(),
        colors,
        indices,
        width_m: out.x,
        height_m: out.y,
        depth_m: out.z,
        accuracy,
        view_count: views.len(),
        used_inflation,
        warnings,
    })
}
