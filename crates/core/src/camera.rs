//! Orbitální pracovní kamera, ruční řízení projektoru a výběr objektu paprskem.
//! Kamera se dívá ve směru své lokální osy −Z.

use glam::{EulerRot, Quat, Vec2, Vec3};

use crate::math::{Pose, quat_from_deg};
use crate::project::{MAX_POSITION, Projector, Shape};

/// Rychlost pohybu projektoru v m/s a otáčení klávesami ve °/s.
pub const FLY_SPEED: f32 = 2.0;
pub const FLY_TURN_DEG: f32 = 90.0;
/// Otočení v ° na jeden bod tažení myší.
const LOOK_DEG_PER_POINT: f32 = 0.25;

/// Pohyb projektoru z klávesnice; každá složka je v rozsahu −1..1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Fly {
    pub forward: f32,
    /// Kladné = doprava.
    pub strafe: f32,
    /// Kladné = nahoru.
    pub lift: f32,
    /// Kladné = otáčení doleva.
    pub turn: f32,
}

fn wrap_deg(angle: f32) -> f32 {
    (angle + 180.0).rem_euclid(360.0) - 180.0
}

/// Posune projektor jako postavu při létání ve hře: vpřed a vzad se pohybuje
/// přesně tam, kam se dívá (i nahoru a dolů). Úkrok je vodorovný a `lift`
/// svislý.
pub fn fly(projector: &mut Projector, input: Fly, dt: f32) {
    if input == Fly::default() {
        return;
    }
    if input.turn != 0.0 {
        let yaw = projector.rotation_deg[1] + input.turn * FLY_TURN_DEG * dt;
        projector.rotation_deg[1] = wrap_deg(yaw);
    }
    let [pitch, yaw, _] = projector.rotation_deg.map(f32::to_radians);
    let heading = Quat::from_rotation_y(yaw);
    let view = heading * Quat::from_rotation_x(pitch) * Vec3::NEG_Z;
    let direction = view * input.forward + heading * Vec3::X * input.strafe + Vec3::Y * input.lift;
    move_projector(projector, direction * FLY_SPEED * dt);
}

/// Svislý posun o danou vzdálenost v metrech (kolečko myši).
pub fn lift(projector: &mut Projector, metres: f32) {
    if metres != 0.0 && metres.is_finite() {
        move_projector(projector, Vec3::Y * metres);
    }
}

fn move_projector(projector: &mut Projector, step: Vec3) {
    let position = Vec3::from_array(projector.position) + step;
    projector.position = position
        .clamp(Vec3::splat(-MAX_POSITION), Vec3::splat(MAX_POSITION))
        .to_array();
}

/// Rozhlížení myší; `delta` je tažení v bodech.
pub fn look(projector: &mut Projector, delta: Vec2) {
    if delta == Vec2::ZERO {
        return;
    }
    let [pitch, yaw, _] = &mut projector.rotation_deg;
    *yaw = wrap_deg(*yaw - delta.x * LOOK_DEG_PER_POINT);
    *pitch = (*pitch - delta.y * LOOK_DEG_PER_POINT).clamp(-89.0, 89.0);
}

/// Svislý zorný úhel pracovní kamery.
pub const WORK_FOV_Y_DEG: f32 = 45.0;

/// Meze obletu: jak strmě smí pracovní kamera koukat a jak daleko smí být od
/// středu otáčení.
const MAX_PITCH: f32 = 1.5;
const MIN_DISTANCE: f32 = 1.0;
const MAX_DISTANCE: f32 = 60.0;

/// Pracovní kamera editoru. Není součástí projektového souboru.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Orbit {
    pub target: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub distance: f32,
}

impl Default for Orbit {
    fn default() -> Self {
        Self {
            target: Vec3::new(0.0, 1.0, 0.0),
            yaw: -0.45,
            pitch: -0.35,
            distance: 6.5,
        }
    }
}

impl Orbit {
    pub fn rotation(&self) -> Quat {
        Quat::from_euler(EulerRot::YXZ, self.yaw, self.pitch, 0.0)
    }

    pub fn position(&self) -> Vec3 {
        self.target + self.rotation() * Vec3::new(0.0, 0.0, self.distance)
    }

    /// Oblet; `delta` je tažení myší v bodech.
    pub fn orbit(&mut self, delta: Vec2) {
        self.yaw -= delta.x * 0.008;
        self.pitch = (self.pitch - delta.y * 0.008).clamp(-MAX_PITCH, MAX_PITCH);
    }

    /// Posun pohledu; scéna se „drží“ pod kurzorem.
    pub fn pan(&mut self, delta: Vec2, view_height: f32) {
        let per_point =
            2.0 * self.distance * (WORK_FOV_Y_DEG.to_radians() * 0.5).tan() / view_height.max(1.0);
        let rotation = self.rotation();
        self.target += rotation * Vec3::new(-delta.x, delta.y, 0.0) * per_point;
    }

    /// Přiblížení; kladné `steps` přibližuje.
    pub fn zoom(&mut self, steps: f32) {
        self.distance = (self.distance * 0.9_f32.powf(steps)).clamp(MIN_DISTANCE, MAX_DISTANCE);
    }

    /// Kamera postavená na místo projektoru a dívající se stejným směrem.
    /// Střed otáčení sedne na osu pohledu co nejblíž k `focus`, aby šlo scénu
    /// rovnou dál obíhat. Náklon (Z) ani zorný úhel projektoru se nepřebírají:
    /// pracovní kamera je má vlastní, takže záběr je jen přibližný.
    pub fn from_projector(projector: &Projector, focus: Vec3) -> Self {
        let position = Vec3::from_array(projector.position);
        let [pitch, yaw, _] = projector.rotation_deg;
        let mut orbit = Self {
            target: position,
            yaw: yaw.to_radians(),
            pitch: pitch.to_radians().clamp(-MAX_PITCH, MAX_PITCH),
            distance: MIN_DISTANCE,
        };
        // Střed leží přesně před kamerou, takže kamera vyjde na místo projektoru.
        let forward = orbit.rotation() * Vec3::NEG_Z;
        orbit.distance = (focus - position)
            .dot(forward)
            .clamp(MIN_DISTANCE, MAX_DISTANCE);
        orbit.target = position + forward * orbit.distance;
        orbit
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Ray {
    pub origin: Vec3,
    pub direction: Vec3,
}

/// Paprsek z kamery bodem pohledu v normalizovaných souřadnicích
/// (`x`, `y` v rozsahu −1..1, +y nahoru).
pub fn view_ray(position: Vec3, rotation: Quat, fov_y_deg: f32, aspect: f32, ndc: Vec2) -> Ray {
    let half = (fov_y_deg.to_radians() * 0.5).tan();
    let local = Vec3::new(ndc.x * half * aspect, ndc.y * half, -1.0);
    Ray {
        origin: position,
        direction: (rotation * local).normalize(),
    }
}

/// Paprsek projektoru daným místem obrazu, včetně posunu objektivu.
pub fn projector_ray(p: &Projector, ndc: Vec2) -> Ray {
    view_ray(
        Vec3::from_array(p.position),
        quat_from_deg(p.rotation_deg),
        p.fov_y_deg,
        p.aspect(),
        ndc + Vec2::from_array(p.lens_shift),
    )
}

/// Kam se dostane bod `world`, když ho v obraze projektoru přetáhneme na
/// `ndc`. Zůstává ve stejné hloubce, tedy v rovině rovnoběžné s obrazem;
/// hloubku z jednoho pohledu poznat nelze. `None`, leží-li bod za
/// projektorem nebo míří-li paprsek mimo.
pub fn drag_point(p: &Projector, world: Vec3, ndc: Vec2) -> Option<Vec3> {
    let ray = projector_ray(p, ndc);
    let forward = quat_from_deg(p.rotation_deg) * Vec3::NEG_Z;
    let depth = (world - ray.origin).dot(forward);
    let along = ray.direction.dot(forward);
    (depth > 1e-3 && along > 1e-3).then(|| ray.origin + ray.direction * (depth / along))
}

/// Vzdálenost k průsečíku s krychlí o hraně 1 transformovanou pózou.
pub fn ray_cube(ray: Ray, pose: &Pose) -> Option<f32> {
    // Paprsek převedený do lokálních souřadnic krychle; parametr t se nemění.
    let inverse = pose.rotation.inverse();
    let origin = inverse * (ray.origin - pose.position) / pose.scale;
    let direction = inverse * ray.direction / pose.scale;
    let (mut near, mut far) = (f32::NEG_INFINITY, f32::INFINITY);
    for axis in 0..3 {
        if direction[axis].abs() < 1e-9 {
            if origin[axis].abs() > 0.5 {
                return None;
            }
            continue;
        }
        let a = (-0.5 - origin[axis]) / direction[axis];
        let b = (0.5 - origin[axis]) / direction[axis];
        near = near.max(a.min(b));
        far = far.min(a.max(b));
    }
    (near <= far && far >= 0.0).then_some(near.max(0.0))
}

/// Vzdálenost k průsečíku s tělesem daného tvaru (koule se po nestejném
/// měřítku chová jako elipsoid).
pub fn ray_object(ray: Ray, shape: Shape, pose: &Pose) -> Option<f32> {
    match shape {
        // Model se vybírá podle trojúhelníků v `ray_mesh`.
        Shape::Cube | Shape::Mesh => ray_cube(ray, pose),
        Shape::Cylinder | Shape::Cone | Shape::Pyramid | Shape::Pyramid3 => {
            crate::primitive::mesh(shape).and_then(|mesh| ray_mesh(ray, &mesh, pose))
        }
        Shape::Sphere => {
            let inverse = pose.rotation.inverse();
            let origin = inverse * (ray.origin - pose.position) / pose.scale;
            let direction = inverse * ray.direction / pose.scale;
            let a = direction.length_squared();
            let b = origin.dot(direction);
            let c = origin.length_squared() - 0.25;
            let discriminant = b * b - a * c;
            if discriminant < 0.0 || a <= 0.0 {
                return None;
            }
            let root = discriminant.sqrt();
            let far = (-b + root) / a;
            (far >= 0.0).then_some(((-b - root) / a).max(0.0))
        }
    }
}

/// Vzdálenost k průsečíku s naskenovaným modelem.
pub fn ray_mesh(ray: Ray, mesh: &crate::scan::ScannedMesh, pose: &Pose) -> Option<f32> {
    let inverse = pose.rotation.inverse();
    let origin = inverse * (ray.origin - pose.position) / pose.scale;
    let direction = inverse * ray.direction / pose.scale;
    let mut best: Option<f32> = None;
    for t in mesh.indices.chunks_exact(3) {
        let [a, b, c] = [t[0], t[1], t[2]].map(|i| Vec3::from_array(mesh.positions[i as usize]));
        let (ab, ac) = (b - a, c - a);
        let p = direction.cross(ac);
        let det = ab.dot(p);
        if det.abs() < 1e-12 {
            continue;
        }
        let s = origin - a;
        let u = s.dot(p) / det;
        let q = s.cross(ab);
        let v = direction.dot(q) / det;
        let distance = ac.dot(q) / det;
        if u >= 0.0 && v >= 0.0 && u + v <= 1.0 && distance >= 0.0 {
            best = Some(best.map_or(distance, |d| d.min(distance)));
        }
    }
    best
}
