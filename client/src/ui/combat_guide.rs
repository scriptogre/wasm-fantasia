use super::*;
use game_core::{
    combat::{AttackArea, ComboStep, SLAM_FURY, defaults},
    fury, weapons,
};

#[derive(Clone, Copy, PartialEq)]
enum Topic {
    Strike(ComboStep),
    Slam,
    Crit,
    Fury,
}

impl Topic {
    fn title(self) -> &'static str {
        match self {
            Self::Strike(step) => step.attack.name,
            Self::Slam => "Slam",
            Self::Crit => "Critical hit",
            Self::Fury => "Fury",
        }
    }

    fn icon(self) -> &'static str {
        match self {
            Self::Strike(step) if step.attack.hit.feedback.heavy => "impact",
            Self::Strike(_) => "melee",
            Self::Slam => "slam",
            Self::Crit => "crit",
            Self::Fury => "fury",
        }
    }

    fn describe(self) -> String {
        match self {
            Self::Strike(step) => {
                let a = step.attack;
                let area = match a.area {
                    AttackArea::Arc { .. } => "in front of you",
                    AttackArea::Circle { .. } => "around you",
                };
                let crash = step.collision.map_or(String::new(), |collision| {
                    format!(
                        " Launched enemies crash into the next rows for {}× damage.",
                        collision.hit.damage_multiplier
                    )
                });
                format!(
                    "Hit enemies {area} for {}× damage and {}× knockback.{crash}",
                    a.hit.damage_multiplier, a.hit.knockback.strength_multiplier
                )
            }
            Self::Slam => format!(
                "At {SLAM_FURY} Fury, Jump becomes Slam. Leap up, crash down and spend all Fury."
            ),
            Self::Crit => format!(
                "Each swing has a {}% chance to multiply damage and knockback by {}.",
                defaults::CRIT_CHANCE * 100.0,
                defaults::CRIT_MULTIPLIER
            ),
            Self::Fury => format!(
                "Each stack adds {}% attack speed. Up to {} stacks. Hits refresh the {:.1}s duration.",
                fury::bonus_percent(1),
                fury::bounded(i64::MAX),
                fury::on_hit(0, false).remaining_micros as f32 / 1_000_000.0
            ),
        }
    }
}

#[derive(Component)]
struct GuideContent;
#[derive(Component)]
struct GuideTooltip;
#[derive(Resource)]
struct SelectedTopic(Topic);
#[derive(Component)]
pub(super) struct InlineTerm;

pub(super) fn plugin(app: &mut App) {
    app.insert_resource(SelectedTopic(Topic::Strike(weapons::COMBO[0])))
        .add_systems(OnEnter(Screen::Combat), |mut commands: Commands| {
            commands.spawn((DespawnOnExit(Screen::Combat), combat_guide()));
        })
        .add_systems(
            Update,
            populate_guide.run_if(
                resource_changed::<SelectedTopic>.or_else(any_match_filter::<Added<GuideContent>>),
            ),
        );
}

pub fn combat_guide() -> impl Bundle {
    (
        GlobalZIndex(200),
        sheet(
            menu_bar("Combat"),
            (
                GuideContent,
                Node {
                    width: Percent(100.0),
                    max_width: Px(1200.0),
                    align_self: AlignSelf::Center,
                    flex_direction: FlexDirection::Column,
                    row_gap: Px(24.0),
                    ..default()
                },
            ),
            "",
        ),
    )
}

fn build_term(topic: Topic, selected: bool, ability: bool) -> impl Bundle {
    let palette = if selected && ability {
        PaletteSet::selected()
    } else if ability {
        PaletteSet::default()
    } else {
        PaletteSet::ghost()
    };
    let mut props = Props::new(topic.title())
        .icon(topic.icon())
        .font(TextFont {
            font: fonts::SEMIBOLD.into(),
            weight: bevy::text::FontWeight::SEMIBOLD,
            font_size: (if ability { 17.0 } else { 16.0 }).into(),
            ..default()
        })
        .palette_set(palette);
    props.node.padding = UiRect::axes(Px(if ability { 16.0 } else { 8.0 }), Px(10.0));
    if ability {
        props.node.width = Percent(100.0);
    }
    btn(
        props,
        move |_: On<Activate>, mut selected: ResMut<SelectedTopic>| {
            selected.0 = topic;
        },
    )
}

fn build_trigger(topic: Topic) -> impl Bundle {
    let (text, help) = match topic {
        Topic::Crit => (
            "Before hit",
            "Runs before damage and knockback are applied.",
        ),
        _ => (
            "On hit",
            "Runs once for each enemy struck, after damage and knockback.",
        ),
    };
    let line = || {
        (
            Node {
                height: Px(1.0),
                flex_grow: 1.0,
                ..default()
            },
            BackgroundColor(colors::LINE),
            Pickable::IGNORE,
        )
    };
    (
        Node {
            align_items: AlignItems::Center,
            min_width: Px(100.0),
            flex_grow: 1.0,
            max_width: Px(260.0),
            ..default()
        },
        children![
            line(),
            (
                Button,
                bevy::input_focus::tab_navigation::TabIndex(0),
                Outline::default(),
                Node {
                    min_height: Px(44.0),
                    width: Px(82.0),
                    flex_shrink: 0.0,
                    justify_content: JustifyContent::Center,
                    padding: UiRect::axes(Px(6.0), Px(6.0)),
                    align_items: AlignItems::Center,
                    ..default()
                },
                children![(
                    Text::new(text),
                    TextFont::from_font_size(13.0),
                    TextColor(colors::INK_SOFT),
                    TextLayout::no_wrap(),
                    Pickable::IGNORE,
                )],
                observe(move |on: On<PointerOver>, mut commands: Commands| {
                    if !matches!(on.pointer.id, bevy::picking::pointer::PointerId::Touch(_)) {
                        show_tooltip(on.entity, help, &mut commands);
                    }
                }),
                observe(
                    move |on: On<Activate>,
                          tips: Query<Entity, With<GuideTooltip>>,
                          mut commands: Commands| {
                        for entity in &tips {
                            commands.entity(entity).despawn();
                        }
                        if tips.is_empty() {
                            show_tooltip(on.entity, help, &mut commands);
                        }
                    }
                ),
                observe(
                    |_: On<PointerOut>,
                     tips: Query<Entity, With<GuideTooltip>>,
                     mut commands: Commands| {
                        for entity in &tips {
                            commands.entity(entity).despawn();
                        }
                    }
                ),
            ),
            line(),
            label(Props::new("›").font_size(16.0).color(colors::INK_SOFT)),
        ],
    )
}

fn show_tooltip(parent: Entity, help: &'static str, commands: &mut Commands) {
    commands.entity(parent).with_children(|parent| {
        parent.spawn((
            GuideTooltip,
            GlobalZIndex(220),
            Node {
                position_type: PositionType::Absolute,
                top: Percent(100.0),
                left: Px(-44.0),
                width: Px(200.0),
                padding: UiRect::all(Px(12.0)),
                border_radius: BorderRadius::all(Px(3.0)),
                ..default()
            },
            BackgroundColor(colors::HOVER),
            Pickable::IGNORE,
            children![label(Props::new(help).font_size(13.0))],
        ));
    });
}

fn build_row(ability: Topic, selected: Topic) -> impl Bundle {
    let row = || Node {
        align_items: AlignItems::Center,
        ..default()
    };
    let branch = |passive| {
        (
            row(),
            children![
                build_trigger(passive),
                (InlineTerm, build_term(passive, false, false))
            ],
        )
    };
    (
        row(),
        children![
            (
                Node {
                    width: Percent(35.0),
                    max_width: Px(360.0),
                    min_width: Px(90.0),
                    ..default()
                },
                children![build_term(ability, ability == selected, true)],
            ),
            (
                Node {
                    flex_grow: 1.0,
                    flex_direction: FlexDirection::Column,
                    row_gap: Px(4.0),
                    ..default()
                },
                children![branch(Topic::Crit), branch(Topic::Fury)],
            ),
        ],
    )
}

fn build_details(topic: Topic) -> impl Bundle {
    let normal = fury::on_hit(0, false).stacks;
    let critical = fury::on_hit(0, true).stacks;
    let gain = format!("Gain {normal} stack on hit, or {critical} on a critical hit.");
    (
        columns(),
        children![
            (
                column(280.0, 550.0),
                children![
                    rule(),
                    (
                        Node {
                            align_items: AlignItems::Center,
                            column_gap: Px(12.0),
                            ..default()
                        },
                        children![
                            spawn_icon(topic.icon(), 28.0),
                            header(Props::new(topic.title()).width(Percent(100.0)), 28.0)
                        ]
                    ),
                    label(Props::new(topic.describe()).font_size(18.0)),
                ]
            ),
            (
                column(280.0, 550.0),
                children![
                    rule(),
                    build_interaction(
                        Topic::Crit,
                        "Multiplies damage and knockback before a hit.".into()
                    ),
                    build_interaction(Topic::Fury, gain),
                ]
            ),
        ],
    )
}

fn populate_guide(
    selected: Res<SelectedTopic>,
    roots: Query<Entity, With<GuideContent>>,
    mut commands: Commands,
) {
    for root in &roots {
        commands
            .entity(root)
            .despawn_children()
            .with_children(|parent| {
                let title = format!("{}  /  Hold Attack to repeat the combo", weapons::NAME);
                parent.spawn(label(
                    Props::new(title).font_size(15.0).color(colors::INK_SOFT),
                ));
                for step in weapons::COMBO {
                    parent.spawn(build_row(Topic::Strike(step), selected.0));
                }
                parent.spawn(build_row(Topic::Slam, selected.0));
                parent.spawn(build_details(selected.0));
            });
    }
}

fn build_interaction(topic: Topic, text: String) -> impl Bundle {
    (
        Node {
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::FlexStart,
            margin: UiRect::top(Px(12.0)),
            ..default()
        },
        children![
            (InlineTerm, build_term(topic, false, false)),
            label(Props::new(text).font_size(16.0).width(Percent(100.0)))
        ],
    )
}
