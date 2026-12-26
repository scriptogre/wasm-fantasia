use crate::*;
use bevy::asset::Asset;
use bevy::gltf::{GltfLoaderSettings, convert_coordinates::GltfConvertCoordinates};
use bevy_open_vat::prelude::RemapInfo;
use bevy_seedling::sample::AudioSample;
use rand::seq::SliceRandom;

use bevy_common_assets::ron::RonAssetPlugin;
mod tracking;
pub use tracking::*;

pub fn plugin(app: &mut App) {
    // start asset loading
    app.add_plugins(tracking::plugin)
        .add_plugins(RonAssetPlugin::<Config>::new(&["ron"]))
        .load_resource_from_path::<Config>("config.ron")
        .load_resource::<Models>()
        .load_resource::<AudioSources>();
}

#[derive(Asset, Clone, Reflect, Resource)]
#[reflect(Resource)]
pub struct Models {
    #[dependency]
    pub player: Handle<Gltf>,
    #[dependency]
    pub scene: Handle<Gltf>,
    #[dependency]
    pub enemy_scene: Handle<Gltf>,
    #[dependency]
    pub enemy_vat_texture: Handle<Image>,
    #[dependency]
    pub enemy_remap_info: Handle<RemapInfo>,
}

const PLAYER_MODEL: &str = "models/player.glb";

impl FromWorld for Models {
    fn from_world(world: &mut World) -> Self {
        let assets = world.resource::<AssetServer>();
        Self {
            player: assets
                .load_builder()
                .with_settings(|s: &mut GltfLoaderSettings| {
                    s.convert_coordinates = Some(GltfConvertCoordinates {
                        rotate_scene_entity: true,
                        rotate_meshes: false,
                    });
                })
                .load(PLAYER_MODEL),
            scene: assets.load("models/scene.glb"),
            enemy_scene: assets.load("models/zombie_vat/zombie.glb"),
            enemy_vat_texture: assets.load("models/zombie_vat/zombie_vat.exr"),
            enemy_remap_info: assets.load("models/zombie_vat/zombie-remap_info.json"),
        }
    }
}

#[derive(Clone, Reflect, bevy::asset::VisitAssetDependencies)]
pub struct Footsteps {
    #[dependency]
    clips: Vec<Handle<AudioSample>>,
    next: usize,
}

impl Footsteps {
    pub fn pick(&mut self, rng: &mut impl rand::Rng) -> &Handle<AudioSample> {
        if self.next == 0 {
            self.clips.shuffle(rng);
        }
        let clip = &self.clips[self.next];
        self.next = (self.next + 1) % self.clips.len();
        clip
    }
}

#[derive(Asset, Clone, Reflect, Resource)]
#[reflect(Resource)]
pub struct AudioSources {
    // SFX
    #[dependency]
    pub hover: Handle<AudioSample>,
    #[dependency]
    pub press: Handle<AudioSample>,
    #[dependency]
    pub steps: Footsteps,
    #[dependency]
    pub jog_steps: Footsteps,
    #[dependency]
    pub sprint_steps: Footsteps,
    #[dependency]
    pub punch: Handle<AudioSample>,
    #[dependency]
    pub music: Handle<AudioSample>,
}

impl AudioSources {
    pub const BTN_HOVER: &'static str = "audio/sfx/btn-hover.ogg";
    pub const BTN_PRESS: &'static str = "audio/sfx/btn-press.ogg";

    pub const STEPS: &[&'static str] = &[
        "audio/sfx/step.ogg",
        "audio/sfx/step1.ogg",
        "audio/sfx/step2.ogg",
        "audio/sfx/step3.ogg",
        "audio/sfx/step4.ogg",
    ];
    pub const JOG_STEPS: &[&'static str] = &[
        "audio/sfx/jog_step1.ogg",
        "audio/sfx/jog_step2.ogg",
        "audio/sfx/jog_step3.ogg",
        "audio/sfx/jog_step4.ogg",
        "audio/sfx/jog_step5.ogg",
    ];
    pub const SPRINT_STEPS: &[&'static str] = &[
        "audio/sfx/sprint_step1.ogg",
        "audio/sfx/sprint_step2.ogg",
        "audio/sfx/sprint_step3.ogg",
        "audio/sfx/sprint_step4.ogg",
        "audio/sfx/sprint_step5.ogg",
    ];
    pub const PUNCH: &'static str = "audio/sfx/punch.wav";
    pub const GAMEPLAY: &'static str = "audio/music/embrace-the-fight.ogg";
}

impl FromWorld for AudioSources {
    fn from_world(world: &mut World) -> Self {
        let a = world.resource::<AssetServer>();
        let footsteps = |paths: &[&'static str]| Footsteps {
            clips: paths.iter().map(|p| a.load(*p)).collect(),
            next: 0,
        };
        Self {
            steps: footsteps(Self::STEPS),
            jog_steps: footsteps(Self::JOG_STEPS),
            sprint_steps: footsteps(Self::SPRINT_STEPS),
            punch: a.load(Self::PUNCH),
            music: a.load(Self::GAMEPLAY),
            hover: a.load(Self::BTN_HOVER),
            press: a.load(Self::BTN_PRESS),
        }
    }
}
