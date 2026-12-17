//! Geometrie válce, kužele a jehlanů. Všechny se vejdou přesně do krychle
//! o hraně 1 se středem v počátku, takže měřítko objektu je rozměr v metrech.
//! Trojúhelníky míří ven; rovné plochy mají ostré hrany.

use std::f32::consts::TAU;

use glam::Vec3;

use crate::project::Shape;
use crate::scan::ScannedMesh;

/// Na kolik úseků je rozdělený kruh.
const SEGMENTS: usize = 64;
const H: f32 = 0.5;

/// Vrcholy podstavy jehlanu; přední stěna míří do +Z.
fn base_corners(shape: Shape) -> &'static [[f32; 2]] {
    match shape {
        Shape::Pyramid => &[[-H, H], [H, H], [H, -H], [-H, -H]],
        _ => &[[-H, H], [H, H], [0.0, -H]],
    }
}

/// Bod kruhu v rovině XZ, ve stejném směru obíhání jako podstavy jehlanů.
fn circle(i: usize, y: f32) -> Vec3 {
    let angle = i as f32 / SEGMENTS as f32 * TAU;
    Vec3::new(angle.sin() * H, y, angle.cos() * H)
}

#[derive(Default)]
struct Builder(ScannedMesh);

impl Builder {
    fn triangle(&mut self, points: [Vec3; 3], normals: [Vec3; 3]) {
        let first = self.0.positions.len() as u32;
        self.0.positions.extend(points.map(|p| p.to_array()));
        self.0.normals.extend(normals.map(|n| n.to_array()));
        self.0.indices.extend([first, first + 1, first + 2]);
    }

    fn flat(&mut self, [a, b, c]: [Vec3; 3]) {
        let normal = (b - a).cross(c - a).normalize();
        self.triangle([a, b, c], [normal; 3]);
    }
}

/// Geometrie tvaru, nebo `None` pro krychli, kouli a sken.
pub fn mesh(shape: Shape) -> Option<ScannedMesh> {
    let mut out = Builder::default();
    let (bottom, top) = (Vec3::new(0.0, -H, 0.0), Vec3::new(0.0, H, 0.0));
    match shape {
        Shape::Cylinder => {
            for i in 0..SEGMENTS {
                let j = (i + 1) % SEGMENTS;
                let [a, b] = [circle(i, -H), circle(j, -H)];
                let [c, d] = [circle(i, H), circle(j, H)];
                let out_of = |p: Vec3| Vec3::new(p.x, 0.0, p.z).normalize();
                out.triangle([a, b, d], [out_of(a), out_of(b), out_of(d)]);
                out.triangle([a, d, c], [out_of(a), out_of(d), out_of(c)]);
                out.flat([top, c, d]);
                out.flat([bottom, b, a]);
            }
        }
        Shape::Cone => {
            for i in 0..SEGMENTS {
                let j = (i + 1) % SEGMENTS;
                let [a, b] = [circle(i, -H), circle(j, -H)];
                // Sklon pláště: poloměr 0,5 na výšku 1.
                let slant = |p: Vec3| Vec3::new(p.x, H * H, p.z).normalize();
                let tip = slant((a + b).normalize() * H);
                out.triangle([a, b, top], [slant(a), slant(b), tip]);
                out.flat([bottom, b, a]);
            }
        }
        Shape::Pyramid | Shape::Pyramid3 => {
            let corners: Vec<Vec3> = base_corners(shape)
                .iter()
                .map(|[x, z]| Vec3::new(*x, -H, *z))
                .collect();
            for i in 0..corners.len() {
                out.flat([corners[i], corners[(i + 1) % corners.len()], top]);
            }
            for i in 1..corners.len() - 1 {
                out.flat([corners[0], corners[i + 1], corners[i]]);
            }
        }
        Shape::Cube | Shape::Sphere | Shape::Mesh => return None,
    }
    let mut mesh = out.0;
    [mesh.width_m, mesh.height_m, mesh.depth_m] = [1.0; 3];
    Some(mesh)
}

/// Hrany tvaru pro obrys v pracovním pohledu.
pub fn outline(shape: Shape) -> Vec<Vec<Vec3>> {
    let ring = |y| (0..=SEGMENTS).map(|i| circle(i % SEGMENTS, y)).collect();
    let quarters = (0..4).map(|q| q * SEGMENTS / 4);
    let top = Vec3::new(0.0, H, 0.0);
    match shape {
        Shape::Cylinder => [ring(-H), ring(H)]
            .into_iter()
            .chain(quarters.map(|i| vec![circle(i, -H), circle(i, H)]))
            .collect(),
        Shape::Cone => std::iter::once(ring(-H))
            .chain(quarters.map(|i| vec![circle(i, -H), top]))
            .collect(),
        Shape::Pyramid | Shape::Pyramid3 => {
            let corners: Vec<Vec3> = base_corners(shape)
                .iter()
                .map(|[x, z]| Vec3::new(*x, -H, *z))
                .collect();
            let mut base = corners.clone();
            base.push(corners[0]);
            std::iter::once(base)
                .chain(corners.into_iter().map(|c| vec![c, top]))
                .collect()
        }
        Shape::Cube | Shape::Sphere | Shape::Mesh => Vec::new(),
    }
}
