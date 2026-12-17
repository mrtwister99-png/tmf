//! Vyrobí ukázkové fotky figurky pro Scan dílnu a změří rychlost rekonstrukce.
//!
//! `cargo run -p tms-core --example scan_fotky -- examples/scan-fotky`
//! a s `--mereni` navíc postaví model ve všech rozlišeních.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::Instant;

use glam::Vec3;
use image::{Rgba, RgbaImage};
use tms_core::scan::export::glb;
use tms_core::scan::pipeline::view_axes;
use tms_core::scan::{PhotoImage, RESOLUTIONS, ScanDraft, ScanPreset, reconstruct};

const SIZE: (u32, u32) = (720, 960);
/// Pixelů na metr.
const PPM: f32 = 2600.0;

/// Elipsoid: střed, poloměry (metry, vůči středu figurky) a barva.
const FIGURE: &[([f32; 3], [f32; 3], [u8; 3])] = &[
    ([0.0, -0.035, 0.0], [0.065, 0.085, 0.048], [196, 72, 48]),
    ([0.0, 0.085, 0.0], [0.05, 0.048, 0.048], [224, 172, 132]),
    ([0.0, 0.082, 0.048], [0.012, 0.012, 0.022], [190, 110, 80]),
    ([-0.082, -0.02, 0.0], [0.022, 0.065, 0.022], [52, 96, 168]),
    ([0.082, -0.02, 0.0], [0.022, 0.065, 0.022], [52, 96, 168]),
    ([-0.03, -0.12, 0.008], [0.024, 0.045, 0.032], [60, 60, 66]),
    ([0.03, -0.12, 0.008], [0.024, 0.045, 0.032], [60, 60, 66]),
];

fn render(azimuth: f32, elevation: f32) -> RgbaImage {
    let (toward, right, up) = view_axes(azimuth, elevation);
    let (w, h) = SIZE;
    RgbaImage::from_fn(w, h, |x, y| {
        let origin = right * ((x as f32 - w as f32 * 0.5) / PPM)
            + up * ((h as f32 * 0.5 - y as f32) / PPM)
            + toward;
        let direction = -toward;
        let mut best: Option<(f32, Vec3, [u8; 3])> = None;
        for (centre, radius, color) in FIGURE {
            let radius = Vec3::from_array(*radius);
            let o = (origin - Vec3::from_array(*centre)) / radius;
            let d = direction / radius;
            let (a, b, c) = (d.length_squared(), o.dot(d), o.length_squared() - 1.0);
            let discriminant = b * b - a * c;
            if discriminant < 0.0 {
                continue;
            }
            let t = (-b - discriminant.sqrt()) / a;
            if best.is_none_or(|(near, ..)| t < near) {
                best = Some((t, ((o + d * t) / radius).normalize(), *color));
            }
        }
        match best {
            Some((_, normal, color)) => {
                let light = 0.6 + 0.4 * normal.dot(toward).max(0.0);
                let [r, g, b] = color.map(|v| (f32::from(v) * light) as u8);
                Rgba([r, g, b, 255])
            }
            None => Rgba([240, 238, 234, 255]),
        }
    })
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let folder = PathBuf::from(args.next().unwrap_or_else(|| "examples/scan-fotky".into()));
    let measure = args.next().as_deref() == Some("--mereni");
    std::fs::create_dir_all(&folder)?;

    let mut draft = ScanDraft::default();
    draft.settings.real_height_cm = 30.0;
    let mut presets = ScanPreset::set(5);
    presets.extend([
        ScanPreset::FrontLeft,
        ScanPreset::BackLeft,
        ScanPreset::BackRight,
    ]);
    for (number, preset) in presets.into_iter().enumerate() {
        let (azimuth, elevation) = preset.angles().unwrap_or_default();
        let image = render(azimuth, elevation);
        let name = format!(
            "{}-{}-{azimuth:.0}-{elevation:.0}.png",
            number + 1,
            format!("{preset:?}").to_lowercase()
        );
        image.save(folder.join(name))?;
        let index = draft.add_photo(preset)?;
        draft.photos[index].set_image(preset.label().into(), Arc::new(PhotoImage::new(image)));
    }
    println!("Fotky jsou v {}", folder.display());

    if measure {
        for resolution in RESOLUTIONS {
            draft.settings.resolution = resolution;
            let start = Instant::now();
            let mesh = reconstruct(&draft, &|_| {}, &AtomicBool::new(false))?;
            let time = start.elapsed().as_secs_f32();
            println!(
                "{resolution}: {time:.2} s, trojúhelníků {}, GLB {:.1} MB, {:.1} x {:.1} x {:.1} cm",
                mesh.triangle_count(),
                glb(&mesh, "m").len() as f32 / 1e6,
                mesh.width_m * 100.0,
                mesh.height_m * 100.0,
                mesh.depth_m * 100.0,
            );
        }
    }
    Ok(())
}
