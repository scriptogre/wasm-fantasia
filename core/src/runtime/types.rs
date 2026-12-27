use rune::Any;

#[derive(Any, Debug, Clone, Default)]
pub struct Combatant {
    #[rune(get, set)]
    pub id: u64,
    #[rune(get, set)]
    pub pos_x: f32,
    #[rune(get, set)]
    pub pos_y: f32,
    #[rune(get, set)]
    pub pos_z: f32,
    #[rune(get, set)]
    pub dir_x: f32,
    #[rune(get, set)]
    pub dir_z: f32,
    #[rune(get, set)]
    pub health: f32,
    #[rune(get, set)]
    pub max_health: f32,
    #[rune(get, set)]
    pub attack_damage: f32,
    #[rune(get, set)]
    pub crit_chance: f32,
    #[rune(get, set)]
    pub crit_multiplier: f32,
    #[rune(get, set)]
    pub knockback_force: f32,
    #[rune(get, set)]
    pub attack_range: f32,
    #[rune(get, set)]
    pub attack_arc: f32,
    #[rune(get, set)]
    pub attack_speed: f32,
    #[rune(get, set)]
    pub fury_stacks: i64,
    #[rune(get, set)]
    pub attack_speed_bonus: f32,
    #[rune(get, set)]
    pub cooldown_ready: bool,
    #[rune(get, set)]
    pub speed: f32,
}

impl Combatant {
    pub fn can_reach(&self, x: f32, y: f32, z: f32) -> bool {
        use glam::Vec2;
        let offset = Vec2::new(x - self.pos_x, z - self.pos_z);
        (y - self.pos_y).abs() <= crate::combat::defaults::ATTACK_VERTICAL_REACH
            && offset.length_squared() <= self.attack_range.powi(2)
            && (self.attack_arc == 360.0
                || crate::combat::cone_hit_check(
                    Vec2::new(self.pos_x, self.pos_z),
                    Vec2::new(self.dir_x, self.dir_z).normalize_or_zero(),
                    Vec2::new(x, z),
                    self.attack_range,
                    (self.attack_arc.to_radians() / 2.0).cos(),
                ))
    }
}

#[derive(Any, Debug, Clone, Default)]
#[rune(constructor)]
pub struct Hit {
    #[rune(get, set)]
    pub damage: f32,
    #[rune(get, set)]
    pub knockback: f32,
    #[rune(get, set)]
    pub is_crit: bool,
}
