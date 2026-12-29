//! `hex patch`: writing the difference of two files as a patch, applying one, and keeping one in a profile.

use crate::byte_editing::patch_files::{PatchKind, apply, create};
use crate::byte_editing::source::ByteSource;
use crate::prelude::{AppError, Path};
use crate::workspace::byte_files::{ByteFile, keep_edits_in_profile};
use super::{Given, file, finish, held, told, usage_error};

const KINDS: &str = "bps, vcdiff, ips, ips32, 1337";

pub(super) fn patch(mut given: Given) -> Result<(), AppError>
{
    let verb = given.word("make, apply or keep")?;
    return match verb.as_str()
    {
        "make" => make(given),
        "apply" => apply_to(given),
        "keep" => keep(given),
        other => Err(usage_error(&format!("unknown word `{other}`; `hex patch make <before> <after> --out <patch>`, `hex patch apply <file> <patch>` or `hex patch keep <file> <patch>`"))),
    };
}

fn whole(file: &ByteFile) -> Result<Vec<u8>, AppError>
{
    return held(file, &(0..file.document.end()));
}

fn make(mut given: Given) -> Result<(), AppError>
{
    let before = file(&mut given)?;
    let after = file(&mut given)?;
    given.nothing_more()?;
    let out = given.value("--out").ok_or_else(|| return usage_error("--out names the patch to write"))?;
    let ending = Path::new(out).extension().map(|ending| return ending.to_string_lossy().to_lowercase()).unwrap_or_default();
    let kind = match given.value("--kind")
    {
        Some(kind) => PatchKind::from_id(kind).ok_or_else(|| return usage_error(&format!("--kind {kind}: there are {KINDS}")))?,
        // `1337` is how debuggers name the list of changed bytes.
        None if ending == "1337" => PatchKind::Listed,
        None => PatchKind::from_id(&ending).unwrap_or(PatchKind::Bps),
    };
    let name = before.path().file_name().unwrap_or_default().to_string_lossy();
    let patch = create(kind, &whole(&before)?, &whole(&after)?, &name).map_err(told)?;
    if Path::new(out).exists()
    {
        return Err(told(format!("{out} is there already")));
    }
    crate::prelude::write_bytes_atomic(Path::new(out), &patch)?;
    println!("{} patch of {} bytes written to {out}", kind.id(), patch.len());
    return Ok(());
}

/// Keep a patch of a game's file, or what a changed copy of it has different, in a profile.
fn keep(mut given: Given) -> Result<(), AppError>
{
    let target = file(&mut given)?;
    let changed = file(&mut given)?;
    given.nothing_more()?;
    let (before, changed) = (whole(&target)?, whole(&changed)?);
    let after = if PatchKind::of(&changed).is_some() { apply(&before, &changed).map_err(told)? } else { changed };
    let kept = keep_edits_in_profile(&given.game_root(), given.value("--profile"), target.path(), &before, &after)?;
    println!("{} edits of {} are kept in the profile `{}`; the file itself is as it was", kept.count, kept.target, kept.profile);
    return Ok(());
}

fn apply_to(mut given: Given) -> Result<(), AppError>
{
    let mut target = file(&mut given)?;
    let patch = file(&mut given)?;
    given.nothing_more()?;
    let patch_name = patch.path().file_name().unwrap_or_default().to_string_lossy().into_owned();
    let patched = apply(&whole(&target)?, &whole(&patch)?).map_err(|why| return told(format!("{patch_name}: {why}")))?;
    target.document.replace_content("patch", &patched).map_err(told)?;
    return finish(&given, target, &format!("hex patch {patch_name}"));
}
