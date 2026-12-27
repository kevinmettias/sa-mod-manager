//! Readme prose that mentions "need"/"require" without declaring a dependency.
//!
//! The requirement detector matches words such as `need`, so three kinds of
//! prose become false dependency insights unless they are recognised first:
//! asset credits ("Model from: Forza 4 … Need for Speed Rivals"), usage advice
//! ("you will need to press the key") and support prose ("if you need help").

mod provenance_credit;
mod requirement_advice;
mod requirement_target;
mod copy_destination;
mod download_links;
mod installer_package;
mod review_note;

pub(crate) use self::copy_destination::{
    is_game_root_folder_name, target_with_created_folder, target_with_named_folder,
};
pub(crate) use self::download_links::{external_download_url, is_download_link_line};
pub(crate) use self::installer_package::is_installer_name;
pub(crate) use self::provenance_credit::is_provenance_credit_line;
pub(crate) use self::requirement_advice::is_requirement_advice;
pub(crate) use self::requirement_target::{clean_game_requirement, requirement_target_from_raw};
pub(crate) use self::review_note::{ReviewNote, review_reason_note};

#[cfg(test)]
mod tests;
