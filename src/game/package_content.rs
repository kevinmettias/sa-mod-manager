//! Retired package-content parity tables. Only the save and user-data name
//! predicates remain until the save strategy cleanup removes them too.

#[cfg(test)]
use super::GameAdapterId;

#[cfg(test)]
impl GameAdapterId
{
    /// Whether a file name is a game save.
    pub(crate) fn is_save_file_name(self, name: &str) -> bool
    {
        return self.save_scan_kind().matches_file_name(name);
    }

    /// Whether a file name belongs to the player's profile/user-data folder.
    pub(crate) fn is_user_data_file_name(self, name: &str) -> bool
    {
        if self.is_save_file_name(name)
        {
            return true;
        }
        return match self
        {
            GameAdapterId::GtaSa =>
            {
                let lower = name.to_ascii_lowercase();
                lower.ends_with(".set")
                    || matches!(
                        lower.as_str(),
                        "cinfo.bin" | "adjustable.cfg" | "stream.ini"
                    )
                    || lower.starts_with("fastman92limitadjuster")
            }
            GameAdapterId::GtaIv
            | GameAdapterId::GtaV
            | GameAdapterId::SaintsRow2
            | GameAdapterId::SaintsRow3
            | GameAdapterId::SaintsRow3Remastered => false,
        };
    }
}
