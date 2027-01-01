//! 3D scéna: jedna sada entit, dvě kamery renderující do textur.
//! Entity jsou jen obraz dat v [`tms_core::Session`]; nic se z nich nečte zpět.

use std::collections::HashMap;

use bevy::asset::RenderAssetUsages;
use bevy::camera::{CameraProjection, RenderTarget, SubCameraView, visibility::RenderLayers};
use bevy::core_pipeline::tonemapping::{DebandDither, Tonemapping};
use bevy::light::GlobalAmbientLight;
use bevy::math::Vec3A;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureFormat};
use bevy_egui::{EguiGlobalSettings, PrimaryEguiContext};
use tms_core::camera::WORK_FOV_Y_DEG;
use tms_core::math::quat_from_deg;
use tms_core::primitive;
use tms_core::{Object, Pose, ScannedMesh, Session, Shape};

use crate::actions::{Editor, View};
use crate::custom::preview_transform;
use crate::effect::{CubeMaterial, StripesExtension, uniform_for};

/// Vrstva scény (vidí obě kamery).
pub const SCENE_LAYER: usize = 0;
/// Vrstva pomůcek editoru (vidí jen pracovní kamera).
const HELPER_LAYER: usize = 1;
/// Kostka náhledu v shaderové dílně (vidí jen kamera náhledu).
pub const PREVIEW_LAYER: usize = 2;
/// Hrany předmětů při srovnávání (vidí jen projektor).
const EDGES_LAYER: usize = 3;
/// Rozlišení náhledu dílny.
const PREVIEW_SIZE: UVec2 = UVec2::new(960, 720);

/// Vazba entity na uložitelný identifikátor, tvar a model objektu.
#[derive(Component)]
pub struct SceneObject(pub String, pub Shape, pub Option<String>);

/// Obrysy kreslené přímo do obrazu projektoru, když se srovnává.
#[derive(Default, Reflect, GizmoConfigGroup)]
pub struct ProjectorEdges;

/// Perspektiva s posunutým objektivem.
#[derive(Clone, Debug)]
struct ShiftedPerspective {
    base: PerspectiveProjection,
    shift: Vec2,
}

impl CameraProjection for ShiftedPerspective {
    fn get_clip_from_view(&self) -> Mat4 {
        // Po dělení −z se od obrazu odečte `shift`.
        let mut matrix = self.base.get_clip_from_view();
        matrix.z_axis.x += self.shift.x;
        matrix.z_axis.y += self.shift.y;
        matrix
    }

    fn get_clip_from_view_for_sub(&self, sub_view: &SubCameraView) -> Mat4 {
        // Projektor výřezy nepoužívá.
        self.base.get_clip_from_view_for_sub(sub_view)
    }

    fn update(&mut self, width: f32, height: f32) {
        self.base.update(width, height);
    }

    fn far(&self) -> f32 {
        self.base.far()
    }

    fn get_frustum_corners(&self, z_near: f32, z_far: f32) -> [Vec3A; 8] {
        let half = (self.base.fov * 0.5).tan();
        let mut corners = self.base.get_frustum_corners(z_near, z_far);
        for corner in &mut corners {
            let reach = corner.z.abs() * half;
            corner.x += reach * self.base.aspect_ratio * self.shift.x;
            corner.y += reach * self.shift.y;
        }
        corners
    }
}

#[derive(Component)]
pub struct WorkCamera;

#[derive(Component)]
pub struct ProjectorCamera;

#[derive(Component)]
pub struct PreviewCamera;

#[derive(Resource)]
pub struct Views {
    pub work: Handle<Image>,
    pub projector: Handle<Image>,
    pub preview: Handle<Image>,
    /// Požadovaná velikost pracovního pohledu v pixelech (nastavuje UI).
    pub work_size: UVec2,
}

#[derive(Resource)]
pub struct CubeAssets {
    cube: Handle<Mesh>,
    sphere: Handle<Mesh>,
    /// Válec, kužel a jehlany.
    solids: Vec<(Shape, Handle<Mesh>)>,
}

impl CubeAssets {
    /// Mesh objektu; naskenovaný model se vezme z knihovny.
    pub fn mesh(&self, shape: Shape, model: Option<&str>, library: &MeshLibrary) -> Handle<Mesh> {
        match shape {
            Shape::Cube => self.cube.clone(),
            Shape::Sphere => self.sphere.clone(),
            Shape::Mesh => model
                .and_then(|id| library.0.get(id).cloned())
                .unwrap_or_else(|| self.cube.clone()),
            Shape::Cylinder | Shape::Cone | Shape::Pyramid | Shape::Pyramid3 => self
                .solids
                .iter()
                .find(|(s, _)| *s == shape)
                .map_or_else(|| self.cube.clone(), |(_, mesh)| mesh.clone()),
        }
    }
}

/// Meshe naskenovaných modelů podle ID.
#[derive(Resource, Default)]
pub struct MeshLibrary(HashMap<String, Handle<Mesh>>);

/// Nahraje modely, které ještě nejsou na grafické kartě.
pub fn sync_library(
    editor: Res<Editor>,
    mut library: ResMut<MeshLibrary>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    for asset in &editor.session.project.meshes {
        if !library.0.contains_key(&asset.id)
            && let Some(data) = editor.session.mesh_data(&asset.id)
        {
            library
                .0
                .insert(asset.id.clone(), meshes.add(scanned_mesh(data)));
        }
    }
}

/// Bevy mesh skenu s lokální pozicí v UV kanálech jako u krychle.
pub fn scanned_mesh(data: &ScannedMesh) -> Mesh {
    solid_mesh(data, &[])
}

/// Totéž; `faces` jsou stěny vrcholů pro shader (prázdné = podle polohy).
/// Číslo stěny + 1 jde v UV1.y, 0 znamená „určit podle lokální pozice“.
pub fn solid_mesh(data: &ScannedMesh, faces: &[u8]) -> Mesh {
    let uv_xy: Vec<[f32; 2]> = data.positions.iter().map(|p| [p[0], p[1]]).collect();
    let uv_z: Vec<[f32; 2]> = data
        .positions
        .iter()
        .enumerate()
        .map(|(i, p)| [p[2], faces.get(i).map_or(0.0, |f| f32::from(*f) + 1.0)])
        .collect();
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, data.positions.clone())
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, data.normals.clone())
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv_xy)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, uv_z)
    .with_inserted_indices(Indices::U32(data.indices.clone()))
}

fn target_image(size: UVec2) -> Image {
    Image::new_target_texture(size.x, size.y, TextureFormat::Rgba8UnormSrgb, None)
}

pub fn setup(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut gizmos: ResMut<GizmoConfigStore>,
    mut egui_settings: ResMut<EguiGlobalSettings>,
    mut ambient: ResMut<GlobalAmbientLight>,
) {
    egui_settings.auto_create_primary_context = false;

    let (config, _) = gizmos.config_mut::<DefaultGizmoConfigGroup>();
    config.render_layers = RenderLayers::layer(HELPER_LAYER);
    config.line.width = 2.0;
    let (edges, _) = gizmos.config_mut::<ProjectorEdges>();
    edges.render_layers = RenderLayers::layer(EDGES_LAYER);
    edges.line.width = 4.0;
    // Čára leží přesně na hraně; posun jen brání probleskávání plochy.
    edges.depth_bias = -0.002;

    commands.insert_resource(CubeAssets {
        cube: meshes.add(beveled_cube(0.012)),
        sphere: meshes.add(sphere_mesh()),
        solids: [
            Shape::Cylinder,
            Shape::Cone,
            Shape::Pyramid,
            Shape::Pyramid3,
        ]
        .into_iter()
        .filter_map(|s| {
            let (data, faces) = primitive::solid(s)?;
            Some((s, meshes.add(solid_mesh(&data, &faces))))
        })
        .collect(),
    });

    let views = Views {
        work: images.add(target_image(UVec2::new(800, 600))),
        projector: images.add(target_image(UVec2::new(1280, 720))),
        preview: images.add(target_image(PREVIEW_SIZE)),
        work_size: UVec2::new(800, 600),
    };

    commands.spawn((
        WorkCamera,
        Camera3d::default(),
        Camera {
            order: -2,
            clear_color: ClearColorConfig::Custom(Color::srgb(0.12, 0.13, 0.16)),
            ..default()
        },
        RenderTarget::Image(views.work.clone().into()),
        Projection::Perspective(PerspectiveProjection {
            fov: WORK_FOV_Y_DEG.to_radians(),
            near: 0.05,
            ..default()
        }),
        Tonemapping::None,
        DebandDither::Disabled,
        RenderLayers::from_layers(&[SCENE_LAYER, HELPER_LAYER]),
    ));
    commands.spawn((
        ProjectorCamera,
        Camera3d::default(),
        Camera {
            order: -1,
            // Černá = projektor na tomto místě nesvítí.
            clear_color: ClearColorConfig::Custom(Color::BLACK),
            ..default()
        },
        RenderTarget::Image(views.projector.clone().into()),
        Tonemapping::None,
        DebandDither::Disabled,
        RenderLayers::from_layers(&[SCENE_LAYER, EDGES_LAYER]),
    ));
    commands.spawn((
        PreviewCamera,
        Camera3d::default(),
        Camera {
            order: -3,
            is_active: false,
            clear_color: ClearColorConfig::Custom(Color::BLACK),
            ..default()
        },
        RenderTarget::Image(views.preview.clone().into()),
        Tonemapping::None,
        DebandDither::Disabled,
        RenderLayers::layer(PREVIEW_LAYER),
    ));
    // Kamera okna, která kreslí jen uživatelské rozhraní.
    commands.spawn((PrimaryEguiContext, Camera2d, RenderLayers::none()));

    // Osvětlení náhledu: hlavní světlo shora zleva zepředu a slabší zprava,
    // aby měly viditelné stěny bílých kostek různý jas.
    ambient.brightness = 180.0;
    for (direction, illuminance) in [
        (Vec3::new(-0.35, 0.75, 0.55), 2600.0),
        (Vec3::new(0.9, 0.2, 0.35), 800.0),
        // Přesně zezadu, jen pro čitelnost při obletu; čela, boky ani horní
        // stěny neosvětluje.
        (Vec3::NEG_Z, 1000.0),
    ] {
        commands.spawn((
            DirectionalLight {
                illuminance,
                ..default()
            },
            Transform::from_translation(direction).looking_at(Vec3::ZERO, Vec3::Y),
            // Svítí i na model v náhledu Scan dílny.
            RenderLayers::from_layers(&[SCENE_LAYER, PREVIEW_LAYER]),
        ));
    }

    commands.insert_resource(views);
}

/// Asset materiálu pro jednu kostku: bílý základ a nastavení efektů stěn.
fn cube_material(session: &Session, object: &Object) -> CubeMaterial {
    CubeMaterial {
        base: StandardMaterial {
            base_color: Color::WHITE,
            perceptual_roughness: 1.0,
            reflectance: 0.0,
            ..default()
        },
        extension: StripesExtension {
            stripes: uniform_for(session, object),
        },
    }
}

/// Vytvoří/zruší entity podle projektu, nastaví jim právě zobrazovanou pózu
/// a efekty stěn. Obě kamery vidí tytéž entity, tedy i tentýž okamžik efektu.
pub fn sync_objects(
    mut commands: Commands,
    editor: Res<Editor>,
    assets: Res<CubeAssets>,
    library: Res<MeshLibrary>,
    mut materials: ResMut<Assets<CubeMaterial>>,
    mut objects: Query<(
        Entity,
        &SceneObject,
        &mut Transform,
        &MeshMaterial3d<CubeMaterial>,
    )>,
) {
    let session = &editor.session;
    let mut present = Vec::new();
    for (entity, id, mut transform, material) in &mut objects {
        // Stejné ID může po smazání patřit objektu jiného tvaru.
        match session
            .project
            .object(&id.0)
            .filter(|o| o.shape == id.1 && o.mesh == id.2)
        {
            Some(object) => {
                let pose = session.displayed_pose(object);
                transform.set_if_neq(Transform {
                    translation: pose.position,
                    rotation: pose.rotation,
                    scale: pose.scale,
                });
                let wanted = uniform_for(session, object);
                // Přepisovat jen při změně, ať se zbytečně nenahrává na GPU.
                let differs = materials
                    .get(&material.0)
                    .is_some_and(|m| m.extension.stripes != wanted);
                if differs && let Some(mut asset) = materials.get_mut(&material.0) {
                    asset.extension.stripes = wanted;
                }
                present.push(id.0.as_str());
            }
            None => commands.entity(entity).despawn(),
        }
    }
    for object in &session.project.objects {
        if !present.contains(&object.id.as_str()) {
            let pose = session.displayed_pose(object);
            commands.spawn((
                SceneObject(object.id.clone(), object.shape, object.mesh.clone()),
                Mesh3d(assets.mesh(object.shape, object.mesh.as_deref(), &library)),
                MeshMaterial3d(materials.add(cube_material(session, object))),
                Transform {
                    translation: pose.position,
                    rotation: pose.rotation,
                    scale: pose.scale,
                },
                RenderLayers::layer(SCENE_LAYER),
            ));
        }
    }
}

type ProjectorQuery<'w, 's> = Single<
    'w,
    's,
    (&'static mut Transform, &'static mut Projection),
    (With<ProjectorCamera>, Without<WorkCamera>),
>;

pub fn sync_cameras(
    editor: Res<Editor>,
    views: Res<Views>,
    mut images: ResMut<Assets<Image>>,
    mut work: Single<&mut Transform, (With<WorkCamera>, Without<ProjectorCamera>)>,
    projector: ProjectorQuery,
) {
    work.set_if_neq(Transform {
        translation: editor.orbit.position(),
        rotation: editor.orbit.rotation(),
        scale: Vec3::ONE,
    });

    let settings = &editor.session.project.projector;
    let (mut transform, mut projection) = projector.into_inner();
    transform.set_if_neq(Transform {
        translation: Vec3::from_array(settings.position),
        rotation: quat_from_deg(settings.rotation_deg),
        scale: Vec3::ONE,
    });
    let fov = settings.fov_y_deg.to_radians();
    let shift = Vec2::from_array(settings.lens_shift);
    let same = matches!(&*projection, Projection::Custom(p)
        if p.get::<ShiftedPerspective>().is_some_and(|p| p.base.fov == fov && p.shift == shift));
    if !same {
        let base = PerspectiveProjection {
            fov,
            near: 0.05,
            aspect_ratio: settings.aspect(),
            ..default()
        };
        *projection = Projection::custom(ShiftedPerspective { base, shift });
    }

    let [w, h] = settings.resolution;
    for (handle, wanted) in [
        (&views.work, views.work_size),
        (&views.projector, UVec2::new(w, h)),
    ] {
        let differs = images.get(handle).is_some_and(|i| i.size() != wanted);
        if differs && let Some(mut image) = images.get_mut(handle) {
            image.resize(Extent3d {
                width: wanted.x,
                height: wanted.y,
                depth_or_array_layers: 1,
            });
        }
    }
}

/// Vzdálenost kamery od tvarů Shaderdexu: všechny tři se vejdou vedle sebe
/// do šířky obrazu náhledu.
const DEX_DISTANCE: f32 = 3.0;

/// Kamera náhledu obíhá kostku z dílny; běží jen, když je dílna otevřená.
pub fn sync_preview_camera(
    editor: Res<Editor>,
    camera: Single<(&mut Camera, &mut Transform), With<PreviewCamera>>,
) {
    let (mut camera, mut transform) = camera.into_inner();
    if editor.view == View::Scan {
        camera.is_active = true;
        if let Some(scan) = &editor.scan {
            transform.set_if_neq(scan.camera());
        }
        return;
    }
    // Shaderdex ukazuje tvary v řadě ve fázi 1; kamera se na ně dívá zpředu,
    // aby byl shader na ploše vidět nezkresleně.
    if editor.view == View::Work {
        let open = editor.dex.open && editor.dex.shown.is_some();
        camera.is_active = open;
        if open {
            transform.set_if_neq(
                Transform::from_xyz(0.0, 0.0, DEX_DISTANCE).looking_at(Vec3::ZERO, Vec3::Y),
            );
        }
        return;
    }
    let open = editor.view == View::Workshop && editor.workshop.is_some();
    if camera.is_active != open {
        camera.is_active = open;
    }
    let Some(workshop) = editor.workshop.as_ref() else {
        return;
    };
    let cube = preview_transform(&editor);
    let distance = 3.2 * cube.scale.max_element();
    let direction = Quat::from_euler(EulerRot::YXZ, workshop.yaw, workshop.pitch, 0.0) * Vec3::Z;
    transform.set_if_neq(
        Transform::from_translation(cube.translation + direction * distance)
            .looking_at(cube.translation, Vec3::Y),
    );
}

/// Obrys krychle (hrany) nebo koule (tři kružnice).
fn outline<G: GizmoConfigGroup>(
    gizmos: &mut Gizmos<G>,
    session: &Session,
    object: &Object,
    grow: f32,
    color: Color,
) {
    let shape = object.shape;
    let pose: Pose = session.displayed_pose(object);
    let transform = Transform {
        translation: pose.position,
        rotation: pose.rotation,
        scale: pose.scale * grow,
    };
    match shape {
        Shape::Cube => gizmos.cube(transform, color),
        Shape::Mesh => {
            if let Some(mesh) = object.mesh.as_deref().and_then(|id| session.mesh_data(id)) {
                let (min, max) = mesh.bounds();
                let (min, max) = (Vec3::from_array(min), Vec3::from_array(max));
                let centre = transform.transform_point((min + max) * 0.5);
                gizmos.cube(
                    Transform {
                        translation: centre,
                        scale: transform.scale * (max - min),
                        ..transform
                    },
                    color,
                );
            }
        }
        Shape::Cylinder | Shape::Cone | Shape::Pyramid | Shape::Pyramid3 => {
            for line in primitive::outline(shape) {
                gizmos.linestrip(
                    line.into_iter().map(|p| transform.transform_point(p)),
                    color,
                );
            }
        }
        Shape::Sphere => {
            for axis in 0..3 {
                let ring = (0..=48).map(|i| {
                    let angle = i as f32 / 48.0 * std::f32::consts::TAU;
                    let mut point = Vec3::ZERO;
                    point[(axis + 1) % 3] = angle.cos() * 0.5;
                    point[(axis + 2) % 3] = angle.sin() * 0.5;
                    transform.transform_point(point)
                });
                gizmos.linestrip(ring, color);
            }
        }
    }
}

/// Koule o průměru 1 s lokální pozicí v UV kanálech jako u krychle.
fn sphere_mesh() -> Mesh {
    let mesh = Sphere::new(0.5).mesh().uv(64, 48);
    let positions: Vec<[f32; 3]> = mesh
        .attribute(Mesh::ATTRIBUTE_POSITION)
        .and_then(|a| a.as_float3())
        .map(<[_]>::to_vec)
        .unwrap_or_default();
    let uv_xy: Vec<[f32; 2]> = positions.iter().map(|p| [p[0], p[1]]).collect();
    let uv_z: Vec<[f32; 2]> = positions.iter().map(|p| [p[2], 0.0]).collect();
    mesh.with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv_xy)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, uv_z)
}

/// Hrany předmětů v obraze projektoru, dokud se srovnává.
pub fn draw_projector_edges(editor: Res<Editor>, mut gizmos: Gizmos<ProjectorEdges>) {
    // Obrysy pomáhají srovnávat i tvarovat; jinak do obrazu nepatří.
    if editor.align.is_none() && editor.shaping.is_none() {
        return;
    }
    let color = Color::srgb(0.1, 0.9, 0.35);
    for object in &editor.session.project.objects {
        outline(&mut gizmos, &editor.session, object, 1.0, color);
    }
}

/// Mřížka, obrys výběru a znázornění projektoru – pouze pracovní pohled.
pub fn draw_helpers(editor: Res<Editor>, mut gizmos: Gizmos) {
    let grid = Color::srgb(0.28, 0.3, 0.35);
    for i in -5..=5 {
        let i = i as f32;
        gizmos.line(Vec3::new(i, 0.0, -5.0), Vec3::new(i, 0.0, 5.0), grid);
        gizmos.line(Vec3::new(-5.0, 0.0, i), Vec3::new(5.0, 0.0, i), grid);
    }
    gizmos.line(
        Vec3::ZERO,
        Vec3::new(5.0, 0.0, 0.0),
        Color::srgb(0.8, 0.25, 0.25),
    );
    gizmos.line(
        Vec3::ZERO,
        Vec3::new(0.0, 0.0, 5.0),
        Color::srgb(0.3, 0.45, 0.9),
    );

    let session = &editor.session;
    // Nestínované barvy efektu schovají tvar, proto obrysy objektů.
    if !editor.hide_edges {
        for object in &session.project.objects {
            let has_effect = object.material.is_some() || !object.face_materials.is_empty();
            if has_effect && !session.is_selected(&object.id) {
                outline(
                    &mut gizmos,
                    session,
                    object,
                    1.003,
                    Color::srgba(1.0, 1.0, 1.0, 0.45),
                );
            }
        }
    }
    for object in session.selected_objects() {
        outline(
            &mut gizmos,
            session,
            object,
            1.03,
            Color::srgb(1.0, 0.55, 0.0),
        );
    }

    // Projektor: poloha a obrys zorného jehlanu.
    let p = &session.project.projector;
    let origin = Vec3::from_array(p.position);
    let rotation = quat_from_deg(p.rotation_deg);
    let half_h = (p.fov_y_deg.to_radians() * 0.5).tan();
    let half_w = half_h * p.aspect();
    let [sx, sy] = p.lens_shift;
    let depth = 1.2;
    let corners = [(-1.0, 1.0), (1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)].map(|(x, y)| {
        origin + rotation * (Vec3::new((x + sx) * half_w, (y + sy) * half_h, -1.0) * depth)
    });
    let color = Color::srgb(0.2, 0.75, 0.8);
    for (i, corner) in corners.iter().enumerate() {
        gizmos.line(origin, *corner, color);
        gizmos.line(*corner, corners[(i + 1) % 4], color);
    }
}

/// Krychle o hraně 1 se zkosenými hranami. Zkosení zachytí světlo, takže jsou
/// vidět i spáry mezi dotýkajícími se bílými kostkami.
fn beveled_cube(bevel: f32) -> Mesh {
    const H: f32 = 0.5;
    let inner = H - bevel;
    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut normals: Vec<[f32; 3]> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();

    // Konvexní plocha; pořadí vrcholů se otočí tak, aby mířila ven.
    let mut face = |points: &[Vec3]| {
        let center = points.iter().sum::<Vec3>() / points.len() as f32;
        let mut points = points.to_vec();
        let mut normal = (points[1] - points[0])
            .cross(points[2] - points[0])
            .normalize();
        if normal.dot(center) < 0.0 {
            points.reverse();
            normal = -normal;
        }
        let first = positions.len() as u32;
        for p in &points {
            positions.push(p.to_array());
            normals.push(normal.to_array());
        }
        for i in 1..points.len() as u32 - 1 {
            indices.extend([first, first + i, first + i + 1]);
        }
    };

    // Bod u rohu `s` (znaménka os), který leží na stěně kolmé k ose `axis`.
    let corner = |s: Vec3, axis: usize| {
        let mut p = s * inner;
        p[axis] = s[axis] * H;
        p
    };
    let signs = [-1.0_f32, 1.0];
    for axis in 0..3 {
        let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
        // Stěny.
        for side in signs {
            let quad = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(a, b)| {
                let mut s = Vec3::ZERO;
                s[axis] = side;
                s[u] = a;
                s[v] = b;
                corner(s, axis)
            });
            face(&quad);
        }
        // Hrany rovnoběžné s osou `axis`.
        for a in signs {
            for b in signs {
                let end = |t: f32| {
                    let mut s = Vec3::ZERO;
                    s[axis] = t;
                    s[u] = a;
                    s[v] = b;
                    s
                };
                face(&[
                    corner(end(-1.0), u),
                    corner(end(1.0), u),
                    corner(end(1.0), v),
                    corner(end(-1.0), v),
                ]);
            }
        }
    }
    // Rohy.
    for x in signs {
        for y in signs {
            for z in signs {
                let s = Vec3::new(x, y, z);
                face(&[corner(s, 0), corner(s, 1), corner(s, 2)]);
            }
        }
    }

    // Lokální pozice i pro shader efektu: x, y do UV0 a z do UV1.
    let uv_xy: Vec<[f32; 2]> = positions.iter().map(|p| [p[0], p[1]]).collect();
    let uv_z: Vec<[f32; 2]> = positions.iter().map(|p| [p[2], 0.0]).collect();

    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv_xy)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, uv_z)
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_indices(Indices::U32(indices))
}
