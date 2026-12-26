use super::*;
use crate::player::ControlScheme;
use bevy_tnua::prelude::TnuaController;
use game_core::combat::defaults::LUNGE_RANGE;

/// Enemies this close stay targetable even when the stick points away.
const TOUCHING_RANGE: f32 = 2.0;

pub fn plugin(app: &mut App) {
    app.add_systems(
        Update,
        update_target_indicator.run_if(in_state(Screen::Gameplay)),
    );
}

/// Nearest enemy wins. The stick breaks ties and lets the player leave a crowd.
pub fn pick_target(
    origin: Vec3,
    facing: Vec3,
    stick: Vec3,
    enemies: impl Iterator<Item = (Entity, Vec3)>,
) -> Option<Entity> {
    let stick = stick.xz();
    let steering = stick.length_squared() > 0.04;
    let wish = (if steering { stick } else { facing.xz() }).normalize_or_zero();
    enemies
        .filter_map(|(entity, position)| {
            let delta = (position - origin).xz();
            let distance = delta.length();
            let alignment = wish.dot(delta.normalize_or_zero());
            let wanted = !steering || alignment > 0.0 || distance <= TOUCHING_RANGE;
            (distance <= LUNGE_RANGE && wanted).then_some((entity, distance - alignment * 2.0))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(entity, _)| entity)
}

#[derive(Component)]
struct TargetIndicator;

fn update_target_indicator(
    player: Query<(&Transform, &AttackState, &TnuaController<ControlScheme>), With<Player>>,
    enemies: Query<(Entity, &Transform), LiveEnemy>,
    mut indicator: Query<
        (Entity, &mut Transform),
        (With<TargetIndicator>, Without<Enemy>, Without<Player>),
    >,
    time: Res<Time>,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let Ok((player_tf, attack, controller)) = player.single() else {
        return;
    };
    let target = if attack.in_windup() {
        attack.target
    } else {
        pick_target(
            player_tf.translation,
            player_tf.forward().as_vec3(),
            controller.basis.desired_motion,
            enemies.iter().map(|(entity, tf)| (entity, tf.translation)),
        )
    };
    let Some((_, target_tf)) = target.and_then(|entity| enemies.get(entity).ok()) else {
        for (entity, _) in &indicator {
            commands.entity(entity).despawn();
        }
        return;
    };
    let ground_pos = target_tf.translation.with_y(0.02);

    if let Ok((_, mut tf)) = indicator.single_mut() {
        tf.translation = ground_pos;
        tf.rotate_y(time.delta_secs() * 2.0);
    } else {
        commands.spawn((
            DespawnOnExit(InRun),
            TargetIndicator,
            Mesh3d(meshes.add(Annulus::new(0.6, 0.72))),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color: crate::ui::colors::AMBER.with_alpha(0.7),
                emissive: LinearRgba::new(1.5, 1.0, 0.3, 1.0),
                alpha_mode: AlphaMode::Blend,
                unlit: true,
                double_sided: true,
                cull_mode: None,
                ..default()
            })),
            Transform::from_translation(ground_pos)
                .with_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)),
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn target_nearest_unless_the_stick_points_away() {
        let mut world = World::new();
        let (front, behind, far) = (
            world.spawn_empty().id(),
            world.spawn_empty().id(),
            world.spawn_empty().id(),
        );
        let enemies = [
            (front, Vec3::NEG_Z * 5.5),
            (behind, Vec3::Z * 3.0),
            (far, Vec3::NEG_Z * (LUNGE_RANGE + 1.0)),
        ];
        let pick = |stick, list: &[(Entity, Vec3)]| {
            pick_target(Vec3::ZERO, Vec3::NEG_Z, stick, list.iter().copied())
        };
        assert_eq!(pick(Vec3::ZERO, &enemies[1..]), Some(behind));
        assert_eq!(pick(Vec3::NEG_Z, &enemies), Some(front));
        assert_eq!(pick(Vec3::NEG_Z, &enemies[1..]), None);
        assert_eq!(pick(Vec3::NEG_Z, &[(behind, Vec3::Z)]), Some(behind));
    }
}
