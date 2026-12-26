//! Dark animus-style scene - minimal grid floor fading into void
use crate::*;
use avian3d::prelude::*;
use bevy::light::CascadeShadowConfigBuilder;
use bevy_skein::SkeinPlugin;

/// Physics collision layers. Enemies only interact with the player/environment,
/// never with each other — eliminating O(N²) enemy-enemy narrow phase checks.
#[derive(PhysicsLayer, Clone, Copy, Debug, Default)]
pub enum GameLayer {
    #[default]
    Default,
    Player,
    Enemy,
    Environment,
}

pub fn plugin(app: &mut App) {
    app.add_plugins((PhysicsPlugins::default(), SkeinPlugin::default()))
        .add_systems(OnEnter(Screen::Gameplay), setup_animus_scene);
}

/// Dark animus scene — near-black floor with faintly glowing grid lines
fn setup_animus_scene(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut grids: ResMut<Assets<GizmoAsset>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    // Large floor plane
    let floor_size = 500.0;
    let floor_mesh = meshes.add(Plane3d::default().mesh().size(floor_size, floor_size));

    let floor_material = materials.add(StandardMaterial {
        base_color: colors::NEUTRAL920,
        perceptual_roughness: 0.9,
        metallic: 0.0,
        reflectance: 0.05,
        ..default()
    });

    // Spawn floor with collision
    commands.spawn((
        DespawnOnExit(InRun),
        Name::new("AnimusFloor"),
        Mesh3d(floor_mesh),
        MeshMaterial3d(floor_material),
        Transform::from_translation(Vec3::ZERO),
        Collider::half_space(Vec3::Y),
        RigidBody::Static,
        CollisionLayers::new(GameLayer::Environment, LayerMask::ALL),
    ));

    let mut grid = GizmoAsset::new();
    grid.grid(
        Quat::from_rotation_x(std::f32::consts::FRAC_PI_2),
        UVec2::splat(200),
        Vec2::splat(2.0),
        colors::NEUTRAL900,
    );
    commands.spawn((
        DespawnOnExit(InRun),
        Gizmo {
            handle: grids.add(grid),
            line_config: GizmoLineConfig {
                width: 1.0,
                ..default()
            },
            ..default()
        },
        Transform::from_xyz(0.0, 0.005, 0.0),
    ));

    commands.insert_resource(GlobalAmbientLight {
        color: Color::WHITE,
        brightness: 1500.0,
        ..Default::default()
    });

    commands.spawn((
        DespawnOnExit(InRun),
        DirectionalLight {
            color: Color::WHITE,
            illuminance: 4000.0,
            shadow_maps_enabled: true,
            ..default()
        },
        CascadeShadowConfigBuilder {
            num_cascades: 1,
            maximum_distance: 30.0,
            ..default()
        }
        .build(),
        Transform::from_rotation(Quat::from_euler(EulerRot::XYZ, -0.7, 0.3, 0.0)),
    ));
}
