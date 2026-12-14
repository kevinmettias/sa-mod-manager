//! The live save roots a session manages and the pre-session snapshot taken of them.

use super::super::save_sets::{
    SaveFileManifest, SaveRootManifest, SaveRootSource,
};
use super::{Serialize, Deserialize, SaveSession, Path, PathBuf, session_directory};

/// One live save root captured before a managed session.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct SaveSessionRoot
{
    pub(crate) label: String,
    pub(crate) path: String,
    pub(crate) pre_files: Vec<SaveFileManifest>,
    pub(crate) pre_bytes: u64,
}

pub(super) fn manifests_for_session_roots(session: &SaveSession) -> Vec<SaveRootManifest>
{
    return session
        .roots
        .iter()
        .map(|root| SaveRootManifest {
            label: root.label.clone(),
            files: root.pre_files.clone(),
            total_bytes: root.pre_bytes,
        })
        .collect();
}

pub(super) fn pre_root_directory(game_root: &Path, session_id: &str, index: usize) -> PathBuf
{
    return session_directory(game_root, session_id)
        .join("pre")
        .join(index.to_string());
}

pub(super) fn source_roots<'a>(
    roots: &'a [(String, PathBuf)],
) -> Vec<SaveRootSource<'a>>
{
    return roots
        .iter()
        .map(|(label, path)| SaveRootSource {
            label: label.as_str(),
            path: path.as_path(),
        })
        .collect();
}
