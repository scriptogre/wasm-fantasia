use bevy::prelude::*;

use crate::combat::Health;
use crate::models::{GameMode, InRun, Player, Screen, combat::Stats};
use crate::networking::ServerEntityMap;
use crate::ui::colors::{ALERT, AMBER, INK, PAPER};
use crate::ui::fonts::SEMIBOLD;
use crate::ui::size::{EDGE, HEALTH_BAR_HEIGHT, HEALTH_BAR_WIDTH};
use crate::player::touch::TouchControls;
use game_core::combat::{KILL_GOAL, SLAM_FURY, can_slam, next_wave};

// ── Components ──────────────────────────────────────────────────────

#[derive(Component)]
struct HudHealthFill;

#[derive(Component)]
struct HudHealthText;

#[derive(Component)]
struct Objective;

#[derive(Component)]
struct Combo;

#[derive(Component)]
struct FuryFill;

/// Below this fraction the bar turns red
const LOW_HEALTH: f32 = 0.3;

/// Keeps light HUD text legible over bright parts of the scene
pub const HUD_SHADOW: TextShadow = TextShadow {
    offset: Vec2::new(0.0, 1.0),
    color: Color::srgba(0.0, 0.0, 0.0, 0.7),
};

// ── Plugin ──────────────────────────────────────────────────────────

pub fn plugin(app: &mut App) {
    app.add_systems(OnEnter(Screen::Gameplay), spawn_hud)
        .add_systems(
            Update,
            (tick_health, tick_combo).run_if(in_state(Screen::Gameplay)),
        );
}

// ── Spawn ───────────────────────────────────────────────────────────

fn spawn_hud(mut commands: Commands, mode: Res<GameMode>) {
    let solo = *mode == GameMode::Singleplayer;
    commands.spawn((
        DespawnOnExit(InRun),
        Name::new("Combat HUD"),
        Node {
            position_type: PositionType::Absolute,
            top: Val::Px(EDGE + if solo { 30.0 } else { 54.0 }),
            left: Val::Px(EDGE),
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(4.0),
            padding: UiRect::axes(Val::Px(12.0), Val::Px(8.0)),
            border_radius: BorderRadius::all(Val::Px(4.0)),
            ..default()
        },
        GlobalZIndex(90),
        BackgroundColor(PAPER.with_alpha(0.82)),
        Pickable::IGNORE,
        children![
            (
                Objective,
                Text::default(),
                TextFont {
                    font: SEMIBOLD.into(),
                    font_size: (17.0).into(),
                    ..default()
                },
                TextColor(INK)
            ),
            (
                Combo,
                Text::default(),
                TextFont::from_font_size(15.0),
                TextColor(INK)
            ),
            (
                Node {
                    width: Val::Px(HEALTH_BAR_WIDTH),
                    height: Val::Px(6.0),
                    ..default()
                },
                BackgroundColor(INK.with_alpha(0.2)),
                children![(
                    FuryFill,
                    Node {
                        width: Val::ZERO,
                        height: Val::Percent(100.0),
                        ..default()
                    },
                    BackgroundColor(AMBER)
                )]
            ),
        ],
    ));
    commands.spawn((
        DespawnOnExit(InRun),
        Name::new("Player HUD"),
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(EDGE),
            top: Val::Px(EDGE),
            align_items: AlignItems::Center,
            column_gap: Val::Px(10.0),
            ..default()
        },
        GlobalZIndex(90),
        Pickable::IGNORE,
        children![
            (
                Node {
                    width: Val::Px(HEALTH_BAR_WIDTH),
                    height: Val::Px(HEALTH_BAR_HEIGHT),
                    ..default()
                },
                BackgroundColor(INK.with_alpha(0.2)),
                children![(
                    HudHealthFill,
                    Node {
                        width: Val::Percent(100.0),
                        height: Val::Percent(100.0),
                        ..default()
                    },
                    BackgroundColor(INK),
                )],
            ),
            (
                HudHealthText,
                Text::new("100"),
                TextFont {
                    font: SEMIBOLD.into(),
                    weight: bevy::text::FontWeight::SEMIBOLD,
                    font_size: (16.0).into(),
                    ..default()
                },
                TextColor(INK),
                HUD_SHADOW,
            ),
        ],
    ));
}

// ── Tick systems ────────────────────────────────────────────────────

fn tick_health(
    player: Query<Ref<Health>, With<Player>>,
    mut fill: Single<(&mut Node, &mut BackgroundColor), With<HudHealthFill>>,
    mut text: Single<(&mut Text, &mut TextColor), With<HudHealthText>>,
) {
    let Ok(health) = player.single() else { return };
    if !health.is_changed() && !text.0.is_added() {
        return;
    }

    let fraction = health.fraction();
    let color = if fraction < LOW_HEALTH { ALERT } else { INK };
    fill.0.width = Val::Percent(fraction * 100.0);
    fill.1.0 = color;
    text.0.0 = format!("{:.0}", health.current);
    text.1.0 = color;
}

fn tick_combo(
    mode: Res<GameMode>,
    entities: Res<ServerEntityMap>,
    player: Single<(&Stats, &crate::combat::AttackState), With<Player>>,
    mut objective: Single<&mut Text, With<Objective>>,
    mut combo: Single<(&mut Text, &mut TextColor), (With<Combo>, Without<Objective>)>,
    mut fill: Single<&mut Node, With<FuryFill>>,
    touch: Res<TouchControls>,
    mut previous: Local<Option<(u32, i64, bool, bool, bool, game_core::weapons::Weapon)>>,
) {
    let kills = entities.local_kills;
    let stacks = player.0.fury.stacks;
    let ready = *mode == GameMode::Singleplayer && kills == 0 && player.1.attack_count == 0;
    let slam = can_slam(player.0.fury);
    let weapon = player.1.weapon;
    let current = Some((kills, stacks, ready, slam, touch.enabled, weapon));
    if *previous == current && !objective.is_added() {
        return;
    }
    *previous = current;
    fill.width = Val::Percent((100.0 * stacks as f32 / SLAM_FURY as f32).min(100.0));
    objective.0 = if *mode == GameMode::Singleplayer {
        let wave = next_wave(kills).map_or(3, |(wave, _)| wave);
        format!("{weapon:?}   Wave {wave}/3   {kills}/{KILL_GOAL} kills")
    } else {
        format!("{weapon:?}   {kills} kills")
    };
    combo.1.0 = if slam { AMBER } else { INK };
    combo.0.0 = if ready {
        "Hold Attack to start".into()
    } else if slam && touch.enabled {
        "Tap SLAM".into()
    } else if slam {
        "SLAM: press Jump".into()
    } else {
        format!("Fury {} / {SLAM_FURY}", stacks.min(SLAM_FURY))
    };
}
