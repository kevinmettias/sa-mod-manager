//! Templates that other people wrote, which are not kept here. Name a folder with them in
//! `SA_MOD_MANAGER_REAL_TEMPLATES` to see which of them can be read:
//! `cargo test --release -p sa-mod-manager-byte-templates --test real_templates -- --nocapture`
//!
//! `import` and `#include` look in the folder `includes` of it, beside the template, and in the
//! folders around that. A file `test_data/NAME.EXT.*` anywhere below, or one in a folder of that name,
//! is an example for the template `NAME.EXT`, which is run over it. `ONLY` names the templates to
//! look at, `FIELDS` how many fields they may find, `SHOW` how many of these to print, `LOUD` how much of what they say, and `MISSING`
//! prints the functions they ask for that are not there.

use sa_mod_manager_byte_templates::{Dialect, Includes, Outcome, RunOptions, Template};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const FOLDER: &str = "SA_MOD_MANAGER_REAL_TEMPLATES";

struct Folders(Vec<PathBuf>);

impl Includes for Folders
{
    fn text_of(&self, path: &str) -> Option<String>
    {
        let bytes = self.0.iter().find_map(|folder| return std::fs::read(folder.join(path)).ok())?;
        return Some(String::from_utf8_lossy(&bytes).into_owned());
    }
}

#[derive(Default)]
struct Counts
{
    read: u32,
    refused: u32,
    ended: u32,
    stopped: u32,
    /// Templates that come to a fault over bytes that mean nothing, which is as it should be.
    noise: u32,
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

/// The template that a file is an example for.
fn example_of(path: &Path) -> Option<String>
{
    let inside: Vec<_> = path.iter().skip_while(|part| return *part != "test_data").skip(1).collect();
    let name = inside.first().filter(|_| return inside.len() < 3)?.to_string_lossy().into_owned();
    let end = name.match_indices('.').nth(1).map_or(name.len(), |(at, _)| return at);
    return name.get(..end).map(str::to_string);
}

fn is_among_examples(path: &Path) -> bool
{
    return path.iter().any(|part| return part == "test_data");
}

/// Of several templates with one name the examples are for the one that stands furthest out.
fn has_examples(path: &Path, files: &[PathBuf]) -> bool
{
    let depth = path.iter().count();
    return !files.iter().any(|other| return other.file_name() == path.file_name() && !is_among_examples(other) && other.iter().count() < depth);
}

fn number_from(variable: &str) -> usize
{
    return std::env::var(variable).ok().and_then(|most| return most.parse().ok()).unwrap_or_default();
}

fn print_fields(outcome: &Outcome)
{
    for walked in outcome.walk().take(number_from("SHOW"))
    {
        let field = walked.field;
        let shown = field.shown.as_deref().unwrap_or_default();
        println!("{:indent$}{} : {} @ {:#X} + {} {:?} {shown}", "", field.name, field.type_name, field.at, field.length, field.value, indent = walked.depth.saturating_mul(2));
    }
}

fn is_asked_for(name: &str) -> bool
{
    let only = std::env::var("ONLY").unwrap_or_default();
    return only.is_empty() || only.split(',').any(|own| return name.eq_ignore_ascii_case(own.trim()));
}

fn run_over_examples(name: &str, template: &Template, examples: &[PathBuf], counts: &mut Counts)
{
    for example in examples
    {
        let bytes = std::fs::read(example).expect("an example");
        let begun = Instant::now();
        let usual = RunOptions::default();
        let options = RunOptions { most_fields: number_from("FIELDS").max(usual.most_fields), ..usual };
        let outcome = template.run(&bytes.as_slice(), &options);
        print_fields(&outcome);
        if let Some(fault) = &outcome.fault
        {
            println!("STOPPED {name} over {}: {fault}", name_of(example));
            counts.stopped = counts.stopped.saturating_add(1);
        }
        else
        {
            counts.ended = counts.ended.saturating_add(1);
        }
        if begun.elapsed() > Duration::from_secs(5)
        {
            println!("SLOW {name}: {:?}", begun.elapsed());
        }
        for message in outcome.messages.iter().filter(|message| return !message.text.is_empty()).take(number_from("LOUD"))
        {
            println!("    {:?} {name}: {}", message.level, message.text);
        }
    }
}

/// Without an example for it a template is still not to hang or to panic.
fn run_over_noise(name: &str, template: &Template, counts: &mut Counts)
{
    let noise: Vec<u8> = (0..4096_u32).map(|number| return u8::try_from(number.wrapping_mul(167) % 251).unwrap_or_default()).collect();
    let options = RunOptions { most_steps: 2_000_000, ..RunOptions::default() };
    let Some(fault) = template.run(&noise.as_slice(), &options).fault else
    {
        return;
    };
    counts.noise = counts.noise.saturating_add(1);
    if fault.message.starts_with("there is no") && std::env::var_os("MISSING").is_some()
    {
        println!("MISSING {name}: {fault}");
    }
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
    for path in &files
    {
        if let Some(of) = example_of(path)
        {
            examples.entry(of).or_default().push(path.clone());
        }
    }
    let mut counts = Counts::default();
    for path in files.iter().filter(|path| return !path.starts_with(folder.join("includes")) && !is_among_examples(path))
    {
        let name = name_of(path);
        let (Some(dialect), Ok(text)) = (Dialect::of_file_name(&name).filter(|_| return is_asked_for(&name)), std::fs::read(path)) else
        {
            continue;
        };
        let around = path.ancestors().skip(1).take_while(|around| return around.starts_with(&folder)).map(Path::to_path_buf);
        let includes = Folders(std::iter::once(folder.join("includes")).chain(around).collect());
        // Some patterns are made smaller for the tests of their collection by this name.
        let begin = if dialect == Dialect::Pattern { "#define __PL_UNIT_TESTS__\n" } else { "" };
        let template = match Template::parse(&[begin, &String::from_utf8_lossy(&text)].concat(), dialect, &includes)
        {
            Ok(template) => template,
            Err(fault) => {
                println!("REFUSED {name}: {fault}");
                counts.refused = counts.refused.saturating_add(1);
                continue;
            }
        };
        counts.read = counts.read.saturating_add(1);
        let examples = examples.get(&name).filter(|_| return has_examples(path, &files));
        run_over_examples(&name, &template, examples.map_or(&[][..], Vec::as_slice), &mut counts);
        run_over_noise(&name, &template, &mut counts);
    }
    println!(
        "{} read and {} refused; {} examples went to the end and {} stopped before; {} came to a fault over noise",
        counts.read, counts.refused, counts.ended, counts.stopped, counts.noise
    );
}
