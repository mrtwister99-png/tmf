//! Oddělení předmětu od pozadí. Port `segment.ts` z projektu grokko: záplava
//! od okraje, záložní prahování, největší souvislá část a zaplnění děr.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use image::RgbaImage;

static REVISION: AtomicU64 = AtomicU64::new(1);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MaskSettings {
    pub tolerance: f32,
    pub dilate_radius: u32,
    pub erode_radius: u32,
    pub keep_largest: bool,
    pub fill_holes: bool,
    pub bg_sample: Option<(f32, f32)>,
}

impl Default for MaskSettings {
    fn default() -> Self {
        Self {
            tolerance: 38.0,
            dilate_radius: 2,
            erode_radius: 2,
            keep_largest: true,
            fill_holes: true,
            bg_sample: None,
        }
    }
}

/// Maska 0 / 255 v rozlišení zmenšené fotky.
#[derive(Clone, Debug)]
pub struct Mask {
    pub width: usize,
    pub height: usize,
    pub data: Arc<Vec<u8>>,
    /// Mění se s každou úpravou; slouží k poznání zastaralého náhledu.
    pub revision: u64,
    /// Nastavení, se kterým masku spočítala automatika.
    pub made_with: Option<MaskSettings>,
}

impl Mask {
    pub fn new(width: usize, height: usize, data: Vec<u8>) -> Self {
        debug_assert_eq!(data.len(), width * height);
        Self {
            width,
            height,
            data: Arc::new(data),
            revision: REVISION.fetch_add(1, Ordering::Relaxed),
            made_with: None,
        }
    }

    pub fn at(&self, x: usize, y: usize) -> bool {
        self.data[y * self.width + x] > 127
    }

    pub fn is_empty(&self) -> bool {
        !self.data.iter().any(|v| *v > 127)
    }

    fn touch(&mut self) {
        self.revision = REVISION.fetch_add(1, Ordering::Relaxed);
    }

    /// Kruhový štětec nebo guma; souřadnice v pixelech masky.
    pub fn paint(&mut self, cx: f32, cy: f32, radius: f32, add: bool) {
        let (w, h) = (self.width, self.height);
        let data = Arc::make_mut(&mut self.data);
        let from = |c: f32| (c - radius).floor().max(0.0) as usize;
        let to = |c: f32, limit: usize| ((c + radius).ceil().max(0.0) as usize).min(limit - 1);
        let value = if add { 255 } else { 0 };
        for y in from(cy)..=to(cy, h) {
            for x in from(cx)..=to(cx, w) {
                let (dx, dy) = (x as f32 - cx, y as f32 - cy);
                if dx * dx + dy * dy <= radius * radius {
                    data[y * w + x] = value;
                }
            }
        }
        self.touch();
    }

    pub fn fill(&mut self, value: bool) {
        Arc::make_mut(&mut self.data).fill(if value { 255 } else { 0 });
        self.touch();
    }

    pub fn invert(&mut self) {
        for v in Arc::make_mut(&mut self.data) {
            *v = 255 - *v;
        }
        self.touch();
    }
}

/// Obdélník kolem masky.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bounds {
    pub x: usize,
    pub y: usize,
    pub w: usize,
    pub h: usize,
}

pub fn mask_bounds(mask: &[u8], w: usize, h: usize, pad: usize) -> Option<Bounds> {
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
    for y in 0..h {
        for x in 0..w {
            if mask[y * w + x] > 127 {
                x0 = x0.min(x);
                y0 = y0.min(y);
                x1 = x1.max(x);
                y1 = y1.max(y);
            }
        }
    }
    if x0 == w {
        return None;
    }
    let (x0, y0) = (x0.saturating_sub(pad), y0.saturating_sub(pad));
    let (x1, y1) = ((x1 + pad).min(w - 1), (y1 + pad).min(h - 1));
    Some(Bounds {
        x: x0,
        y: y0,
        w: x1 - x0 + 1,
        h: y1 - y0 + 1,
    })
}

fn color_dist(a: [f32; 3], b: [f32; 3]) -> f32 {
    let [dr, dg, db] = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    (2.0 * dr * dr + 4.0 * dg * dg + 3.0 * db * db).sqrt()
}

fn median(values: &mut [u8]) -> f32 {
    if values.is_empty() {
        return 0.0;
    }
    values.sort_unstable();
    f32::from(values[values.len() / 2])
}

/// Čtvercové rozšíření (`grow`) nebo zúžení masky. Dva průchody po osách dají
/// stejný výsledek jako původní čtvercové okno. Za okrajem je prázdno.
fn morph(src: &[u8], w: usize, h: usize, radius: usize, grow: bool) -> Vec<u8> {
    if radius == 0 {
        return src.to_vec();
    }
    let pass = |src: &[u8], len: usize, lines: usize, step: usize, line_step: usize| {
        let mut out = vec![0; src.len()];
        for line in 0..lines {
            let start = line * line_step;
            for i in 0..len {
                let lo = i.saturating_sub(radius);
                let hi = (i + radius).min(len - 1);
                let mut window = (lo..=hi).map(|j| src[start + j * step] > 127);
                let on = if grow {
                    window.any(|v| v)
                } else {
                    i >= radius && i + radius < len && window.all(|v| v)
                };
                out[start + i * step] = if on { 255 } else { 0 };
            }
        }
        out
    };
    let rows = pass(src, w, h, 1, w);
    pass(&rows, h, w, w, 1)
}

fn neighbours(p: usize, w: usize, h: usize) -> impl Iterator<Item = usize> {
    let (x, y) = (p % w, p / w);
    [
        (x > 0).then(|| p - 1),
        (x + 1 < w).then(|| p + 1),
        (y > 0).then(|| p - w),
        (y + 1 < h).then(|| p + w),
    ]
    .into_iter()
    .flatten()
}

/// Souvislá oblast bodů splňujících `inside`, do které patří `start`.
fn component(
    start: usize,
    w: usize,
    h: usize,
    seen: &mut [bool],
    inside: impl Fn(usize) -> bool,
) -> Vec<usize> {
    seen[start] = true;
    let mut found = vec![start];
    let mut next = 0;
    while next < found.len() {
        let p = found[next];
        next += 1;
        for n in neighbours(p, w, h) {
            if !seen[n] && inside(n) {
                seen[n] = true;
                found.push(n);
            }
        }
    }
    found
}

fn keep_largest(mask: &[u8], w: usize, h: usize) -> Vec<u8> {
    let mut seen = vec![false; mask.len()];
    let mut best = Vec::new();
    for i in 0..mask.len() {
        if mask[i] > 127 && !seen[i] {
            let part = component(i, w, h, &mut seen, |n| mask[n] > 127);
            if part.len() > best.len() {
                best = part;
            }
        }
    }
    let mut out = vec![0; mask.len()];
    for i in best {
        out[i] = 255;
    }
    out
}

/// Zaplní uzavřené díry menší než 8 % obrázku.
fn fill_interior_holes(mask: &[u8], w: usize, h: usize) -> Vec<u8> {
    let mut seen = vec![false; mask.len()];
    let empty = |n: usize| mask[n] <= 127;
    let border = (0..w)
        .flat_map(|x| [x, (h - 1) * w + x])
        .chain((0..h).flat_map(|y| [y * w, y * w + w - 1]));
    for p in border {
        if empty(p) && !seen[p] {
            component(p, w, h, &mut seen, empty);
        }
    }
    let mut out = mask.to_vec();
    let limit = mask.len() as f32 * 0.08;
    for i in 0..mask.len() {
        if empty(i) && !seen[i] {
            let hole = component(i, w, h, &mut seen, empty);
            if (hole.len() as f32) < limit {
                for p in hole {
                    out[p] = 255;
                }
            }
        }
    }
    out
}

/// Pozadí jako medián okraje, nebo okolí bodu, na který uživatel klikl.
fn background(image: &RgbaImage, sample: Option<(f32, f32)>) -> [f32; 3] {
    let (w, h) = (image.width(), image.height());
    let mut channels: [Vec<u8>; 3] = Default::default();
    let mut take = |x: u32, y: u32| {
        let pixel = image.get_pixel(x, y);
        for (c, list) in channels.iter_mut().enumerate() {
            list.push(pixel[c]);
        }
    };
    match sample {
        Some((u, v)) => {
            let cx = (u.clamp(0.0, 1.0) * (w - 1) as f32) as u32;
            let cy = (v.clamp(0.0, 1.0) * (h - 1) as f32) as u32;
            for y in cy.saturating_sub(3)..=(cy + 3).min(h - 1) {
                for x in cx.saturating_sub(3)..=(cx + 3).min(w - 1) {
                    take(x, y);
                }
            }
        }
        None => {
            let border = 3;
            for y in 0..h {
                for x in 0..w {
                    if y < border || y + border >= h || x < border || x + border >= w {
                        take(x, y);
                    }
                }
            }
        }
    }
    [0, 1, 2].map(|c| median(&mut channels[c]))
}

pub fn auto_mask(image: &RgbaImage, settings: &MaskSettings) -> Mask {
    let (w, h) = (image.width() as usize, image.height() as usize);
    if w == 0 || h == 0 {
        return Mask::new(w, h, Vec::new());
    }
    let rgb: Vec<[f32; 3]> = image
        .pixels()
        .map(|p| [0, 1, 2].map(|c| f32::from(p[c])))
        .collect();
    let bg_color = background(image, settings.bg_sample);
    let tolerance = settings.tolerance;

    // Záplava pozadí od okraje: podobnost s pozadím nebo se sousedem.
    let mut bg = vec![false; w * h];
    let mut stack = Vec::new();
    let try_push = |p: usize, from: [f32; 3], bg: &mut Vec<bool>, stack: &mut Vec<usize>| {
        if !bg[p]
            && (color_dist(rgb[p], bg_color) < tolerance * 1.15
                || color_dist(rgb[p], from) < tolerance * 0.85)
        {
            bg[p] = true;
            stack.push(p);
        }
    };
    for x in 0..w {
        try_push(x, bg_color, &mut bg, &mut stack);
        try_push((h - 1) * w + x, bg_color, &mut bg, &mut stack);
    }
    for y in 0..h {
        try_push(y * w, bg_color, &mut bg, &mut stack);
        try_push(y * w + w - 1, bg_color, &mut bg, &mut stack);
    }
    while let Some(p) = stack.pop() {
        for n in neighbours(p, w, h) {
            try_push(n, rgb[p], &mut bg, &mut stack);
        }
    }
    let mut mask: Vec<u8> = bg.iter().map(|b| if *b { 0 } else { 255 }).collect();

    let ratio = mask.iter().filter(|v| **v > 0).count() as f32 / mask.len() as f32;
    if !(0.015..=0.88).contains(&ratio) {
        mask = otsu(&rgb, bg_color);
    }

    if settings.keep_largest {
        mask = keep_largest(&mask, w, h);
    }
    if settings.fill_holes {
        mask = fill_interior_holes(&mask, w, h);
    }
    mask = morph(&mask, w, h, settings.dilate_radius as usize, true);
    mask = morph(&mask, w, h, settings.erode_radius as usize, false);
    if settings.keep_largest {
        mask = keep_largest(&mask, w, h);
    }
    let mut out = Mask::new(w, h, mask);
    out.made_with = Some(*settings);
    out
}

/// Záložní cesta, když záplava selže: prahování vzdálenosti od pozadí.
fn otsu(rgb: &[[f32; 3]], background: [f32; 3]) -> Vec<u8> {
    let dist: Vec<f32> = rgb.iter().map(|c| color_dist(*c, background)).collect();
    let max = dist.iter().copied().fold(1.0, f32::max);
    let mut hist = [0.0_f64; 64];
    for d in &dist {
        hist[((d / max * 63.0) as usize).min(63)] += 1.0;
    }
    let sum: f64 = hist.iter().enumerate().map(|(i, v)| i as f64 * v).sum();
    let total = dist.len() as f64;
    let (mut sum_b, mut weight_b, mut best, mut threshold) = (0.0, 0.0, -1.0, 16);
    for (t, count) in hist.iter().enumerate() {
        weight_b += count;
        if weight_b == 0.0 {
            continue;
        }
        let weight_f = total - weight_b;
        if weight_f == 0.0 {
            break;
        }
        sum_b += t as f64 * count;
        let diff = sum_b / weight_b - (sum - sum_b) / weight_f;
        let variance = weight_b * weight_f * diff * diff;
        if variance > best {
            best = variance;
            threshold = t;
        }
    }
    let cut = threshold as f32 / 63.0 * max;
    dist.iter()
        .map(|d| if *d > cut { 255 } else { 0 })
        .collect()
}

/// Vzdálenost každého bodu masky od nejbližšího prázdného.
pub fn distance_transform(mask: &[u8], w: usize, h: usize) -> Vec<f32> {
    let mut d: Vec<f32> = mask
        .iter()
        .map(|v| if *v > 127 { 1e8 } else { 0.0 })
        .collect();
    let diagonal = std::f32::consts::SQRT_2;
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            let mut v = d[i];
            if x > 0 {
                v = v.min(d[i - 1] + 1.0);
            }
            if y > 0 {
                v = v.min(d[i - w] + 1.0);
                if x > 0 {
                    v = v.min(d[i - w - 1] + diagonal);
                }
                if x + 1 < w {
                    v = v.min(d[i - w + 1] + diagonal);
                }
            }
            d[i] = v;
        }
    }
    for y in (0..h).rev() {
        for x in (0..w).rev() {
            let i = y * w + x;
            let mut v = d[i];
            if x + 1 < w {
                v = v.min(d[i + 1] + 1.0);
            }
            if y + 1 < h {
                v = v.min(d[i + w] + 1.0);
                if x + 1 < w {
                    v = v.min(d[i + w + 1] + diagonal);
                }
                if x > 0 {
                    v = v.min(d[i + w - 1] + diagonal);
                }
            }
            d[i] = v;
        }
    }
    d
}
