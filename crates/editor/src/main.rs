//! Desktopový editor TMS (tomo mefekr studio).

mod actions;
mod align_ui;
mod audio;
mod audio_ui;
mod custom;
mod dex_ui;
mod effect;
mod looks_ui;
mod material_ui;
mod monster_ui;
mod output;
mod scan;
mod scan_mask_editor;
mod scan_scene;
mod scan_ui;
mod scene;
mod shape_ui;
mod ui;
mod workshop_ui;

use std::path::PathBuf;

use bevy::prelude::*;
use bevy::window::{PrimaryWindow, WindowPlugin, WindowResolution};
use bevy_egui::{EguiPlugin, EguiPrimaryContextPass};

use crate::actions::Editor;

fn main() {
    // Volitelný argument: projekt, který se má po spuštění otevřít.
    let mut editor = Editor::default();
    if let Some(path) = std::env::args_os().nth(1) {
        editor.open(&PathBuf::from(path));
    }

    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "TMS – tomo mefekr studio".into(),
                resolution: WindowResolution::new(1600, 900),
                ..default()
            }),
            // Zavření okna řeší editor sám kvůli neuloženým změnám.
            close_when_requested: false,
            ..default()
        }))
        .add_plugins(EguiPlugin::default())
        .add_plugins(effect::EffectPlugin)
        .add_plugins(custom::CustomPlugin)
        .insert_resource(editor)
        .init_resource::<scene::MeshLibrary>()
        .init_gizmo_group::<scene::ProjectorEdges>()
        .add_systems(Startup, (scene::setup, maximize_window))
        .add_systems(
            Update,
            (
                actions::close_requests,
                looks_ui::look_keys,
                output::window_events,
                actions::run,
                output::sync,
                actions::playback,
                scan::poll,
            )
                .chain(),
        )
        .add_systems(EguiPrimaryContextPass, ui::draw)
        .add_systems(output::OutputPass, output::draw)
        .add_systems(
            PostUpdate,
            (
                scene::sync_library,
                scene::sync_objects,
                scene::sync_cameras,
                scene::sync_preview_camera,
                scene::draw_helpers,
                scene::draw_projector_edges,
                custom::sync_layers,
                scan_scene::sync,
            )
                .chain()
                .before(TransformSystems::Propagate),
        )
        .run();
}

/// Editor se otevírá přes celou obrazovku; rozlišení výše platí po obnovení.
fn maximize_window(mut window: Single<&mut Window, With<PrimaryWindow>>) {
    window.set_maximized(true);
}
