//! A play session: starting the integrated server or joining a remote one, and clearing
//! everything about the world away when the player returns to the menus, so another
//! world can be played in the same process.

use bevy::prelude::*;
use voxmar_engine::content::Content;
use voxmar_engine::lang::Lang;
use voxmar_protocol::{ClientConnection, DEFAULT_PORT, local_pair, tcp};
use voxmar_server::ServerConfig;
use voxmar_server::save::AlreadyPlayed;

use crate::interact::Target;
use crate::menu::Screen;
use crate::net::{Net, RemotePlayers};
use crate::player::{LocalPlayer, UiState};
use crate::render::DayCycle;
use crate::render::lod::WorldGenerator;
use crate::settings::Settings;
use crate::world::ClientWorld;

pub struct SessionPlugin;

impl Plugin for SessionPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnExit(Screen::InGame), end_session).add_systems(Last, stop_server_on_exit);
    }
}

/// Why a world could not be opened.
#[derive(Debug)]
pub enum OpenError {
    /// Another game or server is playing it.
    Played,
    Failed(std::io::Error),
    /// Its server went before the player joined.
    Stopped,
}

impl OpenError {
    /// Said to the player.
    pub fn words(&self, lang: &Lang) -> String {
        match self {
            OpenError::Played => lang.get("worlds.open_played").into(),
            OpenError::Failed(error) => lang.format("worlds.open_failed", &[("error", error)]),
            OpenError::Stopped => lang.get("worlds.open_stopped").into(),
        }
    }
}

impl From<std::io::Error> for OpenError {
    fn from(error: std::io::Error) -> Self {
        if AlreadyPlayed::is(&error) { OpenError::Played } else { OpenError::Failed(error) }
    }
}

/// Who the player is and what starting or joining a game takes.
#[derive(Resource, Clone)]
pub struct Launch {
    pub name: String,
    /// Also open singleplayer worlds to the network.
    pub host: bool,
    pub content: Content,
}

impl Launch {
    /// Starts an integrated server for the world `config` describes and joins it.
    pub fn singleplayer(&self, config: ServerConfig) -> Result<Net, OpenError> {
        let server = voxmar_server::spawn(config, self.content.clone())?;
        if self.host {
            match tcp::listen(("0.0.0.0", DEFAULT_PORT), server.connections()) {
                Ok(addr) => info!("open to the network on {addr}"),
                Err(e) => warn!("could not open the world to the network: {e}"),
            }
        }
        let (client, server_side) = local_pair();
        server.connections().send(server_side).map_err(|_| OpenError::Stopped)?;
        Ok(Net::new(client, Some(server), self.name.clone(), self.content.fingerprint(), None))
    }

    /// Joins the server at `address` (`host:port`) over a new connection.
    pub fn multiplayer(&self, connection: ClientConnection, address: &str) -> Net {
        Net::new(connection, None, self.name.clone(), self.content.fingerprint(), Some(address))
    }
}

/// Starts playing over `net`.
pub fn play(commands: &mut Commands, next: &mut NextState<Screen>, net: Net) {
    commands.insert_resource(net);
    next.set(Screen::InGame);
}

/// Leaves the world: stops the integrated server (which saves the world), and removes
/// the world's chunks, distant terrain, players and per-session state.
fn end_session(
    mut commands: Commands,
    settings: Res<Settings>,
    mut world: ResMut<ClientWorld>,
    mut generator: ResMut<WorldGenerator>,
    mut cycle: ResMut<DayCycle>,
) {
    commands.remove_resource::<Net>();
    world.reset(settings.view_distance);
    generator.clear();
    cycle.underwater = false;
    commands.insert_resource(LocalPlayer::default());
    commands.insert_resource(UiState::default());
    commands.insert_resource(Target::default());
    commands.insert_resource(RemotePlayers::default());
}

/// Quitting the game, from the menu or by closing the window, stops the integrated server
/// first, so the world is saved.
fn stop_server_on_exit(mut commands: Commands, mut exit: MessageReader<AppExit>) {
    if exit.read().next().is_some() {
        commands.remove_resource::<Net>();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A world open elsewhere says so in the player's own language.
    #[test]
    fn a_world_open_elsewhere_is_told_in_the_players_language() {
        let content = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/content");
        let dir = std::env::temp_dir().join(format!("voxmar-session-{}", std::process::id()));
        let _held = voxmar_server::save::lock(&dir).unwrap();
        let error = OpenError::from(voxmar_server::save::lock(&dir).unwrap_err());
        assert!(matches!(error, OpenError::Played), "{error:?}");
        let words = |code| error.words(&Lang::load(&content, code));
        assert!(words("en").contains("being played already"), "{}", words("en"));
        assert!(words("ja").contains("プレイ中"), "{}", words("ja"));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
