//! Compatibility facade for the extracted ModLoader sandbox path helpers.

#[cfg(feature = "modloader-ini")]
pub(crate) use sa_mod_manager_modloader_ini::{
    SANDBOXED_ASSET_MIN_SEGMENTS, is_reserved_modloader_folder, is_streamed_by_name,
    modloader_folder, modloader_folder_from_target, modloader_virtual_asset,
};

#[cfg(not(feature = "modloader-ini"))]
mod unavailable
{
    pub(crate) const SANDBOXED_ASSET_MIN_SEGMENTS: usize = 2;

    pub(crate) fn modloader_folder(target: &str) -> String
    {
        let mut segments = target.split('/');
        while let Some(segment) = segments.next()
        {
            if segment.eq_ignore_ascii_case("modloader")
            {
                return segments.next().unwrap_or("(root)").to_string();
            }
        }
        return "(root)".to_string();
    }

    pub(crate) fn is_reserved_modloader_folder(folder: &str) -> bool
    {
        return folder.starts_with('.') || folder == "(root)";
    }

    pub(crate) fn modloader_virtual_asset(_target: &str) -> Option<String>
    {
        return None;
    }

    pub(crate) fn is_streamed_by_name(name: &str) -> bool
    {
        return [".dff", ".txd", ".col", ".ifp"]
            .iter()
            .any(|extension| name.ends_with(extension));
    }

    pub(crate) fn modloader_folder_from_target(target: &str) -> Option<String>
    {
        let mut segments = target.split('/').filter(|segment| !segment.is_empty());
        let mut found = false;
        for segment in segments.by_ref()
        {
            if segment.eq_ignore_ascii_case("modloader")
            {
                found = true;
                break;
            }
        }
        if !found
        {
            return None;
        }
        let folder = segments.next()?.to_string();
        if is_reserved_modloader_folder(&folder)
        {
            return None;
        }
        return Some(folder);
    }
}

#[cfg(not(feature = "modloader-ini"))]
pub(crate) use self::unavailable::{
    SANDBOXED_ASSET_MIN_SEGMENTS, is_reserved_modloader_folder, is_streamed_by_name,
    modloader_folder, modloader_folder_from_target, modloader_virtual_asset,
};
