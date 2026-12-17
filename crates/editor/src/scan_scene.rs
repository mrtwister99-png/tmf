//! 3D náhled Scan dílny: model, drátěný model a obalový kvádr ve vrstvě
//! náhledu, stejným rendererem jako scéna.

use std::sync::Arc;

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::RenderLayers;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use tms_core::ScannedMesh;
use tms_core::scan::export::linear_color;

use crate::actions::{Editor, View};
use crate::scan::Surface;
use crate::scene::{PREVIEW_LAYER, scanned_mesh};

#[derive(Component)]
pub struct ScanPreview;

/// Co je právě v náhledu; přestavuje se jen při změně.
#[derive(Default)]
pub struct Shown(Option<(usize, Surface, bool)>);

fn lines(positions: Vec<[f32; 3]>, indices: Vec<u32>) -> Mesh {
    Mesh::new(PrimitiveTopology::LineList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_indices(Indices::U32(indices))
}

fn wireframe(data: &ScannedMesh) -> Mesh {
    let indices = data
        .indices
        .chunks_exact(3)
        .flat_map(|t| [t[0], t[1], t[1], t[2], t[2], t[0]])
        .collect();
    lines(data.positions.clone(), indices)
}

fn bounding_box(data: &ScannedMesh) -> Mesh {
    let (min, max) = data.bounds();
    let positions = (0..8)
        .map(|i| std::array::from_fn(|a| if i >> a & 1 == 1 { max[a] } else { min[a] }))
        .collect();
    let indices = (0..8u32)
        .flat_map(|i| [1u32, 2, 4].map(|bit| (i, i | bit)))
        .filter(|(a, b)| a != b)
        .flat_map(|(a, b)| [a, b])
        .collect();
    lines(positions, indices)
}

pub fn sync(
    mut commands: Commands,
    editor: Res<Editor>,
    mut shown: Local<Shown>,
    existing: Query<Entity, With<ScanPreview>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let scan = editor.scan.as_ref().filter(|_| editor.view == View::Scan);
    let data = scan.and_then(|s| s.draft.last_mesh.as_ref());
    let wanted = scan
        .zip(data)
        .map(|(s, mesh)| (Arc::as_ptr(mesh) as usize, s.surface, s.show_box));
    if shown.0 == wanted {
        return;
    }
    shown.0 = wanted;
    for entity in &existing {
        commands.entity(entity).despawn();
    }
    let (Some(scan), Some(data)) = (scan, data) else {
        return;
    };

    let flat = |color: Color| StandardMaterial {
        base_color: color,
        unlit: true,
        ..default()
    };
    let lit = StandardMaterial {
        base_color: Color::WHITE,
        perceptual_roughness: 0.9,
        reflectance: 0.1,
        ..default()
    };
    let mut parts = Vec::new();
    match scan.surface {
        Surface::Solid => parts.push((scanned_mesh(data), lit)),
        Surface::Colors => {
            let colors: Vec<[f32; 4]> = data
                .colors
                .iter()
                .map(|c| {
                    let [r, g, b] = linear_color(*c);
                    [r, g, b, 1.0]
                })
                .collect();
            let mesh = scanned_mesh(data).with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors);
            parts.push((mesh, lit));
        }
        Surface::Wireframe => {
            parts.push((wireframe(data), flat(Color::srgb(0.75, 0.82, 0.8))));
        }
    }
    if scan.show_box {
        parts.push((bounding_box(data), flat(Color::srgb(1.0, 0.6, 0.1))));
    }
    for (mesh, material) in parts {
        commands.spawn((
            ScanPreview,
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(materials.add(material)),
            RenderLayers::layer(PREVIEW_LAYER),
        ));
    }
}
