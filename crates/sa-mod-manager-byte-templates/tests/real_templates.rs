//! Templates that other people wrote, which are not kept here. Name a folder with them in
//! `SA_MOD_MANAGER_REAL_TEMPLATES` to see which of them can be read:
//! `cargo test --release -p sa-mod-manager-byte-templates --test real_templates -- --nocapture`
//!
//! `import` and `#include` look in the folder `includes` of it. A file `test_data/NAME.EXT.*`
//! anywhere below is an example for the template `NAME.EXT`, which is run over it.

use sa_mod_manager_byte_templates::{Dialect, Includes, RunOptions, Template};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const FOLDER: &str = "SA_MOD_MANAGER_REAL_TEMPLATES";

struct Folder(PathBuf);

impl Includes for Folder
{
    fn text_of(&self, path: &str) -> Option<String>
    {
        let bytes = std::fs::read(self.0.join(path)).ok()?;
        return Some(String::from_utf8_lossy(&bytes).into_owned());
    }
}

fn files_below(folder: &Path, found: &mut Vec<PathBuf>)
{
    let Ok(entries) = std::fs::read_dir(folder) else
    {
        return;
    };
    for path in entries.flatten().map(|entry| return entry.path())
    {
        if path.is_dir()
        {
            files_below(&path, found);
        }
        else
        {
            found.push(path);
        }
    }
}

fn name_of(path: &Path) -> String
{
    return path.file_name().unwrap_or_default().to_string_lossy().into_owned();
}

#[test]
fn templates_of_others_can_be_read_and_run()
{
    let Some(folder) = std::env::var_os(FOLDER).map(PathBuf::from) else
    {
        println!("skipped: {FOLDER} names no folder with templates");
        return;
    };
    let mut files = Vec::new();
    files_below(&folder, &mut files);
    files.sort();
    let mut examples: BTreeMap<String, Vec<PathBuf>> = BTreeMap::new();
    for path in files.iter().filter(|path| return path.parent().is_some_and(|folder| return folder.ends_with("test_data")))
    {
        let name = name_of(path);
        let of = name.match_indices('.').nth(1).map_or(name.as_str(), |(at, _)| return name.get(..at).unwrap_or_default());
        examples.entry(of.to_string()).or_default().push(path.clone());
    }
    let (mut parsed, mut refused, mut ran, mut stopped) = (0_u32, 0_u32, 0_u32, 0_u32);
    for path in files.iter().filter(|path| return !path.starts_with(folder.join("includes")) && !path.parent().is_some_and(|folder| return folder.ends_with("test_data")))
    {
        let name = name_of(path);
        let (Some(dialect), Ok(text)) = (Dialect::of_file_name(&name), std::fs::read(path)) else
        {
            continue;
        };
        let begun = Instant::now();
        let template = match Template::parse(&String::from_utf8_lossy(&text), dialect, &Folder(folder.join("includes")))
        {
            Ok(template) => template,
            Err(fault) => {
                println!("REFUSED {name}: {fault}");
                refused = refused.saturating_add(1);
                continue;
            }
        };
        parsed = parsed.saturating_add(1);
        for example in examples.get(&name).into_iter().flatten()
        {
            let bytes = std::fs::read(example).expect("an example");
            let outcome = template.run(&bytes.as_slice(), &RunOptions::default());
            if let Some(fault) = &outcome.fault
            {
                println!("STOPPED {}: {fault}", name_of(example));
                stopped = stopped.saturating_add(1);
            }
            else
            {
                ran = ran.saturating_add(1);
            }
            for message in outcome.messages.iter().filter(|message| return std::env::var_os("LOUD").is_some() && !message.text.is_empty()).take(5)
            {
                println!("    {:?} {}", message.level, message.text);
            }
        }
        // Without an example for it a template is still not to hang or to panic.
        let noise: Vec<u8> = (0..4096_u32).map(|number| return u8::try_from(number.wrapping_mul(167) % 251).unwrap_or_default()).collect();
        let outcome = template.run(&noise.as_slice(), &RunOptions::default());
        if let Some(fault) = outcome.fault.filter(|fault| return fault.message.starts_with("there is no") && std::env::var_os("MISSING").is_some())
        {
            println!("MISSING {name}: {fault}");
        }
        if begun.elapsed() > Duration::from_secs(5)
        {
            println!("SLOW {name}: {:?}", begun.elapsed());
        }
    }
    println!("{parsed} read and {refused} refused; {ran} examples went to the end and {stopped} stopped before");
}
