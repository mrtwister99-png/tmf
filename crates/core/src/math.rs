//! Transformace a jejich skládání.
//!
//! Rotace se ukládá a zadává jako Eulerovy úhly ve stupních `[x, y, z]`.
//! Kvaternion vzniká v pořadí `Ry * Rx * Rz` (glam `EulerRot::YXZ`).

use glam::{EulerRot, Quat, Vec3};
use serde::{Deserialize, Serialize};

/// Uložitelná transformace: základní poloha objektu i relativní póza v klíči.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Xform {
    pub position: [f32; 3],
    pub rotation_deg: [f32; 3],
    pub scale: [f32; 3],
}

impl Xform {
    /// Neutrální transformace (jako relativní póza znamená „beze změny“).
    pub const IDENTITY: Self = Self {
        position: [0.0; 3],
        rotation_deg: [0.0; 3],
        scale: [1.0; 3],
    };

    pub fn at(x: f32, y: f32, z: f32) -> Self {
        Self {
            position: [x, y, z],
            ..Self::IDENTITY
        }
    }

    /// Shoda na tři desetinná místa, tedy na přesnost číselných polí.
    pub fn approx_eq(&self, other: &Xform) -> bool {
        let close = |a: [f32; 3], b: [f32; 3]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 6e-4);
        close(self.position, other.position)
            && close(self.rotation_deg, other.rotation_deg)
            && close(self.scale, other.scale)
    }

    pub fn pose(&self) -> Pose {
        Pose {
            position: Vec3::from_array(self.position),
            rotation: quat_from_deg(self.rotation_deg),
            scale: Vec3::from_array(self.scale),
        }
    }
}

/// Vyhodnocená transformace s rotací jako kvaternionem.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub position: Vec3,
    pub rotation: Quat,
    pub scale: Vec3,
}

impl Pose {
    pub const IDENTITY: Self = Self {
        position: Vec3::ZERO,
        rotation: Quat::IDENTITY,
        scale: Vec3::ONE,
    };

    /// Složí základní polohu s relativní animační pózou:
    /// posun se přičítá v osách scény, rotace se aplikuje v lokálních osách
    /// kostky (`base * offset`) a měřítka se násobí po složkách.
    pub fn compose(base: &Pose, offset: &Pose) -> Pose {
        Pose {
            position: base.position + offset.position,
            rotation: (base.rotation * offset.rotation).normalize(),
            scale: base.scale * offset.scale,
        }
    }

    /// Posun a měřítko lineárně, rotace slerpem po kratší cestě.
    pub fn interpolate(a: &Pose, b: &Pose, t: f32) -> Pose {
        Pose {
            position: a.position.lerp(b.position, t),
            rotation: a.rotation.slerp(b.rotation, t),
            scale: a.scale.lerp(b.scale, t),
        }
    }

    pub fn to_xform(&self) -> Xform {
        Xform {
            position: self.position.to_array(),
            rotation_deg: deg_from_quat(self.rotation),
            scale: self.scale.to_array(),
        }
    }
}

pub fn quat_from_deg([x, y, z]: [f32; 3]) -> Quat {
    Quat::from_euler(
        EulerRot::YXZ,
        y.to_radians(),
        x.to_radians(),
        z.to_radians(),
    )
}

pub fn deg_from_quat(q: Quat) -> [f32; 3] {
    let (y, x, z) = q.to_euler(EulerRot::YXZ);
    // Zaokrouhlení na tisícinu stupně, aby inspektor neukazoval šum typu -0.000004.
    let clean = |r: f32| {
        let d = (r.to_degrees() * 1000.0).round() / 1000.0;
        if d == 0.0 { 0.0 } else { d }
    };
    [clean(x), clean(y), clean(z)]
}
