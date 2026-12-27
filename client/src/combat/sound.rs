use crate::asset_loading::AudioSources;
use crate::combat::HitLanded;
use crate::models::{Session, Settings};
use bevy::prelude::*;
use bevy_seedling::prelude::*;
use rand::Rng;

pub fn plugin(app: &mut App) {
    app.add_observer(punch_sound);
}

fn punch_sound(
    on: On<HitLanded>,
    state: Res<Session>,
    settings: Res<Settings>,
    time: Res<Time>,
    mut last_play: Local<f32>,
    mut cmds: Commands,
    mut sources: ResMut<AudioSources>,
) {
    if state.muted {
        return;
    }

    // Throttle: skip if a hit sound already played this frame (multiple
    // HitLanded events fire per attack when hitting many enemies at once).
    let now = time.elapsed_secs();
    if (now - *last_play).abs() < f32::EPSILON {
        return;
    }
    *last_play = now;

    let mut rng = rand::rng();

    // Volume variation: ±15%
    let Volume::Linear(base_vol) = settings.sfx() else {
        return;
    };
    let vol_variation = rng.random_range(0.85..1.15);
    let volume = Volume::Linear(base_vol * vol_variation);

    let pitch = f64::from(on.feedback.pitch);
    cmds.spawn((
        SamplePlayer::new(sources.punch.clone()).with_volume(volume),
        RandomPitch(pitch * 0.92..pitch * 1.08), // ±8% pitch variation
    ));

    // A second body under heavy hits
    if on.feedback.heavy {
        let thud = sources.sprint_steps.pick(&mut rng);
        cmds.spawn((
            SamplePlayer::new(thud.clone()).with_volume(Volume::Linear(base_vol * 1.6)),
            PlaybackSettings::default().with_speed(pitch),
        ));
    }
}
