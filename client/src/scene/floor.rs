//! The arena floor. The shader ages every ripple, so an impact costs one
//! uniform write and a quiet floor costs none.
use bevy::{
    asset::{load_internal_asset, uuid_handle},
    material::OpaqueRendererMethod,
    pbr::{ExtendedMaterial, MaterialExtension},
    prelude::*,
    render::render_resource::AsBindGroup,
    shader::ShaderRef,
};

const SHADER: Handle<Shader> = uuid_handle!("8f0e2c52-6d0b-4c53-9a53-2f6f8f1f7a11");
/// This matches the array in `floor.wesl`.
const RIPPLES: usize = 16;

pub type FloorMaterial = ExtendedMaterial<StandardMaterial, FloorRipples>;

#[derive(Asset, AsBindGroup, Reflect, Clone, Debug, Default)]
pub struct FloorRipples {
    /// Centre xz, start time and strength.
    #[uniform(100)]
    slots: [Vec4; RIPPLES],
}

impl MaterialExtension for FloorRipples {
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }
}

/// Roll a ring of light outward. A strength of 1 fills the arena.
#[derive(Event)]
pub struct Ripple {
    pub center: Vec3,
    pub strength: f32,
}

#[derive(Resource)]
pub struct Floor {
    pub material: Handle<FloorMaterial>,
    /// The slot the next ripple takes.
    next: usize,
}

pub fn plugin(app: &mut App) {
    load_internal_asset!(
        app,
        SHADER,
        "../../assets/shaders/floor.wesl",
        Shader::from_wesl
    );
    app.add_plugins(MaterialPlugin::<FloorMaterial>::default())
        .add_systems(Startup, build_floor)
        .add_observer(start_ripple);
}

fn build_floor(mut materials: ResMut<Assets<FloorMaterial>>, mut commands: Commands) {
    let material = materials.add(ExtendedMaterial {
        base: StandardMaterial {
            base_color: crate::ui::colors::SLATE,
            // Matte. The rim light faces the camera, so any gloss becomes a glare pool.
            perceptual_roughness: 0.9,
            reflectance: 0.0,
            opaque_render_method: OpaqueRendererMethod::Forward,
            ..default()
        },
        extension: FloorRipples::default(),
    });
    commands.insert_resource(Floor { material, next: 0 });
}

fn start_ripple(
    on: On<Ripple>,
    time: Res<Time>,
    mut floor: ResMut<Floor>,
    mut materials: ResMut<Assets<FloorMaterial>>,
) {
    let Some(mut material) = materials.get_mut(&floor.material) else {
        return;
    };
    let start = time.elapsed_secs_wrapped();
    material.extension.slots[floor.next] =
        Vec4::new(on.center.x, on.center.z, start, on.strength.min(1.0));
    floor.next = (floor.next + 1) % RIPPLES;
}
