//! Vykreslení vlastních shaderů. Každý shader použitý na objektu je samostatná
//! vrstva téže geometrie, která kreslí jen stěny, jež mu patří. Scéna i náhled
//! v dílně používají tentýž materiál, mesh a sestavení uniform.

use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::marker::PhantomData;

use bevy::asset::{embedded_asset, uuid::Uuid};
use bevy::camera::visibility::RenderLayers;
use bevy::mesh::MeshVertexBufferLayoutRef;
use bevy::pbr::{MATERIAL_BIND_GROUP_INDEX, MaterialPipeline, MaterialPipelineKey};
use bevy::prelude::*;
use bevy::render::render_resource::{
    AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
};
use bevy::shader::{Shader, ShaderRef};
use tms_core::audio::AudioState;
use tms_core::math::quat_from_deg;
use tms_core::shader::{self, Compiled};
use tms_core::{Face, Mapping, Object, Session, Shape};

use crate::actions::{Editor, View};
use crate::looks_ui::EffectChoice;
use crate::scene::{CubeAssets, MeshLibrary, PREVIEW_LAYER, SCENE_LAYER};

// Obal shaderu v jádře píše číslo skupiny natvrdo.
const _: () = assert!(MATERIAL_BIND_GROUP_INDEX == shader::BIND_GROUP);

#[derive(Clone, Copy, Debug, Default, PartialEq, ShaderType)]
pub struct CustomFace {
    /// Čas, fáze, mapování, 1 = stěna patří této vrstvě.
    settings: Vec4,
    numbers: [Vec4; 2],
    colors: [Vec4; 4],
}

#[derive(Clone, Copy, Debug, Default, PartialEq, ShaderType)]
pub struct CustomUniform {
    faces: [CustomFace; 6],
    rest: Mat4,
    up: Vec4,
    /// Hudba pro všechny stěny: hlasitost, pásma, kick, fáze, flux, energie
    /// a tempo. Pořadí hlídá obal shaderu v jádře ([`audio_uniform`]).
    audio: [Vec4; 3],
}

/// Rozbor hudby zabalený do uniformu. Sestava musí sedět na `Surface`
/// v [`tms_core::shader`].
fn audio_uniform(state: &AudioState) -> [Vec4; 3] {
    [
        Vec4::new(state.level, state.bass, state.mid, state.treb),
        Vec4::new(state.kick, state.beat, state.bar, state.flux),
        Vec4::new(state.energy, state.bpm, 0.0, 0.0),
    ]
}

#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
#[bind_group_data(ShaderKey)]
pub struct CustomMaterial {
    #[uniform(0)]
    data: CustomUniform,
    shader: u128,
}

/// Který shader má pipeline použít.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ShaderKey(u128);

impl From<&CustomMaterial> for ShaderKey {
    fn from(material: &CustomMaterial) -> Self {
        Self(material.shader)
    }
}

fn shader_handle(key: u128) -> Handle<Shader> {
    Handle::Uuid(Uuid::from_u128(key), PhantomData)
}

impl Material for CustomMaterial {
    fn fragment_shader() -> ShaderRef {
        // Nahrazuje se v `specialize`; tento se nikdy nekreslí.
        "embedded://tms/fallback.wgsl".into()
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }

    fn specialize(
        _: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef,
        key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        if let Some(fragment) = &mut descriptor.fragment {
            fragment.shader = shader_handle(key.bind_group_data.0);
            fragment.entry_point = Some("fragment".into());
        }
        Ok(())
    }
}

/// Přeložené shadery podle zdrojového kódu.
#[derive(Resource, Default)]
pub struct ShaderCache(HashMap<String, Option<(u128, Compiled)>>);

impl ShaderCache {
    fn register(&mut self, compiled: Compiled, shaders: &mut Assets<Shader>) -> (u128, Compiled) {
        let mut hasher = DefaultHasher::new();
        compiled.source.hash(&mut hasher);
        let low = hasher.finish();
        compiled.module.hash(&mut hasher);
        let key = (u128::from(hasher.finish()) << 64) | u128::from(low);
        let handle = shader_handle(key);
        if shaders.get(handle.id()).is_none() {
            let module = Shader::from_wgsl(compiled.module.clone(), format!("tms://{key:032x}"));
            if let Err(e) = shaders.insert(handle.id(), module) {
                error!("shader se nepodařilo zaregistrovat: {e}");
            }
        }
        (key, compiled)
    }

    /// Uložený shader projektu; překládá se jen jednou.
    fn get(&mut self, source: &str, shaders: &mut Assets<Shader>) -> Option<(u128, Compiled)> {
        if !self.0.contains_key(source) {
            let entry = match shader::compile(source) {
                Ok(compiled) => Some(self.register(compiled, shaders)),
                Err(e) => {
                    error!("shader projektu nejde přeložit: {e}");
                    None
                }
            };
            self.0.insert(source.to_owned(), entry);
        }
        self.0.get(source).cloned().flatten()
    }
}

/// Vrstva jednoho shaderu na jednom objektu (nebo na tvaru náhledu).
#[derive(Component)]
pub struct CustomLayer {
    /// `None` = tvar náhledu (dílna nebo Shaderdex).
    object: Option<String>,
    /// Místo v náhledu: 0 dílna, 1 koule, 2 krabice, 3 plocha. Rozlišuje
    /// tvary se stejným meshem, aby si nepřetahovaly entity.
    slot: u8,
    shape: Shape,
    model: Option<String>,
    shader: u128,
}

/// Parametry jedné stěny pro daný shader.
struct FaceValues<'a> {
    compiled: &'a Compiled,
    values: &'a dyn Fn(&str) -> f32,
    colors: &'a dyn Fn(&str) -> [u8; 3],
    time: f64,
    phase: f64,
    mapping: Mapping,
}

fn face_uniform(face: FaceValues) -> CustomFace {
    let mut out = CustomFace {
        settings: Vec4::new(
            face.time as f32,
            face.phase as f32,
            match face.mapping {
                Mapping::Object => 1.0,
                Mapping::Assembly => 2.0,
            },
            1.0,
        ),
        ..default()
    };
    for (i, spec) in face.compiled.numbers.iter().enumerate() {
        out.numbers[i / 4][i % 4] = (face.values)(&spec.key);
    }
    for (i, spec) in face.compiled.colors.iter().enumerate() {
        let [r, g, b] = (face.colors)(&spec.key);
        out.colors[i] = Color::srgb_u8(r, g, b).to_linear().to_vec4();
    }
    out
}

/// Základní umístění objektu (pro mapování přes sestavu) a směr vzhůru v jeho
/// osách právě teď.
pub fn placement(session: &Session, object: &Object) -> (Mat4, Vec4) {
    let rest = Transform {
        translation: Vec3::from_array(object.base.position),
        rotation: quat_from_deg(object.base.rotation_deg),
        scale: Vec3::from_array(object.base.scale),
    };
    let up = session.displayed_pose(object).rotation.inverse() * Vec3::Y;
    (rest.to_matrix(), up.extend(0.0))
}

/// Vrstvy, které objekt potřebuje: shader → nastavení jeho stěn.
fn object_layers(
    editor: &Editor,
    object: &Object,
    cache: &mut ShaderCache,
    shaders: &mut Assets<Shader>,
) -> Vec<(u128, CustomUniform)> {
    let session = &editor.session;
    let (rest, up) = placement(session, object);
    let audio = audio_uniform(&editor.audio.state());
    let mut layers: Vec<(u128, CustomUniform)> = Vec::new();
    for face in Face::ALL {
        let Some(material) = object
            .face_material(face)
            .and_then(|id| session.project.material(id))
        else {
            continue;
        };
        // Vlastní shader projektu, jinak vestavěný efekt se zdrojovým kódem.
        let builtin = material.shader.is_none();
        let source = match material.shader.as_deref() {
            Some(id) => session.project.shader(id).map(|a| a.source.as_str()),
            None => material.effect.source(),
        };
        let Some(source) = source else {
            continue;
        };
        let Some((key, compiled)) = cache.get(source, shaders) else {
            continue;
        };
        let uniform = face_uniform(FaceValues {
            compiled: &compiled,
            values: &|name| session.param(&material.id, name),
            colors: &|name| match name {
                "vzor" if builtin => material.color,
                "pozadi" if builtin => material.background,
                _ => material.colors.get(name).copied().unwrap_or_default(),
            },
            time: session.effect_time(),
            phase: session.phase(&material.id),
            // Na kouli a skenu vzor vždy drží na povrchu (viz `effect.rs`).
            mapping: if matches!(object.shape, Shape::Sphere | Shape::Mesh) {
                Mapping::Object
            } else {
                material.mapping
            },
        });
        let index = match layers.iter().position(|(k, _)| *k == key) {
            Some(index) => index,
            None => {
                layers.push((
                    key,
                    CustomUniform {
                        rest,
                        up,
                        audio,
                        ..default()
                    },
                ));
                layers.len() - 1
            }
        };
        layers[index].1.faces[face.shader_index()] = uniform;
    }
    layers
}

/// Kostka náhledu: všechny stěny s poslední funkční verzí návrhu. Stojí tam,
/// kde objekt s materiálem, aby i mapování přes sestavu vypadalo jako ve scéně.
fn preview_layer(
    editor: &Editor,
    cache: &mut ShaderCache,
    shaders: &mut Assets<Shader>,
) -> Option<(u128, CustomUniform, Transform)> {
    let workshop = editor.workshop.as_ref()?;
    let draft = &workshop.draft;
    let (key, compiled) = cache.register(draft.compiled.clone(), shaders);
    let face = face_uniform(FaceValues {
        compiled: &compiled,
        values: &|name| draft.values.get(name).copied().unwrap_or_default(),
        colors: &|name| draft.colors.get(name).copied().unwrap_or_default(),
        time: workshop.time,
        phase: workshop.phase,
        mapping: draft.mapping,
    });
    let transform = preview_transform(editor);
    let data = CustomUniform {
        faces: [face; 6],
        rest: transform.to_matrix(),
        up: (transform.rotation.inverse() * Vec3::Y).extend(0.0),
        audio: audio_uniform(&editor.audio.state()),
    };
    Some((key, data, transform))
}

/// Tvary ukázky v Shaderdexu: koule, krabice a plocha se samotným
/// shaderem. Stojí v řadě před kamerou náhledu, kterou vidí jen ona.
pub const DEX_SHAPES: [(u8, Shape, Vec3, Vec3); 3] = [
    (
        1,
        Shape::Sphere,
        Vec3::new(-1.05, 0.0, 0.0),
        Vec3::splat(0.95),
    ),
    (2, Shape::Cube, Vec3::ZERO, Vec3::splat(0.92)),
    (
        3,
        Shape::Cube,
        Vec3::new(1.05, 0.0, 0.0),
        Vec3::new(0.95, 0.95, 0.04),
    ),
];

/// Ukázka v Shaderdexu: týž shader na všech třech tvarech, s výchozími
/// hodnotami z kódu. Kreslí se jen při rozbaleném panelu ve fázi 1.
fn dex_layers(
    editor: &Editor,
    cache: &mut ShaderCache,
    shaders: &mut Assets<Shader>,
) -> Vec<Wanted> {
    let dex = &editor.dex;
    if editor.view != View::Work || !dex.open {
        return Vec::new();
    }
    let session = &editor.session;
    let source = match dex.shown.as_ref() {
        Some(EffectChoice::Shader(id)) => session.project.shader(id).map(|a| a.source.as_str()),
        Some(EffectChoice::Builtin(effect)) => effect.preview_source(),
        None => None,
    };
    let Some((key, compiled)) = source.and_then(|source| cache.get(source, shaders)) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for (slot, shape, position, scale) in DEX_SHAPES {
        // Krabice stojí natočená, ať jsou vidět tři stěny naráz.
        let rotation = if slot == 2 {
            Quat::from_euler(EulerRot::YXZ, 0.5, -0.25, 0.0)
        } else {
            Quat::IDENTITY
        };
        let transform = Transform {
            translation: position,
            rotation,
            scale,
        };
        let face = face_uniform(FaceValues {
            compiled: &compiled,
            values: &|name| {
                let spec = compiled.numbers.iter().find(|p| p.key == name);
                spec.map_or(0.0, |p| p.default)
            },
            colors: &|name| {
                let spec = compiled.colors.iter().find(|c| c.key == name);
                spec.map_or([255; 3], |c| c.default)
            },
            time: dex.time,
            phase: dex.phase,
            // Na kouli vzor vždy drží na povrchu (viz `effect.rs`).
            mapping: Mapping::Object,
        });
        out.push(Wanted {
            object: None,
            slot,
            shape,
            model: None,
            shader: key,
            data: CustomUniform {
                faces: [face; 6],
                rest: transform.to_matrix(),
                up: (rotation.inverse() * Vec3::Y).extend(0.0),
                audio: audio_uniform(&editor.audio.state()),
            },
            transform,
        });
    }
    out
}

/// Umístění kostky náhledu: základní póza prvního objektu s materiálem.
pub fn preview_transform(editor: &Editor) -> Transform {
    let session = &editor.session;
    let object = editor.workshop.as_ref().and_then(|w| {
        let first = match &w.target {
            Some(target) => session.target_members(target).into_iter().next()?,
            None => {
                session
                    .material_places(&w.draft.material)
                    .into_iter()
                    .next()?
                    .object
            }
        };
        session.project.object(&first)
    });
    object.map_or_else(
        || Transform::from_xyz(0.0, 1.0, 0.0),
        |o| Transform {
            translation: Vec3::from_array(o.base.position),
            rotation: quat_from_deg(o.base.rotation_deg),
            scale: Vec3::from_array(o.base.scale),
        },
    )
}

struct Wanted {
    object: Option<String>,
    slot: u8,
    shape: Shape,
    model: Option<String>,
    shader: u128,
    data: CustomUniform,
    transform: Transform,
}

/// Udržuje vrstvy vlastních shaderů ve scéně i v náhledu.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn sync_layers(
    mut commands: Commands,
    editor: Res<Editor>,
    assets: Res<CubeAssets>,
    library: Res<MeshLibrary>,
    mut cache: ResMut<ShaderCache>,
    mut shaders: ResMut<Assets<Shader>>,
    mut materials: ResMut<Assets<CustomMaterial>>,
    mut layers: Query<(
        Entity,
        &CustomLayer,
        &mut Transform,
        &MeshMaterial3d<CustomMaterial>,
    )>,
) {
    let session = &editor.session;
    let mut wanted = Vec::new();
    for object in &session.project.objects {
        let pose = session.displayed_pose(object);
        for (shader, data) in object_layers(&editor, object, &mut cache, &mut shaders) {
            wanted.push(Wanted {
                object: Some(object.id.clone()),
                slot: 0,
                shape: object.shape,
                model: object.mesh.clone(),
                shader,
                data,
                transform: Transform {
                    translation: pose.position,
                    rotation: pose.rotation,
                    scale: pose.scale,
                },
            });
        }
    }
    if editor.view == View::Workshop
        && let Some((shader, data, transform)) = preview_layer(&editor, &mut cache, &mut shaders)
    {
        wanted.push(Wanted {
            object: None,
            slot: 0,
            shape: Shape::Cube,
            model: None,
            shader,
            data,
            transform,
        });
    }
    wanted.extend(dex_layers(&editor, &mut cache, &mut shaders));

    for (entity, layer, mut transform, handle) in &mut layers {
        let found = wanted.iter().position(|w| {
            w.object == layer.object
                && w.slot == layer.slot
                && w.shape == layer.shape
                && w.model == layer.model
                && w.shader == layer.shader
        });
        let Some(index) = found else {
            commands.entity(entity).despawn();
            continue;
        };
        let want = wanted.swap_remove(index);
        transform.set_if_neq(want.transform);
        let differs = materials
            .get(&handle.0)
            .is_some_and(|m| m.data != want.data);
        if differs && let Some(mut asset) = materials.get_mut(&handle.0) {
            asset.data = want.data;
        }
    }
    for want in wanted {
        let render_layer = if want.object.is_some() {
            SCENE_LAYER
        } else {
            PREVIEW_LAYER
        };
        commands.spawn((
            Mesh3d(assets.mesh(want.shape, want.model.as_deref(), &library)),
            MeshMaterial3d(materials.add(CustomMaterial {
                data: want.data,
                shader: want.shader,
            })),
            want.transform,
            RenderLayers::layer(render_layer),
            CustomLayer {
                object: want.object,
                slot: want.slot,
                shape: want.shape,
                model: want.model,
                shader: want.shader,
            },
        ));
    }
}

pub struct CustomPlugin;

impl Plugin for CustomPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "fallback.wgsl");
        app.add_plugins(MaterialPlugin::<CustomMaterial>::default())
            .init_resource::<ShaderCache>();
    }
}
