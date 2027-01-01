//! Fotka s překryvem masky: kreslení štětcem a gumou, výběr vzorku pozadí.

use std::collections::HashMap;
use std::sync::Arc;

use bevy_egui::egui::{
    self, Color32, ColorImage, Pos2, Rect, Sense, Stroke, TextureHandle, TextureOptions, Ui, vec2,
};
use tms_core::scan::{ScanPhoto, ScanSettings};

use crate::scan::{ScanShop, Tab};

const MASK_COLOR: Color32 = Color32::from_rgb(40, 220, 120);
/// Delší strana miniatury v seznamu.
const THUMB: u32 = 96;

/// Textury fotek a masek; klíčem je obrázek, resp. revize masky.
#[derive(Default)]
pub struct Textures {
    photos: HashMap<usize, (TextureHandle, TextureHandle)>,
    masks: HashMap<String, (u64, TextureHandle)>,
}

fn color_image(image: &image::RgbaImage) -> ColorImage {
    let size = [image.width() as usize, image.height() as usize];
    ColorImage::from_rgba_unmultiplied(size, image.as_raw())
}

impl Textures {
    /// (celá fotka, miniatura)
    pub fn photo(
        &mut self,
        ctx: &egui::Context,
        photo: &ScanPhoto,
    ) -> Option<(TextureHandle, TextureHandle)> {
        let image = photo.image.as_ref()?;
        let key = Arc::as_ptr(image) as usize;
        let entry = self.photos.entry(key).or_insert_with(|| {
            let (w, h) = image.work.dimensions();
            let long = w.max(h).max(1);
            let small = image::imageops::thumbnail(
                &image.work,
                (w * THUMB / long).max(1),
                (h * THUMB / long).max(1),
            );
            let load = |name: &str, data| ctx.load_texture(name, data, TextureOptions::LINEAR);
            (
                load("scan-photo", color_image(&image.work)),
                load("scan-thumb", color_image(&small)),
            )
        });
        Some(entry.clone())
    }

    fn mask(&mut self, ctx: &egui::Context, photo: &ScanPhoto) -> Option<TextureHandle> {
        let mask = photo.mask.as_ref()?;
        let fresh = self
            .masks
            .get(&photo.id)
            .is_some_and(|(revision, _)| *revision == mask.revision);
        if !fresh {
            let pixels = mask
                .data
                .iter()
                .map(|v| {
                    if *v > 127 {
                        MASK_COLOR
                    } else {
                        Color32::TRANSPARENT
                    }
                })
                .collect();
            let image = ColorImage::new([mask.width, mask.height], pixels);
            let texture = ctx.load_texture("scan-mask", image, TextureOptions::NEAREST);
            self.masks
                .insert(photo.id.clone(), (mask.revision, texture));
        }
        self.masks.get(&photo.id).map(|(_, t)| t.clone())
    }

    /// Uvolní textury fotek, které v návrhu už nejsou.
    pub fn retain(&mut self, photos: &[ScanPhoto]) {
        let used: Vec<usize> = photos
            .iter()
            .filter_map(|p| p.image.as_ref().map(|i| Arc::as_ptr(i) as usize))
            .collect();
        self.photos.retain(|key, _| used.contains(key));
        self.masks
            .retain(|id, _| photos.iter().any(|p| p.id == *id));
    }
}

/// Nástroje záložky „Maska“.
pub fn tools(ui: &mut Ui, scan: &mut ScanShop) {
    let settings = scan.draft.settings.clone();
    let Some(photo) = scan.draft.photos.get_mut(scan.selected) else {
        return;
    };
    ui.horizontal_wrapped(|ui| {
        ui.selectable_value(&mut scan.eraser, false, "Štětec");
        ui.selectable_value(&mut scan.eraser, true, "Guma");
        crate::ui::wheel_slider(ui, &mut scan.brush, 2.0..=150.0, 4.0, "velikost");
        ui.separator();
        let mut edit = None;
        for (label, action) in [("Vyplnit", 0), ("Obrátit", 1), ("Vymazat", 2)] {
            if ui.button(label).clicked() {
                edit = Some(action);
            }
        }
        if let (Some(action), Some(mask)) = (edit, photo.mask.as_mut()) {
            match action {
                0 => mask.fill(true),
                1 => mask.invert(),
                _ => mask.fill(false),
            }
            photo.mask_painted = true;
        }
        if ui
            .button("Automaticky")
            .on_hover_text("Zahodí ruční úpravy a spočítá masku znovu")
            .clicked()
        {
            photo.reset_mask(&settings);
        }
        let mut original = !scan.overlay;
        if ui.checkbox(&mut original, "Jen originál").changed() {
            scan.overlay = !original;
        }
    });
}

/// Nakreslí fotku přes celou volnou plochu a obslouží myš.
pub fn canvas(ui: &mut Ui, scan: &mut ScanShop, textures: &mut Textures, settings: &ScanSettings) {
    let ctx = ui.ctx().clone();
    let Some(photo) = scan.draft.photos.get_mut(scan.selected) else {
        ui.weak("Vyber vlevo fotku, nebo nějakou přidej.");
        return;
    };
    // Přepočet masky až po puštění myši, ať tažení posuvníku neškube.
    if !ctx.input(|i| i.pointer.any_down()) {
        photo.refresh_mask(settings);
    }
    let Some((texture, _)) = textures.photo(&ctx, photo) else {
        ui.weak(format!(
            "Pozice „{}“ je prázdná: {}. Dej „Přidat fotky“.",
            photo.name,
            photo.preset.hint()
        ));
        return;
    };
    let painting = scan.tab == Tab::Mask;
    let available = ui.available_size();
    let source = texture.size_vec2();
    let zoom = (available.x / source.x)
        .min(available.y / source.y)
        .max(0.01);
    let (area, response) = ui.allocate_exact_size(source * zoom, Sense::click_and_drag());
    let painter = ui.painter_at(area);
    let uv = Rect::from_min_max(Pos2::ZERO, egui::pos2(1.0, 1.0));
    painter.image(texture.id(), area, uv, Color32::WHITE);
    let relative = |p: Pos2| (p - area.min) / area.size();

    if painting {
        let pointer = response.interact_pointer_pos();
        let erase = scan.eraser || response.dragged_by(egui::PointerButton::Secondary);
        if let (Some(position), Some(mask)) = (pointer, photo.mask.as_mut()) {
            // Tah se vyplní mezi polohami, ať při rychlém pohybu nezůstanou mezery.
            let start = if response.drag_started() || response.clicked() {
                position
            } else {
                position - response.drag_delta()
            };
            let steps = ((position - start).length() / (scan.brush * zoom * 0.3).max(1.0)).ceil();
            for step in 0..=steps as usize {
                let at = relative(start.lerp(position, step as f32 / steps.max(1.0)));
                mask.paint(
                    at.x * mask.width as f32,
                    at.y * mask.height as f32,
                    scan.brush,
                    !erase,
                );
            }
            photo.mask_painted = true;
        }
    } else if scan.picking
        && response.clicked()
        && let Some(position) = response.interact_pointer_pos()
    {
        let at = relative(position);
        photo.bg_sample = Some((at.x, at.y));
        photo.reset_mask(settings);
        scan.picking = false;
    }

    if scan.overlay
        && let Some(mask) = textures.mask(&ctx, photo)
    {
        let alpha = (scan.opacity.clamp(0.0, 1.0) * 255.0) as u8;
        painter.image(mask.id(), area, uv, Color32::from_white_alpha(alpha));
    }
    if let Some((u, v)) = photo.bg_sample {
        let at = area.min + area.size() * vec2(u, v);
        painter.circle_stroke(at, 6.0, Stroke::new(2.0, Color32::from_rgb(255, 80, 200)));
    }
    if painting && let Some(position) = response.hover_pos() {
        painter.circle_stroke(
            position,
            scan.brush * zoom,
            Stroke::new(1.5, Color32::WHITE),
        );
    }
}
