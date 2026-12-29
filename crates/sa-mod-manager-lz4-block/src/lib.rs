//! The LZ4 block format: runs of literal bytes and copies of earlier output.

mod part;

pub use part::unpack_part;

/// Shortest copy a block can hold; the stored length starts from it.
const SHORTEST_COPY: usize = 4;
/// Most output one input byte can stand for: a length byte of 255.
const LARGEST_RATIO: usize = 255;

/// Unpack one block that holds exactly `length` bytes.
///
/// # Errors
///
/// When the block is damaged or holds more or less.
pub fn decode(block: &[u8], length: usize) -> Result<Vec<u8>, String>
{
    if length > block.len().saturating_mul(LARGEST_RATIO)
    {
        return Err(format!(
            "an LZ4 block of {} bytes cannot hold {length} bytes",
            block.len()
        ));
    }
    let mut output = Vec::with_capacity(length);
    let mut input = Input { rest: block };
    while !input.rest.is_empty()
    {
        let token = input.byte()?;
        let literals = input.run_length(token >> 4)?;
        if literals > length.saturating_sub(output.len())
        {
            return Err(too_long(length));
        }
        output.extend_from_slice(input.take(literals)?);
        // The last sequence has literals only.
        if !input.rest.is_empty()
        {
            let distance = usize::from(u16::from_le_bytes([input.byte()?, input.byte()?]));
            let count = input.run_length(token & 0x0f)?.saturating_add(SHORTEST_COPY);
            if count > length.saturating_sub(output.len())
            {
                return Err(too_long(length));
            }
            copy_earlier(&mut output, distance, count)?;
        }
    }
    if output.len() != length
    {
        return Err(format!(
            "the LZ4 block holds {} bytes, expected {length}",
            output.len()
        ));
    }
    return Ok(output);
}

fn too_long(length: usize) -> String
{
    return format!("the LZ4 block holds more than {length} bytes");
}

/// Append `count` bytes that start `distance` bytes before the end. The copy may
/// overlap itself, which repeats the last `distance` bytes.
fn copy_earlier(output: &mut Vec<u8>, distance: usize, count: usize) -> Result<(), String>
{
    let start = output
        .len()
        .checked_sub(distance)
        .filter(|_| distance > 0)
        .ok_or_else(|| "an LZ4 copy starts before the block".to_string())?;
    let mut remaining = count;
    while remaining > 0
    {
        let chunk = remaining.min(output.len().saturating_sub(start));
        output.extend_from_within(start..start.saturating_add(chunk));
        remaining = remaining.saturating_sub(chunk);
    }
    return Ok(());
}

struct Input<'a>
{
    rest: &'a [u8],
}

impl<'a> Input<'a>
{
    fn take(&mut self, count: usize) -> Result<&'a [u8], String>
    {
        let (taken, rest) = self
            .rest
            .split_at_checked(count)
            .ok_or_else(|| "the LZ4 block is cut short".to_string())?;
        self.rest = rest;
        return Ok(taken);
    }

    fn byte(&mut self) -> Result<u8, String>
    {
        return self
            .take(1)?
            .first()
            .copied()
            .ok_or_else(|| "the LZ4 block is cut short".to_string());
    }

    /// A length of 15 goes on in the next bytes, up to the first below 255.
    fn run_length(&mut self, nibble: u8) -> Result<usize, String>
    {
        let mut length = usize::from(nibble);
        let mut is_open = nibble == 0x0f;
        while is_open
        {
            let more = self.byte()?;
            length = length.saturating_add(usize::from(more));
            is_open = more == u8::MAX;
        }
        return Ok(length);
    }
}

#[cfg(test)]
mod tests;
