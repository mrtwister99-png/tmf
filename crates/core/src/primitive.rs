//! Geometrie válce, kužele a jehlanů. Všechny se vejdou přesně do krychle
//! o hraně 1 se středem v počátku, takže měřítko objektu je rozměr v metrech.
//! Trojúhelníky míří ven; rovné plochy mají ostré hrany.

use std::f32::consts::TAU;

use glam::Vec3;

use crate::material::Face;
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
struct Builder {
    mesh: ScannedMesh,
    /// Stěna každého vrcholu (index pro shader).
    faces: Vec<u8>,
    face: usize,
}

impl Builder {
    /// Další trojúhelníky patří této stěně.
    fn on(&mut self, face: Face) -> &mut Self {
        self.face = face.shader_index();
        self
    }

    fn triangle(&mut self, points: [Vec3; 3], normals: [Vec3; 3]) {
        self.faces.extend([self.face as u8; 3]);
        let first = self.mesh.positions.len() as u32;
        self.mesh.positions.extend(points.map(|p| p.to_array()));
        self.mesh.normals.extend(normals.map(|n| n.to_array()));
        self.mesh.indices.extend([first, first + 1, first + 2]);
    }

    fn flat(&mut self, [a, b, c]: [Vec3; 3]) {
        let normal = (b - a).cross(c - a).normalize();
        self.triangle([a, b, c], [normal; 3]);
    }
}

/// Geometrie tvaru, nebo `None` pro krychli, kouli a sken.
pub fn mesh(shape: Shape) -> Option<ScannedMesh> {
    solid(shape).map(|(mesh, _)| mesh)
}

/// Geometrie tvaru a ke každému vrcholu stěna (index pro shader, viz
/// `Face::shader_index`), aby materiál sedl i na šikmých a oblých plochách.
pub fn solid(shape: Shape) -> Option<(ScannedMesh, Vec<u8>)> {
    let mut out = Builder::default();
    let (bottom, top) = (Vec3::new(0.0, -H, 0.0), Vec3::new(0.0, H, 0.0));
    match shape {
        Shape::Cylinder => {
            for i in 0..SEGMENTS {
                let j = (i + 1) % SEGMENTS;
                let [a, b] = [circle(i, -H), circle(j, -H)];
                let [c, d] = [circle(i, H), circle(j, H)];
                let out_of = |p: Vec3| Vec3::new(p.x, 0.0, p.z).normalize();
                out.on(Face::Front);
                out.triangle([a, b, d], [out_of(a), out_of(b), out_of(d)]);
                out.triangle([a, d, c], [out_of(a), out_of(d), out_of(c)]);
                out.on(Face::Top).flat([top, c, d]);
                out.on(Face::Bottom).flat([bottom, b, a]);
            }
        }
        Shape::Cone => {
            for i in 0..SEGMENTS {
                let j = (i + 1) % SEGMENTS;
                let [a, b] = [circle(i, -H), circle(j, -H)];
                // Sklon pláště: poloměr 0,5 na výšku 1.
                let slant = |p: Vec3| Vec3::new(p.x, H * H, p.z).normalize();
                let tip = slant((a + b).normalize() * H);
                out.on(Face::Front)
                    .triangle([a, b, top], [slant(a), slant(b), tip]);
                out.on(Face::Bottom).flat([bottom, b, a]);
            }
        }
        Shape::Pyramid | Shape::Pyramid3 => {
            let corners: Vec<Vec3> = base_corners(shape)
                .iter()
                .map(|[x, z]| Vec3::new(*x, -H, *z))
                .collect();
            // Strany po řadě: +Z, +X, (−Z), −X; trojboký jehlan má tři.
            let sides = if shape == Shape::Pyramid {
                [Face::Front, Face::Right, Face::Back, Face::Left]
            } else {
                [Face::Front, Face::Right, Face::Left, Face::Left]
            };
            for i in 0..corners.len() {
                out.on(sides[i])
                    .flat([corners[i], corners[(i + 1) % corners.len()], top]);
            }
            out.on(Face::Bottom);
            for i in 1..corners.len() - 1 {
                out.flat([corners[0], corners[i + 1], corners[i]]);
            }
        }
        Shape::Cube | Shape::Sphere | Shape::Mesh => return None,
    }
    let mut mesh = out.mesh;
    [mesh.width_m, mesh.height_m, mesh.depth_m] = [1.0; 3];
    Some((mesh, out.faces))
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

/// Výrazné body tvaru, podle kterých jde srovnat projektor: rohy a špičky, u
/// kulatých podstav čtyři body na obvodu.
pub fn corners(shape: Shape) -> Vec<Vec3> {
    let ring = |y| (0..4).map(move |q| circle(q * SEGMENTS / 4, y));
    let top = Vec3::new(0.0, H, 0.0);
    match shape {
        Shape::Cube => (0..8)
            .map(|i| {
                let side = |bit: i32| if i & bit == 0 { -H } else { H };
                Vec3::new(side(1), side(2), side(4))
            })
            .collect(),
        Shape::Cylinder => ring(-H).chain(ring(H)).collect(),
        Shape::Cone => ring(-H).chain([top]).collect(),
        Shape::Pyramid | Shape::Pyramid3 => base_corners(shape)
            .iter()
            .map(|[x, z]| Vec3::new(*x, -H, *z))
            .chain([top])
            .collect(),
        Shape::Sphere | Shape::Mesh => Vec::new(),
    }
}
