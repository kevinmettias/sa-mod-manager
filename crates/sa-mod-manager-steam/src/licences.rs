//! `packageinfo.vdf`: what is in the packages that were bought, given or
//! activated. Steam keeps the packages of the accounts that used this computer.

use sa_mod_manager_foundation::app_error::AppError;
use std::collections::BTreeSet;
use std::path::Path;
use crate::client_files;
use crate::key_values::{Keys, Table, Value, read_binary_part};

const MAGIC: [u8; 4] = [0x28, 0x55, 0x56, 0x06];
const HEAD_BYTES: usize = 8;
const ID_BYTES: usize = 4;
/// Between the number of a package and its table: a hash, the number of the
/// change, and a key that is no business of this.
const BETWEEN_BYTES: usize = 32;
const LAST: [u8; ID_BYTES] = [0xff; ID_BYTES];

/// The apps of all packages.
pub(crate) fn read_licensed_apps(client: &Path) -> Result<BTreeSet<String>, AppError>
{
    let bytes = client_files::read_bytes(&client.join("appcache").join("packageinfo.vdf"))?
        .ok_or_else(|| return AppError::Usage("this Steam client has no packageinfo.vdf".to_string()))?;
    if !bytes.starts_with(&MAGIC)
    {
        return Err(AppError::Usage("packageinfo.vdf has a form this does not know".to_string()));
    }
    let mut apps = BTreeSet::new();
    let mut rest = bytes.get(HEAD_BYTES..).unwrap_or_default();
    while let Some((package, after)) = rest.split_at_checked(ID_BYTES).filter(|(package, _)| return *package != LAST)
    {
        let id = package.try_into().map(u32::from_le_bytes).unwrap_or_default().to_string();
        let table = after.get(BETWEEN_BYTES..).unwrap_or_default();
        let (table, size) = read_binary_part(table, Keys::InPlace)?;
        let package = table.table(&id).unwrap_or(&table);
        apps.extend(package.table("appids").into_iter().flat_map(Table::iter).filter_map(|(_, app)| {
            return Value::number(app).map(|app| return app.to_string());
        }));
        rest = after.get(BETWEEN_BYTES.saturating_add(size)..).unwrap_or_default();
    }
    return Ok(apps);
}
