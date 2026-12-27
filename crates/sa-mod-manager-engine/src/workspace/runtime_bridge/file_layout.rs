//! Where the bridge manifest, requests, responses and capture staging live under the game's state directory.

use super::{Path, PathBuf, safe_name, state_directory};

pub(super) fn response_path(game_root: &Path, id: &str) -> PathBuf
{
    return responses_root(game_root).join(format!("{}.json", safe_name(id)));
}

pub(super) fn responses_root(game_root: &Path) -> PathBuf
{
    return runtime_root(game_root).join("responses");
}

pub(super) fn runtime_root(game_root: &Path) -> PathBuf
{
    return state_directory(game_root).join("runtime");
}

pub(super) fn bridge_path(game_root: &Path) -> PathBuf
{
    return runtime_root(game_root).join("bridge.json");
}

pub(super) fn requests_root(game_root: &Path) -> PathBuf
{
    return runtime_root(game_root).join("requests");
}

pub(super) fn artifacts_root(game_root: &Path) -> PathBuf
{
    return runtime_root(game_root).join("artifacts");
}

pub(super) fn request_path(game_root: &Path, id: &str) -> PathBuf
{
    return requests_root(game_root).join(format!("{}.json", safe_name(id)));
}
