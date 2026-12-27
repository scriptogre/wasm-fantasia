use super::{Attack, AttackAnimation, Direction, Targets, Trail};

pub fn get_attack(_sequence: u32) -> Attack {
    Attack {
        ability: "finisher",
        targets: Targets::OneAhead,
        direction: Direction::Forward,
        animation: AttackAnimation::PunchCross,
        trail: Trail::Thrust,
        duration: 0.46,
        clip_contact: 0.55,
        reach: 1.5,
        launch: 4.5,
        heavy: true,
    }
}

#[test]
fn hit_only_the_first_enemy_in_the_lane() {
    use crate::runtime::Combatant;
    let mut source = Combatant {
        attack_range: 6.0,
        dir_z: -1.0,
        ..Default::default()
    };
    let mut enemies = [(0.0, 1.0), (1.5, -1.0), (0.0, -4.0), (0.3, -2.0)]
        .map(|(pos_x, pos_z)| Combatant {
            pos_x,
            pos_z,
            ..Default::default()
        })
        .to_vec();
    get_attack(1).targets.select(&mut source, &mut enemies);
    assert_eq!(enemies.len(), 1);
    assert_eq!(enemies[0].pos_z, -2.0);
}
