use bevy::prelude::*;

pub fn plugin(app: &mut App) {
    app.init_resource::<Session>()
        .init_resource::<GameMode>()
        .init_state::<PauseState>()
        .register_type::<Mood>();
}

/// The arena stays visible behind the results until we restart or quit.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub struct InRun;

impl ComputedStates for InRun {
    type SourceStates = Screen;
    const ALLOW_SAME_STATE_TRANSITIONS: bool = false;

    fn compute(screen: Screen) -> Option<Self> {
        matches!(screen, Screen::Gameplay | Screen::GameOver).then_some(Self)
    }
}

#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GameMode {
    #[default]
    Singleplayer,
    Multiplayer,
}

pub fn is_multiplayer_mode(mode: Res<GameMode>) -> bool {
    *mode == GameMode::Multiplayer
}

/// Describes where the SpacetimeDB instance lives.
/// Inserted when the player picks a mode on the title screen;
/// removed when returning to title.
#[derive(Resource, Debug, Clone, PartialEq, Eq)]
pub enum ServerTarget {
    /// Native singleplayer — launch a local SpacetimeDB subprocess.
    Local { port: u16 },
    /// Multiplayer (all platforms) or web solo — connect to a remote server.
    Remote { uri: String },
}

/// Runtime session flags — debug toggles, preferences, and transient state.
/// Reset on return to title. Not persisted (see [`Settings`] for that).
#[derive(Resource, Reflect, Debug, Clone)]
#[reflect(Resource)]
pub struct Session {
    pub last_screen: Screen,
    pub current_mood: Mood,

    pub diagnostics: bool,
    pub debug_ui: bool,
    pub screen_shake: bool,
    pub muted: bool,
}

impl Default for Session {
    fn default() -> Self {
        Self {
            last_screen: Screen::Title,
            current_mood: Mood::Exploration,
            diagnostics: false,
            debug_ui: false,    // Off by default
            screen_shake: true, // On by default
            muted: false,
        }
    }
}

impl Session {
    pub fn reset(&mut self) {
        self.muted = false;
    }
}

/// Orthogonal state: gameplay pause, independent of [`Screen`].
#[derive(States, Default, Clone, Eq, PartialEq, Debug, Hash, Reflect)]
pub enum PauseState {
    #[default]
    Running,
    Paused,
}

pub fn is_paused(state: Res<State<PauseState>>) -> bool {
    *state.get() == PauseState::Paused
}

#[derive(States, Default, Clone, Eq, PartialEq, Debug, Hash, Reflect)]
pub enum Screen {
    #[default]
    Loading,
    Tutorial,
    Settings,
    Combat,
    // Here the menu is drawn and waiting for player interaction
    Title,
    // MP connection handshake — between Title and Gameplay
    Connecting,
    // During this State the actual game logic is executed
    Gameplay,
    // Player died — show death overlay with restart option
    GameOver,
}

#[derive(Component, Reflect, Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[reflect(Component)]
pub enum Mood {
    #[default]
    Exploration,
    Combat,
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::state::app::StatesPlugin;

    #[test]
    fn restart_removes_the_arena_but_keeps_app_entities() {
        let mut app = App::new();
        app.add_plugins(StatesPlugin)
            .insert_state(Screen::Gameplay)
            .add_computed_state::<InRun>();
        app.update();
        let arena = app.world_mut().spawn(DespawnOnExit(InRun)).id();
        let camera = app.world_mut().spawn_empty().id();

        app.world_mut()
            .resource_mut::<NextState<Screen>>()
            .set(Screen::GameOver);
        app.update();
        assert!(app.world().entities().contains(arena));

        app.world_mut()
            .resource_mut::<NextState<Screen>>()
            .set(Screen::Connecting);
        app.update();
        assert!(!app.world().entities().contains(arena));
        assert!(app.world().entities().contains(camera));
    }
}
