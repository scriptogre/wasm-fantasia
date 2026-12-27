//! Oversized burning fists. They swell into each blow and heat up with Fury,
//! so the strikes read even when the fighter is small on screen.

use super::*;
use crate::combat::ScreenShake;
use bevy::gltf::GltfMaterialName;

const RADIUS: f32 = 0.125;
/// From the wrist joint to the knuckles, along the bone.
const KNUCKLES: Vec3 = Vec3::new(0.0, 0.10, 0.0);
/// Extra size of the striking fist on contact.
const SWELL: f32 = 1.5;
const COLD: LinearRgba = LinearRgba::rgb(1.6, 0.55, 0.07);
const HOT: LinearRgba = LinearRgba::rgb(9.0, 4.2, 1.2);

pub(super) fn plugin(app: &mut App) {
    app.add_systems(Startup, build_gauntlets).add_systems(
        Update,
        (swell_fists, heat_fists, pulse_fist_light).run_if(in_state(Screen::Gameplay)),
    );
}

#[derive(Resource)]
pub struct GauntletAssets {
    mesh: Handle<Mesh>,
    /// The local fighter's fists. Fury heats this material.
    burning: Handle<StandardMaterial>,
    remote: Handle<StandardMaterial>,
}

#[derive(Component)]
struct Gauntlet {
    owner: Entity,
    is_left: bool,
}

/// Lights the crowd around the fighter and flares with every impact.
#[derive(Component)]
struct FistLight;

pub fn fist_light() -> impl Bundle {
    (
        FistLight,
        PointLight {
            color: Color::srgb(1.0, 0.72, 0.42),
            range: 14.0,
            ..default()
        },
        Transform::from_xyz(0.0, 2.4, 0.0),
    )
}

fn build_gauntlets(
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut commands: Commands,
) -> Result {
    let mesh = Sphere::new(RADIUS)
        .mesh()
        .ico(1)?
        .with_duplicated_vertices()
        .with_computed_flat_normals();
    let mut forge = || {
        materials.add(StandardMaterial {
            base_color: Color::srgb(0.20, 0.09, 0.03),
            emissive: COLD,
            perceptual_roughness: 0.4,
            ..default()
        })
    };
    commands.insert_resource(GauntletAssets {
        mesh: meshes.add(mesh),
        burning: forge(),
        remote: forge(),
    });
    Ok(())
}

/// Recolor the loaded model and put a gauntlet on each hand.
pub fn dress_fighter(
    on: On<WorldInstanceReady>,
    parents: Query<&ChildOf>,
    children: Query<&Children>,
    names: Query<&Name>,
    skins: Query<(&GltfMaterialName, &MeshMaterial3d<StandardMaterial>)>,
    local_players: Query<(), With<Player>>,
    assets: Res<GauntletAssets>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut commands: Commands,
) {
    let Ok(owner) = parents.get(on.entity).map(ChildOf::parent) else {
        return;
    };
    for entity in children.iter_descendants(on.entity) {
        if let Ok((name, skin)) = skins.get(entity)
            && let Some(mut material) = materials.get_mut(&skin.0)
        {
            material.base_color = if name.0 == "M_Joints" {
                Color::srgb(0.09, 0.08, 0.09)
            } else {
                crate::ui::colors::BONE
            };
        }
        let is_left = match names.get(entity).map(Name::as_str) {
            Ok("DEF-handL") => true,
            Ok("DEF-handR") => false,
            _ => continue,
        };
        let material = if local_players.contains(owner) {
            &assets.burning
        } else {
            &assets.remote
        };
        commands.entity(entity).with_child((
            Gauntlet { owner, is_left },
            Mesh3d(assets.mesh.clone()),
            MeshMaterial3d(material.clone()),
            Transform::from_translation(KNUCKLES),
        ));
    }
}

/// The striking fist balloons into the blow and shrinks back behind it.
fn swell_fists(fighters: Query<&AttackState>, mut gauntlets: Query<(&Gauntlet, &mut Transform)>) {
    for (gauntlet, mut transform) in &mut gauntlets {
        let Ok(state) = fighters.get(gauntlet.owner) else {
            continue;
        };
        let leads = (state.get_attack().presentation.motion.twist < 0.0) == gauntlet.is_left;
        let size = 1.0 + if leads { SWELL * state.thrust() } else { 0.0 };
        if transform.scale.x != size {
            transform.scale = Vec3::splat(size);
        }
    }
}

fn heat_fists(
    stats: Query<&Stats, With<Player>>,
    assets: Res<GauntletAssets>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut previous: Local<Option<i64>>,
) {
    let Ok(stats) = stats.single() else { return };
    let stacks = stats.fury.stacks;
    if previous.replace(stacks) == Some(stacks) {
        return;
    }
    if let Some(mut material) = materials.get_mut(&assets.burning) {
        material.emissive = COLD.mix(&HOT, measure_heat(stacks));
    }
}

fn pulse_fist_light(
    shake: Res<ScreenShake>,
    stats: Query<&Stats, With<Player>>,
    mut light: Query<&mut PointLight, With<FistLight>>,
) {
    let (Ok(stats), Ok(mut light)) = (stats.single(), light.single_mut()) else {
        return;
    };
    let heat = measure_heat(stats.fury.stacks);
    // A stronger flare bleaches the fighter under it.
    light.intensity = 450_000.0 + 250_000.0 * heat + 1_400_000.0 * shake.energy();
}

/// Fury from 0 to 1. A full bar is ready to Slam.
fn measure_heat(stacks: i64) -> f32 {
    (stacks as f32 / game_core::combat::SLAM_FURY as f32).min(1.0)
}
