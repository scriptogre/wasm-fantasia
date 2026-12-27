use bevy::prelude::*;

use crate::combat::{AttackState, ScreenShake};
use crate::models::{Player, SceneCamera, Screen, Session, Settings};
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

/// Degrees the lens tightens while a heavy strike coils, and kicks out on impact.
const COIL_ZOOM: f32 = 7.0;
const IMPACT_KICK: f32 = 9.0;

fn dynamic_fov(
    time: Res<Time>,
    settings: Res<Settings>,
    session: Res<Session>,
    shake: Res<ScreenShake>,
    player: Query<(Has<Sprinting>, &AttackState), With<Player>>,
    mut eased: Local<Option<f32>>,
    mut camera: Query<&mut Projection, With<SceneCamera>>,
) {
    let (Ok(mut projection), Ok((sprinting, attack))) = (camera.single_mut(), player.single())
    else {
        return;
    };
    let Projection::Perspective(perspective) = &mut *projection else {
        return;
    };
    let coiling = attack.in_windup() && attack.get_attack().feedback.heavy;
    let (coil, kick) = if session.screen_shake {
        (
            if coiling { COIL_ZOOM } else { 0.0 },
            IMPACT_KICK * shake.energy(),
        )
    } else {
        (0.0, 0.0)
    };
    let target = settings.fov + if sprinting { 5.0 } else { 0.0 } - coil;
    let fov = eased.get_or_insert(target);
    *fov += (target - *fov) * (1.0 - (-10.0 * time.delta_secs()).exp());
    perspective.fov = (*fov + kick).to_radians();
}
