use super::*;

/// Range for showing target indicator and soft targeting
pub const INDICATOR_RANGE: f32 = 8.0;

pub fn plugin(app: &mut App) {
    app.add_systems(
        Update,
        update_target_indicator.run_if(in_state(Screen::Gameplay)),
    );
}

#[derive(Component)]
struct TargetIndicator;

fn update_target_indicator(
    mut player: Query<(&mut Transform, &AttackState), (With<Player>, Without<Enemy>)>,
    enemies: Query<&Transform, With<Enemy>>,
    mut indicator: Query<
        (Entity, &mut Transform),
        (With<TargetIndicator>, Without<Enemy>, Without<Player>),
    >,
    time: Res<Time>,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let Ok((mut player_tf, attack)) = player.single_mut() else {
        return;
    };
    let forward = player_tf.forward().xz().normalize_or_zero();
    let best_target = enemies
        .iter()
        .filter_map(|tf| {
            let delta = (tf.translation - player_tf.translation).xz();
            let distance = delta.length();
            let direction = delta.try_normalize()?;
            let dot = forward.dot(direction);
            (distance <= INDICATOR_RANGE && dot > 0.0).then_some((
                tf.translation,
                direction,
                distance - dot * 2.0,
            ))
        })
        .min_by(|a, b| a.2.total_cmp(&b.2));

    match best_target {
        Some((target_pos, direction, _)) => {
            if attack.in_windup()
                && (target_pos - player_tf.translation).xz().length()
                    <= game_core::combat::defaults::ATTACK_RANGE
            {
                let aim = Quat::from_rotation_y((-direction.x).atan2(-direction.y));
                player_tf.rotation = player_tf
                    .rotation
                    .slerp(aim, (time.delta_secs() * 4.0).min(1.0));
            }
            let ground_pos = Vec3::new(target_pos.x, 0.02, target_pos.z);

            if let Ok((_, mut tf)) = indicator.single_mut() {
                // Update existing indicator
                tf.translation = ground_pos;
                tf.rotate_y(time.delta_secs() * 2.0);
            } else {
                // Spawn indicator
                let mesh = meshes.add(Annulus::new(0.6, 0.7));
                let material = materials.add(StandardMaterial {
                    base_color: crate::ui::colors::AMBER.with_alpha(0.6),
                    emissive: LinearRgba::new(1.5, 1.0, 0.3, 1.0),
                    alpha_mode: AlphaMode::Blend,
                    unlit: true,
                    double_sided: true,
                    cull_mode: None,
                    ..default()
                });

                commands.spawn((
                    TargetIndicator,
                    Mesh3d(mesh),
                    MeshMaterial3d(material),
                    Transform::from_translation(ground_pos)
                        .with_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)),
                ));
            }
        }
        None => {
            // No valid target, despawn indicator
            for (entity, _) in indicator.iter() {
                commands.entity(entity).despawn();
            }
        }
    }
}
