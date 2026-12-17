//! Napojení materiálů z projektu na GPU: rozšíření `StandardMaterial` o shader
//! `stripes.wesl`. Každá kostka má vlastní asset s nastavením šesti stěn.

use bevy::asset::embedded_asset;
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;
use tms_core::material::{DENSITY, WIDTH};
use tms_core::{Effect, Face, Mapping, Object, Session, Shape};

/// Nastavení jedné stěny; rozložení odpovídá `FaceEffect` v shaderu.
#[derive(Clone, Copy, Debug, Default, PartialEq, ShaderType)]
pub struct FaceEffect {
    color: Vec4,
    background: Vec4,
    /// Hustota, šířka, fáze, mapování (0 žádné, 1 objekt, 2 sestava).
    settings: Vec4,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, ShaderType)]
pub struct StripesUniform {
    faces: [FaceEffect; 6],
    /// Poloha objektu v základním rozložení.
    rest: Mat4,
}

#[derive(Asset, TypePath, AsBindGroup, Clone, Debug, Default)]
pub struct StripesExtension {
    #[uniform(100)]
    pub stripes: StripesUniform,
}

impl MaterialExtension for StripesExtension {
    fn fragment_shader() -> ShaderRef {
        "embedded://tms/stripes.wesl".into()
    }

    // Efekt nepotřebuje samostatný hloubkový průchod.
    fn enable_prepass() -> bool {
        false
    }
}

pub type CubeMaterial = ExtendedMaterial<StandardMaterial, StripesExtension>;

pub struct EffectPlugin;

impl Plugin for EffectPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "stripes.wesl");
        app.add_plugins(MaterialPlugin::<CubeMaterial>::default());
    }
}

/// Číslo efektu, jak ho čte shader.
fn effect_index(effect: Effect, shape: Shape) -> f32 {
    match effect {
        Effect::Bubbles if shape == Shape::Sphere => 3.0,
        Effect::Stripes => 0.0,
        Effect::Bubbles => 1.0,
        Effect::Circles => 2.0,
        // Kreslí vrstva z `custom`; základ stěnu vypustí.
        _ => 0.0,
    }
}

fn linear([r, g, b]: [u8; 3]) -> Vec4 {
    Color::srgb_u8(r, g, b).to_linear().to_vec4()
}

/// Sestaví nastavení stěn kostky z projektu a živého stavu.
pub fn uniform_for(session: &Session, object: &Object) -> StripesUniform {
    let mut uniform = StripesUniform {
        rest: crate::custom::placement(session, object).0,
        ..default()
    };
    for face in Face::ALL {
        // Vyvolaný vzhled má přednost před materiály a přiřazením scény.
        let Some((id, material)) = session.shown_face(object, face) else {
            continue;
        };
        let mapping = match material.mapping {
            _ if material.effect == Effect::Custom || material.effect.source().is_some() => 3.0,
            // Na kouli a skenu vzor vždy drží na povrchu: kdyby stál v prostoru,
            // otáčení by na kulatém tvaru nebylo vidět.
            _ if matches!(object.shape, Shape::Sphere | Shape::Mesh) => 1.0,
            Mapping::Object => 1.0,
            Mapping::Assembly => 2.0,
        };
        uniform.faces[face.shader_index()] = FaceEffect {
            color: linear(material.color)
                .truncate()
                .extend(effect_index(material.effect, object.shape)),
            background: linear(material.background),
            settings: Vec4::new(
                session.param(&id, DENSITY),
                session.param(&id, WIDTH),
                session.phase(&id) as f32,
                mapping,
            ),
        };
    }
    uniform
}
