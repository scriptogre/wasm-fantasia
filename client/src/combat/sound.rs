//! Combat sound. The punch is a recording. The air, the boom and the breaking
//! bodies are synthesized once at startup.

use std::f32::consts::{PI, TAU};
use std::num::NonZeroU32;

use crate::asset_loading::AudioSources;
use crate::combat::{AttackState, HitLanded, Shattered, SwingStarted};
use crate::models::{Session, Settings};
use bevy::prelude::*;
use bevy_seedling::prelude::*;
use rand::Rng;

const SAMPLE_RATE: NonZeroU32 = NonZeroU32::new(48_000).unwrap();
/// Bodies often break in the same instant. Closer sounds blur into noise.
const SHATTER_GAP: f32 = 0.045;

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, synthesize_sounds)
        .add_observer(whoosh_on_swing)
        .add_observer(punch_sound)
        .add_observer(shatter_sound);
}

#[derive(Resource)]
struct StrikeSounds {
    whoosh: Handle<AudioSample>,
    boom: Handle<AudioSample>,
    shatter: Handle<AudioSample>,
}

fn synthesize_sounds(mut samples: ResMut<Assets<AudioSample>>, mut commands: Commands) {
    // Filtered noise that opens up and closes again.
    let mut air = 0.0;
    let whoosh = render_sound(0.18, |t, noise| {
        let swell = (PI * t / 0.18).sin().powi(2);
        air += (noise - air) * (0.05 + 0.30 * swell);
        air * swell
    });
    // A falling sine under a short crack.
    let mut phase = 0.0;
    let boom = render_sound(0.6, |t, noise| {
        phase += TAU * (46.0 + 150.0 * (-15.0 * t).exp()) / SAMPLE_RATE.get() as f32;
        let body = phase.sin() * (-6.0 * t).exp() * (1.0 - t / 0.6);
        let crack = noise * (-85.0 * t).exp();
        (2.4 * body + 0.8 * crack).tanh()
    });
    // Glass: inharmonic partials that ring out over a burst of noise.
    let shatter = render_sound(0.35, |t, noise| {
        let ring: f32 = [
            (2310.0, 16.0),
            (3470.0, 22.0),
            (5190.0, 30.0),
            (7130.0, 42.0),
        ]
        .iter()
        .map(|&(pitch, decay): &(f32, f32)| (TAU * pitch * t).sin() * (-decay * t).exp())
        .sum();
        0.14 * ring + 0.4 * noise * (-38.0 * t).exp()
    });
    commands.insert_resource(StrikeSounds {
        whoosh: samples.add(whoosh),
        boom: samples.add(boom),
        shatter: samples.add(shatter),
    });
}

/// Sample a waveform. `wave` receives the time in seconds and white noise.
fn render_sound(seconds: f32, mut wave: impl FnMut(f32, f32) -> f32) -> AudioSample {
    let mut rng = rand::rng();
    let rate = SAMPLE_RATE.get() as f32;
    let channel: Vec<f32> = (0..(seconds * rate) as u32)
        .map(|frame| wave(frame as f32 / rate, rng.random_range(-1.0..1.0)))
        .collect();
    AudioSample::new(vec![channel], SAMPLE_RATE)
}

/// The sound effect volume, unless the game is muted.
fn read_volume(session: &Session, settings: &Settings) -> Option<f32> {
    match settings.sfx() {
        Volume::Linear(volume) if !session.muted => Some(volume),
        _ => None,
    }
}

fn whoosh_on_swing(
    on: On<SwingStarted>,
    session: Res<Session>,
    settings: Res<Settings>,
    sounds: Res<StrikeSounds>,
    fighters: Query<&AttackState>,
    mut commands: Commands,
) {
    let (Some(volume), Ok(state)) = (read_volume(&session, &settings), fighters.get(on.attacker))
    else {
        return;
    };
    let pitch = f64::from(state.get_attack().presentation.whoosh_pitch);
    commands.spawn((
        SamplePlayer::new(sounds.whoosh.clone()).with_volume(Volume::Linear(volume * 0.9)),
        RandomPitch(pitch * 0.92..pitch * 1.08),
    ));
}

fn punch_sound(
    on: On<HitLanded>,
    session: Res<Session>,
    settings: Res<Settings>,
    time: Res<Time>,
    sources: Res<AudioSources>,
    sounds: Res<StrikeSounds>,
    mut last_play: Local<f32>,
    mut commands: Commands,
) {
    let Some(volume) = read_volume(&session, &settings) else {
        return;
    };

    // Throttle: skip if a hit sound already played this frame (multiple
    // HitLanded events fire per attack when hitting many enemies at once).
    let now = time.elapsed_secs();
    if (now - *last_play).abs() < f32::EPSILON {
        return;
    }
    *last_play = now;

    let pitch = f64::from(on.feedback.pitch);
    let variation = rand::rng().random_range(0.85..1.15);
    commands.spawn((
        SamplePlayer::new(sources.punch.clone()).with_volume(Volume::Linear(volume * variation)),
        RandomPitch(pitch * 0.92..pitch * 1.08), // ±8% pitch variation
    ));

    // A second body under heavy hits
    if on.feedback.heavy {
        commands.spawn((
            SamplePlayer::new(sounds.boom.clone()).with_volume(Volume::Linear(volume * 1.5)),
            PlaybackSettings::default().with_speed(pitch * 1.35),
        ));
    }
}

fn shatter_sound(
    _: On<Shattered>,
    session: Res<Session>,
    settings: Res<Settings>,
    time: Res<Time<Real>>,
    sounds: Res<StrikeSounds>,
    mut last_play: Local<f32>,
    mut commands: Commands,
) {
    let Some(volume) = read_volume(&session, &settings) else {
        return;
    };
    let now = time.elapsed_secs();
    if now - *last_play < SHATTER_GAP {
        return;
    }
    *last_play = now;
    commands.spawn((
        SamplePlayer::new(sounds.shatter.clone()).with_volume(Volume::Linear(volume * 0.7)),
        RandomPitch(0.75..1.3),
    ));
}
