//! The argument cursor commands read their words from, the `--profile` flag and the usage error a bad command line raises.

use crate::prelude::{AppError, VecDeque};

pub(super) const PROFILE_FLAG: &str = "--profile";

pub(super) const PROFILE_FLAG_REQUIRES_NAME: &str = "--profile requires a name";

pub(crate) fn usage_error(message: &str) -> AppError
{
    let owned_message = message.to_owned();
    return AppError::Usage(owned_message);
}

pub(super) struct CliArguments
{
    pub(super) values: VecDeque<String>,
}

impl CliArguments
{
    pub(super) fn new(values: Vec<String>) -> Self
    {
        let values = VecDeque::from(values);
        return Self { values };
    }

    pub(super) fn required(&mut self, label: &str) -> Result<String, AppError>
    {
        return match self.values.pop_front()
        {
            Some(value) => Ok(value),
            None => {
                let message = format!("missing {label}");
                Err(AppError::Usage(message))
            }
        };
    }

    pub(super) fn next_optional(&mut self) -> Option<String>
    {
        return self.values.pop_front();
    }

    pub(super) fn remaining(self) -> Vec<String>
    {
        return self.values.into_iter().collect();
    }
}
