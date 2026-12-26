//! F10 records Bevy's per-pass GPU timings for ten seconds.
use bevy::{
    diagnostic::DiagnosticsStore, input::common_conditions::input_just_pressed, prelude::*,
    render::diagnostic::RenderDiagnosticsPlugin,
};
use std::collections::BTreeMap;

pub fn plugin(app: &mut App) {
    app.add_plugins(RenderDiagnosticsPlugin)
        .add_systems(Update, toggle.run_if(input_just_pressed(KeyCode::F10)))
        .add_systems(Update, record.run_if(resource_exists::<Recording>));
}

#[derive(Resource)]
struct Recording {
    timer: Timer,
    label: Entity,
    samples: BTreeMap<String, Vec<f64>>,
}

fn toggle(mut commands: Commands, recording: Option<Res<Recording>>) {
    if let Some(recording) = recording {
        commands.entity(recording.label).despawn();
        commands.remove_resource::<Recording>();
        return;
    }
    let label = commands
        .spawn((
            Text::new("GPU pass profile 10 s"),
            Node {
                position_type: PositionType::Absolute,
                top: px(16),
                right: px(16),
                ..default()
            },
        ))
        .id();
    commands.insert_resource(Recording {
        timer: Timer::from_seconds(10.0, TimerMode::Once),
        label,
        samples: default(),
    });
}

fn record(
    mut commands: Commands,
    time: Res<Time<Real>>,
    diagnostics: Res<DiagnosticsStore>,
    mut recording: ResMut<Recording>,
    mut text: Query<&mut Text>,
) {
    for metric in diagnostics.iter() {
        let Some(pass) = metric.path().as_str().strip_suffix("/elapsed_gpu") else {
            continue;
        };
        let Some(sample) = metric.measurement() else {
            continue;
        };
        // Bevy retains the last measurement when a pass skips a frame.
        if time.last_update().is_some_and(|start| sample.time >= start) {
            recording
                .samples
                .entry(pass.into())
                .or_default()
                .push(sample.value);
        }
    }

    recording.timer.tick(time.delta());
    if !recording.timer.is_finished() {
        if let Ok(mut label) = text.get_mut(recording.label) {
            **label = format!(
                "GPU pass profile {:.0} s",
                recording.timer.remaining_secs().ceil()
            );
        }
        return;
    }

    commands.entity(recording.label).despawn();
    commands.remove_resource::<Recording>();
    if recording.samples.is_empty() {
        warn!("No GPU timestamps available on this device");
    }
    for (pass, samples) in &mut recording.samples {
        samples.sort_unstable_by(f64::total_cmp);
        let n = samples.len();
        let avg = samples.iter().sum::<f64>() / n as f64;
        info!(
            "{pass}: mean {avg:.2} ms, p50 {:.2} ms, p95 {:.2} ms ({n} samples)",
            samples[n / 2],
            samples[n * 95 / 100]
        );
    }
}
