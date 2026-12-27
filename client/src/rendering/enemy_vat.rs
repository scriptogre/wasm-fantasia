use bevy::camera::visibility::VisibilityRange;
use bevy::gltf::GltfMesh;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::material::OpaqueRendererMethod;
use bevy::mesh::Indices;
use bevy::pbr::ExtendedMaterial;
use bevy::prelude::*;
use bevy::render::storage::ShaderBuffer;
use bevy_open_vat::prelude::*;
use bevy_open_vat::{data::VatInstanceData, material::VatStandardMaterial};

use crate::asset_loading::Models;
use crate::models::combat::{Enemy, EnemyBehavior, EnemyType};

use super::glow::Looks;
use super::mesh_simplify::simplify_indices;

/// Visual offset baked into the mesh child entity's transform.
const MESH_OFFSET: Vec3 = Vec3::new(0.0, -0.85, 0.0);
const MESH_SCALE: f32 = 1.25;

/// VisibilityRange boundaries for LOD tiers.
/// LOD0 (full detail): 0–30m, LOD1 (simplified): 30–155m.
/// Hard cuts (equal start..end) avoid rendering both simultaneously.
const LOD_BOUNDARY: f32 = 30.0;
const LOD1_END: f32 = 155.0;

/// VisibilityRange per LOD tier. Index must match `VatEnemyState::meshes`.
const LOD_VISIBILITY_RANGES: &[VisibilityRange] = &[
    // LOD0: full mesh, 0–30m
    VisibilityRange {
        start_margin: 0.0..0.0,
        end_margin: LOD_BOUNDARY..LOD_BOUNDARY,
        use_aabb: false,
    },
    // LOD1: simplified mesh, 30–155m
    VisibilityRange {
        start_margin: LOD_BOUNDARY..LOD_BOUNDARY,
        end_margin: LOD1_END..LOD1_END,
        use_aabb: false,
    },
];

/// A visible enemy mesh and its rest pose. Recoil bends the mesh away from it.
#[derive(Component)]
pub(crate) struct EnemyMesh(pub Transform);

/// A soft disc on the floor. It is far cheaper than casting a real shadow.
#[derive(Component)]
pub(crate) struct ContactShadow;

#[derive(Resource)]
pub(crate) struct VatEnemyState {
    material: Handle<StandardMaterial>,
    pub flash_material: Handle<VatStandardMaterial>,
    meshes: [Handle<Mesh>; 2],
    clips: std::collections::HashMap<String, Handle<VatAnimationClip>>,
}

pub(crate) fn initialize_vat_enemy_resources(
    models: Res<Models>,
    remaps: Res<Assets<RemapInfo>>,
    gltfs: Res<Assets<Gltf>>,
    gltf_meshes: Res<Assets<GltfMesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut vat_materials: ResMut<Assets<VatStandardMaterial>>,
    mut buffers: ResMut<Assets<ShaderBuffer>>,
    mut meshes: ResMut<Assets<Mesh>>,
    assets: Res<AssetServer>,
    mut commands: Commands,
) {
    let Some(remap) = remaps.get(&models.enemy_remap_info) else {
        return;
    };
    let Some(gltf) = gltfs.get(&models.enemy_scene) else {
        return;
    };
    let Some(mesh) = gltf_meshes.get(&gltf.meshes[0]) else {
        return;
    };
    let full = mesh.primitives[0].mesh.clone();
    let simplified = generate_lod_mesh(&full, &mut meshes);
    let path = models.enemy_remap_info.path().expect("loaded from a file");
    let clips = remap
        .animations
        .keys()
        .map(|name| {
            (
                name.clone(),
                assets.load(path.clone().with_label(name.clone())),
            )
        })
        .collect();
    let material = materials.add(StandardMaterial {
        base_color: Color::srgb(0.76, 0.05, 0.09),
        // A faint inner glow keeps silhouettes readable in shade.
        emissive: LinearRgba::rgb(0.055, 0.002, 0.005),
        perceptual_roughness: 0.38,
        opaque_render_method: OpaqueRendererMethod::Forward,
        ..default()
    });
    let flash_material = vat_materials.add(ExtendedMaterial {
        base: StandardMaterial {
            // Molten orange. Only the fighter is pale.
            base_color: Color::srgb(1.0, 0.42, 0.12),
            opaque_render_method: OpaqueRendererMethod::Forward,
            emissive: LinearRgba::rgb(2.4, 0.70, 0.08),
            ..default()
        },
        extension: OpenVatExtension {
            vat_texture: models.enemy_vat_texture.clone(),
            min_pos: remap.os_remap.min.into(),
            frame_count: remap.os_remap.frames,
            max_pos: remap.os_remap.max.into(),
            instance: buffers.add(ShaderBuffer::from(vec![VatInstanceData::default()])),
        },
    });
    commands.insert_resource(VatEnemyState {
        material,
        flash_material,
        meshes: [full, simplified],
        clips,
    });
}

/// Generates a simplified LOD mesh via edge-collapse simplification (pure Rust).
/// Keeps the full vertex buffer (preserving VAT UV mappings) but reduces
/// index count to ~25% by collapsing shortest edges first.
fn generate_lod_mesh(source_handle: &Handle<Mesh>, meshes: &mut Assets<Mesh>) -> Handle<Mesh> {
    let source = meshes
        .get(source_handle)
        .expect("LOD source mesh must exist");

    let positions: &[[f32; 3]] = source
        .attribute(Mesh::ATTRIBUTE_POSITION)
        .and_then(|attr| match attr {
            bevy::mesh::VertexAttributeValues::Float32x3(v) => Some(v.as_slice()),
            _ => None,
        })
        .expect("mesh must have Float32x3 positions");

    let indices: Vec<u32> = match source.indices().expect("mesh must have indices") {
        Indices::U16(idx) => idx.iter().map(|&i| i as u32).collect(),
        Indices::U32(idx) => idx.clone(),
    };

    let target_count = indices.len() / 4; // 25% of original
    let simplified = simplify_indices(positions, &indices, target_count);

    info!(
        "LOD1 mesh: {} → {} indices ({:.0}% reduction, {} verts preserved)",
        indices.len(),
        simplified.len(),
        (1.0 - simplified.len() as f32 / indices.len() as f32) * 100.0,
        positions.len(),
    );

    let mut lod_mesh = source.clone();
    lod_mesh.insert_indices(Indices::U32(simplified));
    meshes.add(lod_mesh)
}

/// One animator drives both levels of detail.
pub(crate) fn attach_enemy_meshes(
    mut commands: Commands,
    state: Res<VatEnemyState>,
    models: Res<Models>,
    looks: Res<Looks>,
    enemies: Query<(Entity, &EnemyBehavior, &EnemyType), (With<Enemy>, Without<VatAnimator>)>,
) {
    for (entity, behavior, kind) in &enemies {
        let transform = Transform::from_translation(MESH_OFFSET)
            .with_scale(Vec3::splat(MESH_SCALE * kind.scale()))
            .with_rotation(Quat::from_rotation_y(std::f32::consts::PI));
        let animator = VatAnimator::new(
            models.enemy_remap_info.clone(),
            models.enemy_vat_texture.clone(),
            state.clips[behavior.clip_name()].clone(),
        );
        commands
            .entity(entity)
            .remove::<(Mesh3d, MeshMaterial3d<StandardMaterial>)>()
            .insert((animator, InheritedVisibility::default()))
            .with_children(|parent| {
                parent.spawn((
                    ContactShadow,
                    looks.shadow.clone(),
                    Transform::from_scale(Vec3::ZERO),
                ));
                for (mesh, range) in state.meshes.iter().zip(LOD_VISIBILITY_RANGES) {
                    parent.spawn((
                        EnemyMesh(transform),
                        transform,
                        Mesh3d(mesh.clone()),
                        MeshMaterial3d(state.material.clone()),
                        range.clone(),
                        NotShadowCaster,
                        NotShadowReceiver,
                    ));
                }
            });
    }
}

pub(crate) fn animate_enemies(
    mut enemies: Query<(&EnemyBehavior, &mut VatAnimator), Changed<EnemyBehavior>>,
    state: Res<VatEnemyState>,
    time: Res<Time>,
) {
    for (behavior, mut animator) in &mut enemies {
        let clip = &state.clips[behavior.clip_name()];
        if animator.current_clip() != clip {
            animator.play(clip.clone(), &time);
        }
    }
}
