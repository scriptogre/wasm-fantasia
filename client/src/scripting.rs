use std::sync::Arc;

use bevy::prelude::*;
use game_core::runtime::registry::ScriptRegistry;

/// Bevy resource wrapping an `Arc<ScriptRegistry>` that holds all compiled scripts.
#[derive(Resource)]
pub struct ScriptRegistryRes(pub Arc<ScriptRegistry>);

/// Behavior scripts attached to an entity (e.g. `["crit", "stacking"]`).
/// These are chained via `fire_hook` during ability execution.
#[derive(Component, Clone, Debug, Default)]
pub struct EntityBehaviors(pub Vec<String>);

pub fn plugin(app: &mut App) {
    app.insert_resource(ScriptRegistryRes(Arc::new(ScriptRegistry::build_builtin())));
    #[cfg(all(feature = "dev", not(target_arch = "wasm32")))]
    app.add_plugins(hot_reload::plugin);
}

#[cfg(all(feature = "dev", not(target_arch = "wasm32")))]
mod hot_reload {
    use super::*;
    use bevy::asset::{AssetLoader, AsyncReadExt, LoadContext, LoadedFolder, io::Reader};

    #[derive(Asset, TypePath)]
    struct Script(String);

    #[derive(TypePath)]
    struct ScriptLoader;

    impl AssetLoader for ScriptLoader {
        type Asset = Script;
        type Settings = ();
        type Error = std::io::Error;

        async fn load(
            &self,
            reader: &mut dyn Reader,
            _: &(),
            _: &mut LoadContext<'_>,
        ) -> Result<Script, Self::Error> {
            let mut source = String::new();
            reader.read_to_string(&mut source).await?;
            Ok(Script(source))
        }

        fn extensions(&self) -> &[&str] {
            &["rune"]
        }
    }

    #[derive(Resource)]
    struct Scripts(Handle<LoadedFolder>);

    pub fn plugin(app: &mut App) {
        app.init_asset::<Script>()
            .register_asset_loader(ScriptLoader)
            .add_systems(
                Startup,
                |mut commands: Commands, assets: Res<AssetServer>| {
                    commands.insert_resource(Scripts(assets.load_folder("runes://")));
                },
            )
            .add_systems(Update, reload);
    }

    fn reload(
        mut events: MessageReader<AssetEvent<Script>>,
        mut folders: MessageReader<AssetEvent<LoadedFolder>>,
        scripts: Res<Scripts>,
        loaded: Res<Assets<LoadedFolder>>,
        sources: Res<Assets<Script>>,
        mut registry: ResMut<ScriptRegistryRes>,
    ) {
        let changed = events
            .read()
            .any(|e| matches!(e, AssetEvent::Modified { .. }));
        let ready = folders
            .read()
            .any(|e| e.is_loaded_with_dependencies(&scripts.0));
        if !changed && !ready {
            return;
        }

        let Some(folder) = loaded.get(&scripts.0) else {
            return;
        };
        let mut next = ScriptRegistry::new();
        for handle in &folder.handles {
            let Some(name) = handle.path().and_then(|p| p.path().file_stem()) else {
                continue;
            };
            let Some(script) = sources.get(handle.id().typed::<Script>()) else {
                return;
            };
            if let Err(error) = next.register(name.to_string_lossy().into_owned(), &script.0) {
                warn!("Keeping current scripts. {name:?}: {error}");
                return;
            }
        }
        registry.0 = Arc::new(next);
        info!("Rune scripts reloaded");
    }
}
