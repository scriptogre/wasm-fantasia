//! Short-lived combat effects. One material draws them all, and the shader
//! moves the shards, so a whole burst costs one entity.

use std::f32::consts::{PI, TAU};
use std::ops::Range;

use bevy::{
    asset::{load_internal_asset, uuid_handle},
    mesh::{Indices, MeshTag, MeshVertexBufferLayoutRef, PrimitiveTopology},
    pbr::{MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    render::render_resource::{
        AsBindGroup, RenderPipelineDescriptor, SpecializedMeshPipelineError,
    },
    shader::ShaderRef,
};
use rand::Rng;

use crate::models::InRun;

const SHADER: Handle<Shader> = uuid_handle!("8f0e2c52-6d0b-4c53-9a53-2f6f8f1f7a10");

pub fn plugin(app: &mut App) {
    load_internal_asset!(
        app,
        SHADER,
        "../../assets/shaders/glow.wesl",
        Shader::from_wesl
    );
    app.add_plugins(MaterialPlugin::<GlowMaterial>::default())
        .add_systems(Startup, build_looks)
        .add_systems(Update, tick_glows);
}

/// These match the constants in `glow.wesl`.
#[derive(Clone, Copy)]
#[repr(u32)]
enum Shape {
    Slash,
    Ring,
    Star,
    Shards,
    Shadow,
}

#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct GlowMaterial {
    #[uniform(0)]
    color: LinearRgba,
    #[uniform(0)]
    shape: u32,
}

impl Material for GlowMaterial {
    fn vertex_shader() -> ShaderRef {
        SHADER.into()
    }

    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }

    /// Zero alpha adds light and zero color casts shade, so one mode does both.
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Premultiplied
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }

    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        _key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

/// A shared mesh and tint.
#[derive(Bundle, Clone)]
pub struct Look {
    mesh: Mesh3d,
    material: MeshMaterial3d<GlowMaterial>,
}

impl Look {
    /// Spawn this look at `place`, growing `from` one scale `to` another.
    pub fn grow(
        &self,
        duration: f32,
        from: Vec3,
        to: Vec3,
        place: Transform,
    ) -> (DespawnOnExit<InRun>, Self, Glow, Transform) {
        let glow = Glow {
            age: 0.0,
            duration,
            from,
            to,
        };
        (
            DespawnOnExit(InRun),
            self.clone(),
            glow,
            place.with_scale(from),
        )
    }

    /// Spawn this look at one size.
    pub fn burst(
        &self,
        duration: f32,
        size: f32,
        place: Transform,
    ) -> (DespawnOnExit<InRun>, Self, Glow, Transform) {
        self.grow(duration, Vec3::splat(size), Vec3::splat(size), place)
    }
}

/// Flat looks lie in the XZ plane with a radius or length of 1.
#[derive(Resource)]
pub struct Looks {
    /// A crescent across the front.
    pub slash: Look,
    /// A spear of force along -Z.
    pub lance: Look,
    pub ring: Look,
    /// An upright, flared cylinder.
    pub wall: Look,
    pub dust_ring: Look,
    /// A spiked flash facing +Z.
    pub star: Look,
    /// Splinters thrown along -Z.
    pub chips: Look,
    /// A whole body breaking apart.
    pub shatter: Look,
    pub sparks: Look,
    pub dust: Look,
    pub shadow: Look,
}

#[derive(Component)]
#[component(storage = "SparseSet")]
#[require(MeshTag)]
pub struct Glow {
    age: f32,
    duration: f32,
    from: Vec3,
    to: Vec3,
}

/// Virtual time drives this, so effects hang in the air during hit stop.
fn tick_glows(
    time: Res<Time>,
    mut glows: Query<(Entity, &mut Glow, &mut Transform, &mut MeshTag)>,
    mut commands: Commands,
) {
    for (entity, mut glow, mut transform, mut tag) in &mut glows {
        glow.age += time.delta_secs();
        let progress = glow.age / glow.duration;
        if progress >= 1.0 {
            commands.entity(entity).despawn();
            continue;
        }
        let eased = 1.0 - (1.0 - progress).powi(3);
        transform.scale = glow.from.lerp(glow.to, eased);
        tag.value = (progress * 65535.0) as u32;
    }
}

fn build_looks(
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<GlowMaterial>>,
    mut commands: Commands,
) {
    let mut paint = |mesh: &Handle<Mesh>, shape: Shape, color: LinearRgba| Look {
        mesh: Mesh3d(mesh.clone()),
        material: MeshMaterial3d(materials.add(GlowMaterial {
            color,
            shape: shape as u32,
        })),
    };
    let amber = LinearRgba::rgb(1.0, 0.42, 0.06);
    let ember = LinearRgba::rgb(1.0, 0.16, 0.03);
    let blood = LinearRgba::rgb(1.0, 0.03, 0.05);
    let dust = LinearRgba::rgb(0.16, 0.17, 0.24);

    let crescent = meshes.add(build_sheet(40, 1, |u, v| {
        let angle = (u - 0.5) * 200_f32.to_radians();
        let thickness = 0.6 * (u * PI).sin().max(0.0).sqrt();
        let radius = 1.0 - thickness * (1.0 - v);
        let place = Vec3::new(angle.sin() * radius, 0.0, -angle.cos() * radius);
        (place, Vec2::new(u, v))
    }));
    let lance = meshes.add(build_sheet(12, 2, |u, v| {
        let width = 0.12 + 0.88 * (u.powf(1.6) * PI).sin().max(0.0);
        let place = Vec3::new((v - 0.5) * width, 0.0, -u);
        (place, Vec2::new(u, 1.0 - (2.0 * v - 1.0).abs()))
    }));
    let ring = meshes.add(build_sheet(56, 1, |u, v| {
        let (sin, cos) = (u * TAU).sin_cos();
        let radius = 0.55 + 0.45 * v;
        (Vec3::new(sin, 0.0, cos) * radius, Vec2::new(u, v))
    }));
    let wall = meshes.add(build_sheet(56, 1, |u, v| {
        let (sin, cos) = (u * TAU).sin_cos();
        let radius = 1.0 + 0.2 * v;
        let place = Vec3::new(sin * radius, v, cos * radius);
        (place, Vec2::new(u, 1.0 - v))
    }));
    let star = meshes.add(build_sheet(1, 1, |u, v| {
        (
            Vec3::new(u * 2.0 - 1.0, v * 2.0 - 1.0, 0.0),
            Vec2::new(u, v),
        )
    }));
    let disc = meshes.add(build_sheet(1, 1, |u, v| {
        (
            Vec3::new(u * 2.0 - 1.0, 0.0, v * 2.0 - 1.0),
            Vec2::new(u, v),
        )
    }));
    let chips = meshes.add(build_shards(9, 0.05..0.11, |rng| {
        Vec3::new(
            rng.random_range(-1.2..1.2),
            rng.random_range(0.4..2.6),
            rng.random_range(-3.4..-0.8),
        )
    }));
    let shatter = meshes.add(build_shards(30, 0.08..0.24, |rng| {
        let (sin, cos) = rng.random_range(0.0..TAU).sin_cos();
        let speed = rng.random_range(0.5..2.6);
        Vec3::new(sin * speed, rng.random_range(0.8..3.4), cos * speed)
    }));
    let sparks = meshes.add(build_shards(36, 0.05..0.12, |rng| {
        let (sin, cos) = rng.random_range(0.0..TAU).sin_cos();
        let speed = rng.random_range(3.0..6.5);
        Vec3::new(sin * speed, rng.random_range(0.6..3.2), cos * speed)
    }));

    commands.insert_resource(Looks {
        slash: paint(&crescent, Shape::Slash, amber),
        lance: paint(&lance, Shape::Slash, ember),
        ring: paint(&ring, Shape::Ring, amber),
        wall: paint(&wall, Shape::Ring, ember),
        dust_ring: paint(&ring, Shape::Ring, dust),
        star: paint(&star, Shape::Star, amber),
        chips: paint(&chips, Shape::Shards, blood),
        shatter: paint(&shatter, Shape::Shards, blood),
        sparks: paint(&sparks, Shape::Shards, amber),
        dust: paint(&chips, Shape::Shards, dust),
        shadow: paint(&disc, Shape::Shadow, LinearRgba::BLACK),
    });
}

/// Bend a grid of quads into shape. `place` maps grid coordinates to a point
/// and its uv.
fn build_sheet(rows: u32, columns: u32, place: impl Fn(f32, f32) -> (Vec3, Vec2)) -> Mesh {
    let mut positions = Vec::new();
    let mut uvs = Vec::new();
    for row in 0..=rows {
        for column in 0..=columns {
            let (position, uv) = place(row as f32 / rows as f32, column as f32 / columns as f32);
            positions.push(position.to_array());
            uvs.push(uv.to_array());
        }
    }
    let mut indices = Vec::new();
    for row in 0..rows {
        for column in 0..columns {
            let a = row * (columns + 1) + column;
            let b = a + columns + 1;
            indices.extend([a, a + 1, b, b, a + 1, b + 1]);
        }
    }
    let normals = vec![[0.0, 1.0, 0.0]; positions.len()];
    build_mesh(positions, normals, uvs, indices)
}

/// Tetrahedra packed in one mesh. The shader reads each launch velocity from
/// the normal and a random seed from uv.x.
fn build_shards(
    count: u32,
    size: Range<f32>,
    launch: impl Fn(&mut rand::rngs::ThreadRng) -> Vec3,
) -> Mesh {
    const CORNERS: [Vec3; 4] = [
        Vec3::new(0.0, 1.6, 0.0),
        Vec3::new(-0.8, -0.6, 0.5),
        Vec3::new(0.8, -0.6, 0.5),
        Vec3::new(0.0, -0.6, -0.9),
    ];
    let mut rng = rand::rng();
    let mut positions = Vec::new();
    let mut normals = Vec::new();
    let mut uvs = Vec::new();
    let mut indices = Vec::new();
    for shard in 0..count {
        let velocity = launch(&mut rng);
        let size = rng.random_range(size.clone());
        let seed = rng.random_range(0.0..1.0);
        for (corner, point) in CORNERS.into_iter().enumerate() {
            positions.push((point * size).to_array());
            normals.push(velocity.to_array());
            uvs.push([seed, corner as f32 / 3.0]);
        }
        let first = shard * 4;
        indices.extend([0, 1, 2, 0, 2, 3, 0, 3, 1, 1, 3, 2].map(|corner| first + corner));
    }
    build_mesh(positions, normals, uvs, indices)
}

fn build_mesh(
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    indices: Vec<u32>,
) -> Mesh {
    Mesh::new(PrimitiveTopology::TriangleList, default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
        .with_inserted_indices(Indices::U32(indices))
}
