//! `hex watch`: what changes in the saves of a game, each time it writes one.

use crate::byte_editing::comparison::{Difference, by_place, joined, without};
use crate::prelude::{AppError, PathBuf};
use crate::workspace::byte_files::{ByteFile, SaveFollower};
use std::collections::BTreeSet;
use std::time::{Duration, Instant};
use crate::byte_templates::ValueDifferences;
use crate::workspace::file_templates::find_template;
use super::finding::{by_names, print_differences, print_named};
use super::{Given, count, limit, usage_error};

const LOOK_EVERY: Duration = Duration::from_millis(700);
const USUAL_PLACES: usize = 60;

pub(super) fn watch(mut given: Given) -> Result<(), AppError>
{
    let path = PathBuf::from(given.word("file")?);
    given.nothing_more()?;
    let seconds = given.parsed("--for", |text| return text.parse::<u64>().map_err(|_| return format!("`{text}` is no number of seconds")))?;
    let mut idle_saves = given.parsed("--idle", count)?.unwrap_or(0);
    let most = limit(&given, USUAL_PLACES)?;
    if path.is_dir()
    {
        return Err(usage_error("name a save of the game, and the others in its folder are followed as well"));
    }
    let template = given.value("--with").map(find_template).transpose()?;
    let mut follower = SaveFollower::of(&path)?;
    println!("waiting for the next save in {}; do one thing in the game and save, Ctrl+C ends it", follower.folder().display());
    if idle_saves > 0
    {
        println!("what changes in the next {idle_saves} is left out afterwards, so do nothing before you save");
    }
    let began = Instant::now();
    let mut ignored: Vec<std::ops::Range<u64>> = Vec::new();
    let mut ignored_names: BTreeSet<String> = BTreeSet::new();
    while seconds.is_none_or(|seconds| return began.elapsed() < Duration::from_secs(seconds))
    {
        std::thread::sleep(LOOK_EVERY);
        let Some(new) = follower.look()? else
        {
            continue;
        };
        let (before, now) = (ByteFile::open(&new.before)?, ByteFile::open(&new.path)?);
        println!("\n{}", new.path.file_name().unwrap_or_default().to_string_lossy());
        if let Some(template) = &template
        {
            let mut found = by_names(template, &before.document, &now.document, usize::MAX)?;
            if idle_saves > 0
            {
                idle_saves = idle_saves.saturating_sub(1);
                println!("{} values change without anything being done, and are left out from now on", found.count);
                ignored_names.extend(found.listed.into_iter().map(|one| return one.name));
                continue;
            }
            found.listed.retain(|one| return !ignored_names.contains(&one.name));
            let count = found.listed.len();
            found.listed.truncate(most);
            print_named(&ValueDifferences { count, ..found });
            continue;
        }
        let found = by_place(&before.document, &now.document);
        if idle_saves > 0
        {
            idle_saves = idle_saves.saturating_sub(1);
            ignored.extend(found.iter().map(|Difference { first, .. }| return first.clone()));
            ignored = joined(ignored);
            println!("{} places change without anything being done, and are left out from now on", found.len());
            continue;
        }
        print_differences(&before, &now, &without(&found, &ignored), most);
    }
    return Ok(());
}
