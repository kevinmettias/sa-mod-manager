//! Writing a decoded save as a save file again, the opposite of decoding it.
//!
//! A caller changes values in the table that follows the decoded save. They are
//! written into the body by name, together with what the game's scripts keep
//! beside them, the checksums are computed again and the body is encrypted.
//! Nothing else moves, so an unchanged save gives its own file back byte for
//! byte.

use crate::progress::{Characters, DecodedSave, Write, append_progress_table, writes_for};
use crate::pso::Container;
use crate::title::show_percentage;
use crate::{CodecError, HEADER_SIZE, TITLE_END, aes, map_body_blocks, title_checksum};

/// Whether the file a decoded save came from keeps its body encrypted, so that
/// writing it needs the key.
pub fn was_encrypted(decoded: &[u8]) -> Result<bool, CodecError>
{
    return split(decoded).map(|decoded| return decoded.was_encrypted());
}

/// Encode a decoded save, with the values its table holds now. The key is used
/// only for a save that was encrypted.
pub fn encrypt_save_with_key(decoded: &[u8], key: &[u8; 32]) -> Result<Vec<u8>, CodecError>
{
    let wanted = split(decoded)?;
    if !wanted.is_readable()
    {
        return Err(refusal("this GTA V save could not be read, so it cannot be written"));
    }
    if !wanted.was_undamaged()
    {
        return Err(refusal("the GTA V save is damaged: its checksum does not match its content"));
    }
    let encrypted = wanted.was_encrypted();
    let before = append_progress_table(wanted.save.to_vec(), encrypted);
    let before = split(&before)?;
    let mut save = wanted.save.to_vec();
    write_items(&mut save, &wanted, &before)?;
    // A skill depends on the medals, so the characters come after the items.
    write_characters(&mut save, &wanted.characters())?;
    write_checksums(&mut save)?;
    let written = append_progress_table(save.clone(), encrypted);
    let written = split(&written)?;
    // The table is made from the body, so a change the body cannot hold, or one
    // to a number that is only shown, does not come back.
    if !written.has_changes_of(&wanted, &before) || !written.was_undamaged()
    {
        return Err(refusal("the changed value is not one a GTA V save can hold on its own"));
    }
    if encrypted
    {
        let round_keys = aes::expand_key(key);
        map_body_blocks(&mut save, |block| return aes::encrypt_block(&round_keys, block))?;
    }
    return Ok(save);
}

fn split(decoded: &[u8]) -> Result<DecodedSave<'_>, CodecError>
{
    return DecodedSave::split(decoded)
        .ok_or_else(|| return refusal("the decoded GTA V save has no table of its values"));
}

/// Write the items of the checklist that were changed.
fn write_items(
    save: &mut [u8],
    wanted: &DecodedSave<'_>,
    before: &DecodedSave<'_>,
) -> Result<(), CodecError>
{
    let changes = wanted.changes_from(before);
    if changes.is_empty()
    {
        return Ok(());
    }
    let writes = {
        let body = save.get(HEADER_SIZE..).unwrap_or(&[]);
        let container = Container::parse(body).ok_or_else(unreadable)?;
        writes_for(&container, &changes).map_err(CodecError::usage)?
    };
    put_all(save, &writes)?;
    let written = append_progress_table(save.to_vec(), before.was_encrypted());
    if let Some(percentage) = split(&written)?.percentage()
        && Some(percentage.to_bits()) != before.percentage().map(f32::to_bits)
    {
        show_percentage(save, percentage);
    }
    return Ok(());
}

/// Write the values of the characters that differ from the ones in the body.
fn write_characters(save: &mut [u8], wanted: &[i32]) -> Result<(), CodecError>
{
    let body = save.get(HEADER_SIZE..).unwrap_or(&[]);
    let container = Container::parse(body).ok_or_else(unreadable)?;
    let Some(characters) = Characters::find(&container) else
    {
        // Such a save has no value to change; the table says so if one was.
        return Ok(());
    };
    let mut writes = Vec::new();
    for (index, (held, wanted)) in characters.values().iter().zip(wanted).enumerate()
    {
        if held.unwrap_or(-1) != *wanted
        {
            writes.extend(characters.change(index, *wanted).map_err(CodecError::usage)?);
        }
    }
    return put_all(save, &writes);
}

fn put_all(save: &mut [u8], writes: &[Write]) -> Result<(), CodecError>
{
    for write in writes
    {
        put_u32(save, HEADER_SIZE.saturating_add(write.at), write.word)?;
    }
    return Ok(());
}

/// The checksum of the title in the header and the one of the body.
fn write_checksums(save: &mut [u8]) -> Result<(), CodecError>
{
    let title = title_checksum(save).ok_or_else(unreadable)?;
    put_u32(save, TITLE_END, title)?;
    let body = save.get(HEADER_SIZE..).unwrap_or(&[]);
    let checksum = Container::parse(body).ok_or_else(unreadable)?.checksum;
    return put_u32(save, HEADER_SIZE.saturating_add(checksum.at), checksum.computed);
}

fn put_u32(bytes: &mut [u8], at: usize, word: u32) -> Result<(), CodecError>
{
    let slot = bytes.get_mut(at..at.saturating_add(4)).ok_or_else(unreadable)?;
    slot.copy_from_slice(&word.to_be_bytes());
    return Ok(());
}

fn unreadable() -> CodecError
{
    return refusal("the decoded GTA V save cannot be read");
}

fn refusal(reason: &str) -> CodecError
{
    return CodecError::usage(reason.to_owned());
}
