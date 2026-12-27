//! A dark arena: a tiled floor that answers impacts, lit to carve bodies out of the void.
use crate::*;
use avian3d::prelude::*;
use bevy::light::CascadeShadowConfigBuilder;
use bevy_skein::SkeinPlugin;

pub mod floor;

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
    app.add_plugins((
        PhysicsPlugins::default(),
        SkeinPlugin::default(),
        floor::plugin,
    ))
    .add_systems(OnEnter(Screen::Gameplay), setup_arena);
}

fn setup_arena(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    floor: Res<floor::Floor>,
) {
    commands.spawn((
        DespawnOnExit(InRun),
        Name::new("ArenaFloor"),
        Mesh3d(meshes.add(Plane3d::default().mesh().size(500.0, 500.0))),
        MeshMaterial3d(floor.material.clone()),
        Transform::default(),
        Collider::half_space(Vec3::Y),
        RigidBody::Static,
        CollisionLayers::new(GameLayer::Environment, LayerMask::ALL),
    ));

    // Low ambient light keeps the shapes. The two directional lights draw them.
    commands.insert_resource(GlobalAmbientLight {
        color: Color::srgb(0.62, 0.70, 1.0),
        brightness: 320.0,
        ..default()
    });

    commands.spawn((
        DespawnOnExit(InRun),
        Name::new("KeyLight"),
        DirectionalLight {
            color: Color::srgb(1.0, 0.95, 0.88),
            illuminance: 6500.0,
            shadow_maps_enabled: true,
            ..default()
        },
        CascadeShadowConfigBuilder {
            num_cascades: 1,
            maximum_distance: 30.0,
            ..default()
        }
        .build(),
        Transform::from_rotation(Quat::from_euler(EulerRot::XYZ, -0.9, 0.5, 0.0)),
    ));

    commands.spawn((
        DespawnOnExit(InRun),
        Name::new("RimLight"),
        DirectionalLight {
            color: Color::srgb(0.45, 0.60, 1.0),
            illuminance: 7000.0,
            ..default()
        },
        Transform::from_rotation(Quat::from_euler(EulerRot::YXZ, 2.7, -0.35, 0.0)),
    ));
}
