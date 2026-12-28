//! The folders a user's Documents can be, including the one Windows reports.

use super::{PathBuf, env};
use super::super::known_folder::{KnownFolder, known_folder};

/// The folders a user's Documents can be: the one Windows reports, the
/// profile's own and OneDrive's.
pub(super) struct DocumentHomes
{
    /// The Documents folder Windows reports for the user.
    pub(super) known: Option<PathBuf>,
    pub(super) user_profile: Option<PathBuf>,
    pub(super) onedrive: Vec<PathBuf>,
}

#[cfg(any(test, feature = "test-support"))]
thread_local! {
    /// Test-only: the Documents folder of the lookups on this thread.
    static TEST_DOCUMENTS: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
}

/// Test-only: save lookups on this thread see one Documents folder, and never
/// the real one, until this drops.
#[cfg(any(test, feature = "test-support"))]
pub(crate) struct DocumentsAt;

#[cfg(any(test, feature = "test-support"))]
impl DocumentsAt
{
    pub fn folder(path: PathBuf) -> Self
    {
        TEST_DOCUMENTS.set(Some(path));
        return Self;
    }
}

#[cfg(any(test, feature = "test-support"))]
impl Drop for DocumentsAt
{
    fn drop(&mut self)
    {
        TEST_DOCUMENTS.set(None);
    }
}

impl DocumentHomes
{
    pub(super) fn current() -> Self
    {
        #[cfg(any(test, feature = "test-support"))]
        if let Some(documents) = TEST_DOCUMENTS.with_borrow(Option::clone)
        {
            return Self { known: Some(documents), user_profile: None, onedrive: Vec::new() };
        }
        return Self {
            known: known_folder(KnownFolder::Documents),
            user_profile: env::var_os("USERPROFILE").map(PathBuf::from),
            onedrive: ["OneDrive", "OneDriveConsumer"]
                .into_iter()
                .filter_map(env::var_os)
                .map(PathBuf::from)
                .collect(),
        };
    }

    /// Every Documents folder to search, most likely first.
    pub(super) fn documents(&self) -> Vec<PathBuf>
    {
        let mut folders = Vec::new();
        // The game keeps its saves under the folder Windows reports, which
        // the owner can move anywhere (its Location tab, folder redirection).
        if let Some(known) = &self.known
        {
            folders.push(known.clone());
        }
        if let Some(profile) = &self.user_profile
        {
            folders.push(profile.join("OneDrive").join("Documents"));
            folders.push(profile.join("Documents"));
        }
        for root in &self.onedrive
        {
            folders.push(root.join("Documents"));
        }
        return folders;
    }
}
