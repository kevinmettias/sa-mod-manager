//! Giving a module back what it found in the files of a game one by one, for the answer that
//! it puts together from all of them.

use sa_mod_manager_plugin_contract::host_files;
use wasmtime::{Caller, Extern};

use crate::SandboxHost;

pub(super) fn host_read_survey(mut caller: Caller<'_, SandboxHost>, number: i32, offset: i64, out_ptr: i32, out_cap: i32) -> i32
{
    let Some(memory) = caller.get_export("memory").and_then(Extern::into_memory) else
    {
        return host_files::UNAVAILABLE;
    };
    let surveys = std::sync::Arc::clone(&caller.data().surveys);
    let Some(survey) = usize::try_from(number).ok().and_then(|number| return surveys.get(number)) else
    {
        return host_files::NOT_FOUND;
    };
    let Some(left) = usize::try_from(offset).ok().and_then(|offset| return survey.get(offset..)) else
    {
        return host_files::INVALID_RANGE;
    };
    let room = usize::try_from(out_ptr).ok().zip(usize::try_from(out_cap).ok());
    let out = room.and_then(|(start, room)| return memory.data_mut(&mut caller).get_mut(start..start.checked_add(room.min(left.len()))?));
    let Some(out) = out else
    {
        return host_files::UNAVAILABLE;
    };
    let taken = left.get(..out.len()).unwrap_or_default();
    out.copy_from_slice(taken);
    return i32::try_from(left.len()).unwrap_or(i32::MAX);
}
