//! Whether a payload source names one file or a folder.

/// Whether a payload source names one file or a folder.
#[derive(Clone, Copy)]
pub(crate) enum SourceShape
{
    File,
    Folder,
}
