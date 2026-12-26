// Disable console on Windows for non-dev builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use bevy::asset::load_internal_binary_asset;
use bevy::render::settings::{RenderCreation, WgpuSettings};
use bevy::{app::App, asset::AssetMetaCheck, log, prelude::*};
use bevy_fix_cursor_unlock_web::prelude::*;

pub mod asset_loading;
pub mod audio;
pub mod camera;
pub mod combat;
pub mod game;
#[cfg(not(target_arch = "wasm32"))]
pub mod gpu_pass_profiler;
pub use game_client_models as models;
pub use game_client_networking as networking;
pub mod player;
pub mod postfx;
pub mod profiling;
pub mod rendering;
pub mod scene;
pub mod screens;
pub mod scripting;
pub mod ui;

use asset_loading::{AudioSources, Models, ResourceHandles};
use audio::*;
use models::*;
use ui::*;

fn main() {
    let mut app = App::new();

    #[cfg(all(feature = "dev", not(target_arch = "wasm32")))]
    app.register_asset_source(
        "runes",
        bevy::asset::io::AssetSourceBuilder::platform_default(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../core/runes"),
            None,
        ),
    );

    let window = WindowPlugin {
        primary_window: Some(Window {
            title: "WASM Fantasia".to_string(),
            fit_canvas_to_parent: true,
            visible: false,
            ..default()
        }),
        ..default()
    };
    let assets = AssetPlugin {
        meta_check: AssetMetaCheck::Never,
        ..default()
    };
    let filter = "info,cosmic_text=info,calloop=off,symphonia=off,naga=off,wgpu=warn,wgpu_core=error,bevy_core_pipeline=error,bevy_pbr=error,bevy_dev_tools=warn".to_string();
    let log_level = log::LogPlugin {
        level: log::Level::TRACE,
        filter,
        custom_layer: profiling::system_profile_layer,
        ..Default::default()
    };

    // On WASM, request both WebGPU and WebGL2 backends so browsers without WebGPU (Firefox) fall back to WebGL2.
    // Bevy's default only requests BROWSER_WEBGPU when the webgpu feature is enabled, which breaks Firefox.
    #[cfg(target_arch = "wasm32")]
    let render = bevy::render::RenderPlugin {
        render_creation: RenderCreation::Automatic(Box::new(WgpuSettings {
            backends: Some(
                bevy::render::settings::Backends::BROWSER_WEBGPU
                    | bevy::render::settings::Backends::GL,
            ),
            ..default()
        })),
        ..default()
    };
    #[cfg(not(target_arch = "wasm32"))]
    let render = bevy::render::RenderPlugin {
        render_creation: RenderCreation::Automatic(Box::new(WgpuSettings {
            features: bevy::render::settings::WgpuFeatures::TIMESTAMP_QUERY
                | bevy::render::settings::WgpuFeatures::TIMESTAMP_QUERY_INSIDE_ENCODERS,
            ..default()
        })),
        ..default()
    };

    app.insert_resource(ClearColor(ui::colors::VOID));
    app.insert_resource(WindowRevealCountdown(3));
    app.add_plugins(
        DefaultPlugins
            .set(window)
            .set(assets)
            .set(log_level)
            .set(render),
    );
    app.add_plugins((
        bevy::diagnostic::FrameTimeDiagnosticsPlugin::default(),
        bevy::diagnostic::EntityCountDiagnosticsPlugin::default(),
    ));
    app.add_plugins(bevy_hanabi::HanabiPlugin);
    app.add_plugins(bevy_open_vat::prelude::OpenVatPlugin);

    app.add_systems(
        Update,
        reveal_window.run_if(resource_exists::<WindowRevealCountdown>),
    );

    // custom plugins. the order is important
    // be sure you use resources/types AFTER you add plugins that insert them
    app.add_plugins((
        FixPointerUnlockPlugin,
        audio::plugin,
        asset_loading::plugin,
        ui::plugin,
        scripting::plugin,
        game::plugin,
    ));
    #[cfg(not(target_arch = "wasm32"))]
    app.add_plugins(gpu_pass_profiler::plugin);

    app.add_plugins(networking::NetworkingPlugin);

    // Embedded so text never waits on an asset fetch; Regular replaces the default font
    let font = |bytes: &[u8], _path: String| Font::from_bytes(bytes.to_vec());
    load_internal_binary_asset!(
        app,
        Handle::<Font>::default(),
        "../assets/fonts/IBMPlexSans-Regular.ttf",
        font
    );
    load_internal_binary_asset!(
        app,
        fonts::LIGHT,
        "../assets/fonts/IBMPlexSans-Light.ttf",
        font
    );
    load_internal_binary_asset!(
        app,
        fonts::SEMIBOLD,
        "../assets/fonts/IBMPlexSans-SemiBold.ttf",
        font
    );
    app.run();
}

/// Wait a few frames before showing the window so shaders compile and the
/// magenta fallback never appears on screen (Bevy bug #20756).
#[derive(Resource)]
struct WindowRevealCountdown(u8);

fn reveal_window(
    mut countdown: ResMut<WindowRevealCountdown>,
    mut windows: Query<&mut Window>,
    mut commands: Commands,
) {
    if countdown.0 > 0 {
        countdown.0 -= 1;
        return;
    }
    if let Ok(mut window) = windows.single_mut() {
        window.visible = true;
    }
    commands.remove_resource::<WindowRevealCountdown>();
}
