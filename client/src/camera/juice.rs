use bevy::prelude::*;

use crate::models::{Player, SceneCamera, Screen, Settings};
use crate::player::control::Sprinting;

pub fn plugin(app: &mut App) {
    app.add_systems(Update, dynamic_fov.run_if(in_state(Screen::Gameplay)))
        .add_systems(
            PostUpdate,
            ease_camera_follow
                .after(bevy_third_person_camera::CameraSyncSet)
                .before(bevy::transform::TransformSystems::Propagate)
                .run_if(in_state(Screen::Gameplay)),
        );
}

/// The camera glides after a dash instead of jerking with it.
fn ease_camera_follow(
    time: Res<Time>,
    mut eased: Local<Vec3>,
    player: Query<&Transform, (With<Player>, Without<SceneCamera>)>,
    mut camera: Query<&mut Transform, With<SceneCamera>>,
) {
    let (Ok(player), Ok(mut camera)) = (player.single(), camera.single_mut()) else {
        return;
    };
    if eased.distance(player.translation) > 10.0 {
        *eased = player.translation;
    }
    let follow = 1.0 - (-14.0 * time.delta_secs()).exp();
    *eased = eased.lerp(player.translation, follow);
    camera.translation += *eased - player.translation;
}

fn dynamic_fov(
    time: Res<Time>,
    settings: Res<Settings>,
    player: Query<Has<Sprinting>, With<Player>>,
    mut camera: Query<&mut Projection, With<SceneCamera>>,
) {
    let Ok(mut projection) = camera.single_mut() else {
        return;
    };
    if let Projection::Perspective(perspective) = &mut *projection {
        let sprinting = player.single().unwrap_or(false);
        let target = (settings.fov + if sprinting { 5.0 } else { 0.0 }).to_radians();
        perspective.fov += (target - perspective.fov) * (1.0 - (-10.0 * time.delta_secs()).exp());
    }
}
