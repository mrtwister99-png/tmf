//! Srovnání virtuálního projektoru se skutečným podle známých bodů.
//!
//! Uživatel vezme bod modelu (třeba roh krabice) a dotáhne ho v obraze tam,
//! kde má skutečný roh být. Z těchto dvojic se dopočítá poloha, směr, zorný
//! úhel a posun objektivu. Dokud je bodů málo, drží řešení slabá vazba na
//! výchozí nastavení, takže už umístěné body zůstávají na místě a zbytek se
//! změní co nejméně.

use glam::{DQuat, DVec2, DVec3, EulerRot, Vec2, Vec3};

use crate::math::deg_from_quat;
use crate::project::{MAX_FOV_DEG, MAX_LENS_SHIFT, MAX_POSITION, MIN_FOV_DEG, Project, Projector};

/// Nejbližší vzdálenost před projektorem, která se ještě promítá.
const NEAR: f64 = 0.05;
/// Přesnost umístění bodu v polovinách výšky obrazu (asi čtvrt pixelu).
const POINT_SIGMA: f64 = 0.0005;
const PARAMS: usize = 8;
type Params = [f64; PARAMS];

/// Projekce v dvojnásobné přesnosti.
#[derive(Clone, Copy, Debug)]
struct Lens {
    position: DVec3,
    rotation: DQuat,
    fov_y: f64,
    aspect: f64,
    shift: DVec2,
}

impl Lens {
    fn new(p: &Projector) -> Self {
        let [x, y, z] = p.rotation_deg.map(|d| f64::from(d).to_radians());
        Self {
            position: Vec3::from_array(p.position).as_dvec3(),
            rotation: DQuat::from_euler(EulerRot::YXZ, y, x, z),
            fov_y: f64::from(p.fov_y_deg).to_radians(),
            aspect: f64::from(p.aspect()),
            shift: Vec2::from_array(p.lens_shift).as_dvec2(),
        }
    }

    fn project(&self, world: DVec3) -> Option<DVec2> {
        let local = self.rotation.inverse() * (world - self.position);
        if local.z > -NEAR {
            return None;
        }
        let half = (self.fov_y * 0.5).tan();
        let raw = DVec2::new(local.x / (half * self.aspect), local.y / half) / -local.z;
        Some(raw - self.shift)
    }
}

/// Kam projektor promítne bod scény: −1..1 v obou osách, +y nahoru. Bod za
/// projektorem dá `None`.
pub fn project_point(projector: &Projector, world: Vec3) -> Option<Vec2> {
    Lens::new(projector)
        .project(world.as_dvec3())
        .map(|p| p.as_vec2())
}

/// Dvojice bod modelu – místo v obraze.
#[derive(Clone, Debug, PartialEq)]
pub struct AlignPoint {
    pub object: String,
    /// Poloha v souřadnicích objektu.
    pub local: Vec3,
    /// Kam v obraze patří.
    pub target: Vec2,
}

/// Rozdělané srovnávání; do projektu se ukládá jen výsledný projektor.
#[derive(Clone, Debug)]
pub struct Alignment {
    pub points: Vec<AlignPoint>,
    pub selected: Option<usize>,
    /// Nastavení, od kterého se řešení odchyluje co nejméně.
    reference: Projector,
    /// Poslední výsledek, aby se poznala změna odjinud (posuvník, Zpět).
    last: Projector,
}

impl Alignment {
    pub fn new(projector: &Projector) -> Self {
        Self {
            points: Vec::new(),
            selected: None,
            reference: projector.clone(),
            last: projector.clone(),
        }
    }

    /// Skutečný předmět stojí v základní poloze, animace se ho netýká.
    fn world(project: &Project, point: &AlignPoint) -> Option<Vec3> {
        let pose = project.object(&point.object)?.base.pose();
        Some(pose.position + pose.rotation * (pose.scale * point.local))
    }

    /// Když projektor změnilo něco jiného, body se drží nového obrazu.
    pub fn follow(&mut self, project: &Project) {
        if project.projector == self.last {
            return;
        }
        self.reference = project.projector.clone();
        self.last = project.projector.clone();
        self.points.retain_mut(|point| {
            let shown =
                Self::world(project, point).and_then(|w| project_point(&project.projector, w));
            if let Some(shown) = shown {
                point.target = shown;
            }
            shown.is_some()
        });
        self.selected = self.selected.filter(|i| *i < self.points.len());
    }

    /// Přidá bod tam, kde se právě promítá, nebo vybere už existující.
    pub fn pick(&mut self, project: &Project, object: &str, local: Vec3) {
        let known = self
            .points
            .iter()
            .position(|p| p.object == object && p.local.distance(local) < 1e-4);
        if known.is_some() {
            self.selected = known;
            return;
        }
        let mut point = AlignPoint {
            object: object.to_owned(),
            local,
            target: Vec2::ZERO,
        };
        let shown = Self::world(project, &point).and_then(|w| project_point(&project.projector, w));
        if let Some(shown) = shown {
            point.target = shown;
            self.points.push(point);
            self.selected = Some(self.points.len() - 1);
        }
    }

    pub fn remove_selected(&mut self) {
        if let Some(index) = self.selected.take()
            && index < self.points.len()
        {
            self.points.remove(index);
        }
    }

    /// Posune vybraný bod v obraze a dopočítá projektor.
    pub fn nudge(&mut self, project: &mut Project, delta: Vec2) {
        let Some(point) = self.selected.and_then(|i| self.points.get_mut(i)) else {
            return;
        };
        if delta == Vec2::ZERO || !delta.is_finite() {
            return;
        }
        point.target = (point.target + delta).clamp(Vec2::splat(-1.5), Vec2::splat(1.5));
        self.solve(project);
    }

    pub fn solve(&mut self, project: &mut Project) {
        let points: Vec<(DVec3, DVec2)> = self
            .points
            .iter()
            .filter_map(|p| Some((Self::world(project, p)?.as_dvec3(), p.target.as_dvec2())))
            .collect();
        if let Some(solved) = solve(&self.reference, &project.projector, &points) {
            project.projector = solved.clone();
            self.last = solved;
        }
    }

    /// Odchylka každého bodu v pixelech výstupu.
    pub fn errors(&self, project: &Project) -> Vec<f32> {
        let [w, h] = project.projector.resolution;
        let half = Vec2::new(w as f32, h as f32) * 0.5;
        self.points
            .iter()
            .map(|p| {
                Self::world(project, p)
                    .and_then(|world| project_point(&project.projector, world))
                    .map_or(f32::INFINITY, |shown| ((shown - p.target) * half).length())
            })
            .collect()
    }
}

/// Neznámé jsou odchylky od `reference` v jednotkách očekávané velikosti:
/// posun, pootočení, logaritmus zorného úhlu a svislý posun objektivu.
/// Vodorovný posun je u projektorů vzácný a z bodů se špatně pozná od
/// natočení, proto se nedopočítává a nastavuje se jen ručně.
struct Problem<'a> {
    reference: Lens,
    scale: Params,
    /// Jak přesně mají body sedět, viz `POINT_SIGMA`.
    sigma: f64,
    points: &'a [(DVec3, DVec2)],
}

impl Problem<'_> {
    fn lens(&self, q: &Params) -> Lens {
        let v: Params = std::array::from_fn(|i| q[i] * self.scale[i]);
        let r = &self.reference;
        Lens {
            position: r.position + DVec3::new(v[0], v[1], v[2]),
            rotation: (r.rotation * DQuat::from_scaled_axis(DVec3::new(v[3], v[4], v[5])))
                .normalize(),
            fov_y: r.fov_y * v[6].exp(),
            aspect: r.aspect,
            shift: r.shift + DVec2::new(0.0, v[7]),
        }
    }

    /// Zbytky k vynulování; `None` mimo povolené hodnoty.
    fn residuals(&self, q: &Params) -> Option<Vec<f64>> {
        let lens = self.lens(q);
        let fov = lens.fov_y.to_degrees();
        let allowed = (f64::from(MIN_FOV_DEG)..=f64::from(MAX_FOV_DEG)).contains(&fov)
            && lens.shift.abs().max_element() <= f64::from(MAX_LENS_SHIFT)
            && lens.position.abs().max_element() <= f64::from(MAX_POSITION);
        if !allowed {
            return None;
        }
        let mut out = Vec::with_capacity(self.points.len() * 2 + PARAMS);
        for (world, target) in self.points {
            let miss = lens.project(*world)? - *target;
            out.push(miss.x * lens.aspect / self.sigma);
            out.push(miss.y / self.sigma);
        }
        out.extend(q);
        Some(out)
    }

    /// Nejdřív body jen táhnou, pak se postupně přitvrdí. Rovnou tvrdé body
    /// by hledání uvěznily v úzkém zakřiveném údolí.
    fn settle(&mut self, mut q: Params) -> Option<(Params, f64)> {
        let mut cost = f64::INFINITY;
        for sigma in [0.1, 0.02, 0.004, POINT_SIGMA] {
            self.sigma = sigma;
            (q, cost) = self.minimize(q)?;
        }
        Some((q, cost))
    }

    /// Levenbergova–Marquardtova metoda od daného odhadu.
    fn minimize(&self, mut q: Params) -> Option<(Params, f64)> {
        const STEP: f64 = 1e-6;
        let cost_of = |r: &[f64]| r.iter().map(|v| v * v).sum::<f64>();
        let mut residuals = self.residuals(&q)?;
        let mut cost = cost_of(&residuals);
        let mut damping = 1e-3;
        for _ in 0..100 {
            let mut columns = Vec::with_capacity(PARAMS);
            for i in 0..PARAMS {
                let mut moved = q;
                moved[i] += STEP;
                let (ahead, step) = match self.residuals(&moved) {
                    Some(r) => (r, STEP),
                    None => {
                        moved[i] = q[i] - STEP;
                        (self.residuals(&moved)?, -STEP)
                    }
                };
                let column: Vec<f64> = ahead
                    .iter()
                    .zip(&residuals)
                    .map(|(a, b)| (a - b) / step)
                    .collect();
                columns.push(column);
            }
            let dot = |a: &[f64], b: &[f64]| a.iter().zip(b).map(|(a, b)| a * b).sum::<f64>();
            let mut improved = false;
            while damping < 1e12 {
                let mut system = [[0.0; PARAMS + 1]; PARAMS];
                for (i, row) in system.iter_mut().enumerate() {
                    for j in 0..PARAMS {
                        row[j] = dot(&columns[i], &columns[j]);
                    }
                    row[i] *= 1.0 + damping;
                    row[PARAMS] = -dot(&columns[i], &residuals);
                }
                let better = linear_solve(system).and_then(|step| {
                    let next: Params = std::array::from_fn(|i| q[i] + step[i]);
                    let r = self.residuals(&next)?;
                    let c = cost_of(&r);
                    (c < cost).then_some((next, r, c))
                });
                if let Some((next, r, c)) = better {
                    improved = cost - c > cost * 1e-9;
                    (q, residuals, cost) = (next, r, c);
                    damping = (damping * 0.2).max(1e-9);
                    break;
                }
                damping *= 6.0;
            }
            if !improved {
                break;
            }
        }
        Some((q, cost))
    }
}

/// Gaussova eliminace s výběrem hlavního prvku.
fn linear_solve(mut m: [[f64; PARAMS + 1]; PARAMS]) -> Option<Params> {
    for column in 0..PARAMS {
        let pivot =
            (column..PARAMS).max_by(|a, b| m[*a][column].abs().total_cmp(&m[*b][column].abs()))?;
        m.swap(column, pivot);
        let lead = m[column];
        if lead[column].abs() < 1e-300 {
            return None;
        }
        for row in m.iter_mut().skip(column + 1) {
            let factor = row[column] / lead[column];
            for (value, above) in row.iter_mut().zip(lead).skip(column) {
                *value -= factor * above;
            }
        }
    }
    let mut out = [0.0; PARAMS];
    for i in (0..PARAMS).rev() {
        let known: f64 = (i + 1..PARAMS).map(|j| m[i][j] * out[j]).sum();
        out[i] = (m[i][PARAMS] - known) / m[i][i];
    }
    out.iter().all(|v| v.is_finite()).then_some(out)
}

fn solve(
    reference: &Projector,
    current: &Projector,
    points: &[(DVec3, DVec2)],
) -> Option<Projector> {
    if points.is_empty() {
        return None;
    }
    let base = Lens::new(reference);
    let centre = points.iter().map(|p| p.0).sum::<DVec3>() / points.len() as f64;
    let reach = (centre.distance(base.position) * 0.5).max(0.1);
    let scale = [reach, reach, reach, 0.35, 0.35, 0.35, 0.3, 0.5];

    let mut problem = Problem {
        reference: base,
        scale,
        sigma: POINT_SIGMA,
        points,
    };
    // Začíná se od současného obrazu; výchozí nastavení je záloha pro
    // případ, že by výpočet uvázl.
    let now = Lens::new(current);
    let moved = now.position - base.position;
    let turned = (base.rotation.inverse() * now.rotation).to_scaled_axis();
    let raw = [
        moved.x,
        moved.y,
        moved.z,
        turned.x,
        turned.y,
        turned.z,
        (now.fov_y / base.fov_y).ln(),
        now.shift.y - base.shift.y,
    ];
    let start: Params = std::array::from_fn(|i| raw[i] / scale[i]);
    // Posunutý objektiv se zdálky podobá náklonu; zkusí se obě možnosti
    // s náklonem, který obraz vrátí na stejné místo.
    let shifted = |shift: f64| {
        let mut q = [0.0; PARAMS];
        q[3] = -((base.fov_y * 0.5).tan() * shift).atan() / scale[3];
        q[7] = shift / scale[7];
        q
    };
    let (best, _) = [start, [0.0; PARAMS], shifted(1.0), shifted(-1.0)]
        .into_iter()
        .filter_map(|q| problem.settle(q))
        .min_by(|a, b| a.1.total_cmp(&b.1))?;

    let lens = problem.lens(&best);
    Some(Projector {
        position: lens.position.as_vec3().to_array(),
        rotation_deg: deg_from_quat(lens.rotation.as_quat()),
        fov_y_deg: (lens.fov_y.to_degrees() as f32).clamp(MIN_FOV_DEG, MAX_FOV_DEG),
        lens_shift: lens.shift.as_vec2().to_array(),
        resolution: current.resolution,
    })
}
