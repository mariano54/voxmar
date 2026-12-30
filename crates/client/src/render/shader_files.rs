//! `VOXMAR_SHADERS=DIR` (a checkout's `crates/client/src`) draws with the shaders in DIR in
//! place of the ones built into the game, so a shader can be edited and looked at again
//! without a build. Every `.wgsl` under DIR replaces the built-in one of the same path.

use std::path::{Path, PathBuf};

use bevy::asset::AssetPath;
use bevy::asset::io::embedded::EmbeddedAssetRegistry;
use bevy::prelude::*;

pub fn use_files(app: &mut App) {
    if let Some(dir) = std::env::var_os("VOXMAR_SHADERS") {
        app.insert_resource(ShaderFiles(dir.into())).add_systems(PreStartup, replace);
    }
}

#[derive(Resource)]
struct ShaderFiles(PathBuf);

fn replace(files: Res<ShaderFiles>, embedded: Res<EmbeddedAssetRegistry>, assets: Res<AssetServer>) {
    let mut dirs = vec![files.0.clone()];
    while let Some(dir) = dirs.pop() {
        for path in std::fs::read_dir(&dir).into_iter().flatten().flatten().map(|entry| entry.path()) {
            if path.is_dir() {
                dirs.push(path);
            } else if path.extension().is_some_and(|e| e == "wgsl")
                && let (Ok(text), Ok(name)) = (std::fs::read(&path), path.strip_prefix(&files.0))
            {
                let name = Path::new("voxmar").join(name);
                embedded.insert_asset(path.clone(), &name, text);
                assets.reload(AssetPath::from_path_buf(name).with_source("embedded"));
            }
        }
    }
    info!("shaders read from {}", files.0.display());
}
