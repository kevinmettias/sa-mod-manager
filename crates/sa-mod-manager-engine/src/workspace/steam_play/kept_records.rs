//! The files in which the manager keeps what it learned from Steam, in its own
//! data folder: one per account and game for what changed, and one per game for
//! what was asked online. No file has the name of an account.

use sa_mod_manager_record_log::Journal;
use crate::platform::user_folders::are_the_persons_folders_in_use;
use crate::prelude::{AppError, PathBuf, safe_name};
use crate::workspace::sha256_bytes;
use super::{OnlineFacts, SteamHistory};

/// Far above what years of play make.
const LARGEST_RECORD: u64 = 64 * 1024 * 1024;

/// How much of the hash of an account stands for it.
const ACCOUNT_KEY_LENGTH: usize = 16;

pub(super) struct KeptRecords
{
    folder: PathBuf,
}

impl KeptRecords
{
    /// The records beside the person's settings; nothing for a test.
    pub(super) fn of_the_person() -> Option<Self>
    {
        if !are_the_persons_folders_in_use()
        {
            return None;
        }
        return crate::settings::manager_config_directory().map(|settings| return Self::in_folder(settings.join("steam")));
    }

    pub(super) fn in_folder(folder: PathBuf) -> Self
    {
        return Self { folder };
    }

    fn history(&self, account: Option<&str>, app_id: &str) -> Journal
    {
        let key = account.map_or_else(|| return "no-account".to_string(), |account| {
            let hash = sha256_bytes(format!("steam account {account}").as_bytes());
            // The hash comes with its name before it: `sha256:`.
            return hash.rsplit(':').next().unwrap_or_default().chars().take(ACCOUNT_KEY_LENGTH).collect();
        });
        return Journal::new(self.folder.join(key).join(format!("{}.json", safe_name(app_id))));
    }

    fn online(&self, app_id: &str) -> Journal
    {
        return Journal::new(self.folder.join("online").join(format!("{}.json", safe_name(app_id))));
    }

    pub(super) fn read_history(&self, account: Option<&str>, app_id: &str) -> Result<Option<SteamHistory>, AppError>
    {
        return self.history(account, app_id).read(LARGEST_RECORD).map_err(|error| return AppError::Tool(error.to_string()));
    }

    pub(super) fn write_history(&self, account: Option<&str>, history: &SteamHistory) -> Result<(), AppError>
    {
        return self.history(account, &history.app_id).write(history).map_err(|error| return AppError::Tool(error.to_string()));
    }

    pub(super) fn read_online(&self, app_id: &str) -> Result<Option<OnlineFacts>, AppError>
    {
        return self.online(app_id).read(LARGEST_RECORD).map_err(|error| return AppError::Tool(error.to_string()));
    }

    pub(super) fn write_online(&self, facts: &OnlineFacts) -> Result<(), AppError>
    {
        return self.online(&facts.app_id).write(facts).map_err(|error| return AppError::Tool(error.to_string()));
    }
}
