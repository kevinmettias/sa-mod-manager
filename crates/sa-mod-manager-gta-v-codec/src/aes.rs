//! Minimal AES-256 ECB used by the GTA V save codec.

const ROUNDS: usize = 14;
const BLOCK_SIZE: usize = 16;

const SBOX: [u8; 256] = [
    0x63, 0x7c, 0x77, 0x7b, 0xf2, 0x6b, 0x6f, 0xc5, 0x30, 0x01, 0x67, 0x2b, 0xfe, 0xd7, 0xab, 0x76,
    0xca, 0x82, 0xc9, 0x7d, 0xfa, 0x59, 0x47, 0xf0, 0xad, 0xd4, 0xa2, 0xaf, 0x9c, 0xa4, 0x72, 0xc0,
    0xb7, 0xfd, 0x93, 0x26, 0x36, 0x3f, 0xf7, 0xcc, 0x34, 0xa5, 0xe5, 0xf1, 0x71, 0xd8, 0x31, 0x15,
    0x04, 0xc7, 0x23, 0xc3, 0x18, 0x96, 0x05, 0x9a, 0x07, 0x12, 0x80, 0xe2, 0xeb, 0x27, 0xb2, 0x75,
    0x09, 0x83, 0x2c, 0x1a, 0x1b, 0x6e, 0x5a, 0xa0, 0x52, 0x3b, 0xd6, 0xb3, 0x29, 0xe3, 0x2f, 0x84,
    0x53, 0xd1, 0x00, 0xed, 0x20, 0xfc, 0xb1, 0x5b, 0x6a, 0xcb, 0xbe, 0x39, 0x4a, 0x4c, 0x58, 0xcf,
    0xd0, 0xef, 0xaa, 0xfb, 0x43, 0x4d, 0x33, 0x85, 0x45, 0xf9, 0x02, 0x7f, 0x50, 0x3c, 0x9f, 0xa8,
    0x51, 0xa3, 0x40, 0x8f, 0x92, 0x9d, 0x38, 0xf5, 0xbc, 0xb6, 0xda, 0x21, 0x10, 0xff, 0xf3, 0xd2,
    0xcd, 0x0c, 0x13, 0xec, 0x5f, 0x97, 0x44, 0x17, 0xc4, 0xa7, 0x7e, 0x3d, 0x64, 0x5d, 0x19, 0x73,
    0x60, 0x81, 0x4f, 0xdc, 0x22, 0x2a, 0x90, 0x88, 0x46, 0xee, 0xb8, 0x14, 0xde, 0x5e, 0x0b, 0xdb,
    0xe0, 0x32, 0x3a, 0x0a, 0x49, 0x06, 0x24, 0x5c, 0xc2, 0xd3, 0xac, 0x62, 0x91, 0x95, 0xe4, 0x79,
    0xe7, 0xc8, 0x37, 0x6d, 0x8d, 0xd5, 0x4e, 0xa9, 0x6c, 0x56, 0xf4, 0xea, 0x65, 0x7a, 0xae, 0x08,
    0xba, 0x78, 0x25, 0x2e, 0x1c, 0xa6, 0xb4, 0xc6, 0xe8, 0xdd, 0x74, 0x1f, 0x4b, 0xbd, 0x8b, 0x8a,
    0x70, 0x3e, 0xb5, 0x66, 0x48, 0x03, 0xf6, 0x0e, 0x61, 0x35, 0x57, 0xb9, 0x86, 0xc1, 0x1d, 0x9e,
    0xe1, 0xf8, 0x98, 0x11, 0x69, 0xd9, 0x8e, 0x94, 0x9b, 0x1e, 0x87, 0xe9, 0xce, 0x55, 0x28, 0xdf,
    0x8c, 0xa1, 0x89, 0x0d, 0xbf, 0xe6, 0x42, 0x68, 0x41, 0x99, 0x2d, 0x0f, 0xb0, 0x54, 0xbb, 0x16,
];

const INV_SBOX: [u8; 256] = [
    0x52, 0x09, 0x6a, 0xd5, 0x30, 0x36, 0xa5, 0x38, 0xbf, 0x40, 0xa3, 0x9e, 0x81, 0xf3, 0xd7, 0xfb,
    0x7c, 0xe3, 0x39, 0x82, 0x9b, 0x2f, 0xff, 0x87, 0x34, 0x8e, 0x43, 0x44, 0xc4, 0xde, 0xe9, 0xcb,
    0x54, 0x7b, 0x94, 0x32, 0xa6, 0xc2, 0x23, 0x3d, 0xee, 0x4c, 0x95, 0x0b, 0x42, 0xfa, 0xc3, 0x4e,
    0x08, 0x2e, 0xa1, 0x66, 0x28, 0xd9, 0x24, 0xb2, 0x76, 0x5b, 0xa2, 0x49, 0x6d, 0x8b, 0xd1, 0x25,
    0x72, 0xf8, 0xf6, 0x64, 0x86, 0x68, 0x98, 0x16, 0xd4, 0xa4, 0x5c, 0xcc, 0x5d, 0x65, 0xb6, 0x92,
    0x6c, 0x70, 0x48, 0x50, 0xfd, 0xed, 0xb9, 0xda, 0x5e, 0x15, 0x46, 0x57, 0xa7, 0x8d, 0x9d, 0x84,
    0x90, 0xd8, 0xab, 0x00, 0x8c, 0xbc, 0xd3, 0x0a, 0xf7, 0xe4, 0x58, 0x05, 0xb8, 0xb3, 0x45, 0x06,
    0xd0, 0x2c, 0x1e, 0x8f, 0xca, 0x3f, 0x0f, 0x02, 0xc1, 0xaf, 0xbd, 0x03, 0x01, 0x13, 0x8a, 0x6b,
    0x3a, 0x91, 0x11, 0x41, 0x4f, 0x67, 0xdc, 0xea, 0x97, 0xf2, 0xcf, 0xce, 0xf0, 0xb4, 0xe6, 0x73,
    0x96, 0xac, 0x74, 0x22, 0xe7, 0xad, 0x35, 0x85, 0xe2, 0xf9, 0x37, 0xe8, 0x1c, 0x75, 0xdf, 0x6e,
    0x47, 0xf1, 0x1a, 0x71, 0x1d, 0x29, 0xc5, 0x89, 0x6f, 0xb7, 0x62, 0x0e, 0xaa, 0x18, 0xbe, 0x1b,
    0xfc, 0x56, 0x3e, 0x4b, 0xc6, 0xd2, 0x79, 0x20, 0x9a, 0xdb, 0xc0, 0xfe, 0x78, 0xcd, 0x5a, 0xf4,
    0x1f, 0xdd, 0xa8, 0x33, 0x88, 0x07, 0xc7, 0x31, 0xb1, 0x12, 0x10, 0x59, 0x27, 0x80, 0xec, 0x5f,
    0x60, 0x51, 0x7f, 0xa9, 0x19, 0xb5, 0x4a, 0x0d, 0x2d, 0xe5, 0x7a, 0x9f, 0x93, 0xc9, 0x9c, 0xef,
    0xa0, 0xe0, 0x3b, 0x4d, 0xae, 0x2a, 0xf5, 0xb0, 0xc8, 0xeb, 0xbb, 0x3c, 0x83, 0x53, 0x99, 0x61,
    0x17, 0x2b, 0x04, 0x7e, 0xba, 0x77, 0xd6, 0x26, 0xe1, 0x69, 0x14, 0x63, 0x55, 0x21, 0x0c, 0x7d,
];

const RCON: [u32; 10] = [0x01, 0x02, 0x04, 0x08, 0x10, 0x20, 0x40, 0x80, 0x1b, 0x36];

pub(super) fn expand_key(key: &[u8; 32]) -> [[u8; BLOCK_SIZE]; ROUNDS + 1]
{
    let mut words = [0u32; 60];
    for index in 0..8usize
    {
        let offset = index.saturating_mul(4);
        let word = key
            .get(offset..offset.saturating_add(4))
            .and_then(|slice| <[u8; 4]>::try_from(slice).ok())
            .map_or(0, u32::from_be_bytes);
        if let Some(slot) = words.get_mut(index)
        {
            *slot = word;
        }
    }
    for index in 8..60usize
    {
        let previous = words.get(index.saturating_sub(1)).copied().unwrap_or(0);
        let mut temp = previous;
        if index.rem_euclid(8) == 0
        {
            let rcon = RCON
                .get(index.checked_div(8).unwrap_or(1).saturating_sub(1))
                .copied()
                .unwrap_or(0);
            temp = sub_word(temp.rotate_left(8)) ^ rcon.wrapping_shl(24);
        }
        else if index.rem_euclid(8) == 4
        {
            temp = sub_word(temp);
        }
        let earlier = words.get(index.saturating_sub(8)).copied().unwrap_or(0);
        if let Some(slot) = words.get_mut(index)
        {
            *slot = earlier ^ temp;
        }
    }
    let mut round_keys = [[0u8; BLOCK_SIZE]; ROUNDS + 1];
    for (round, round_key) in round_keys.iter_mut().enumerate()
    {
        for (column, key_column) in round_key.chunks_exact_mut(4).enumerate()
        {
            let word = words
                .get(round.saturating_mul(4).saturating_add(column))
                .copied()
                .unwrap_or(0);
            let bytes = word.to_be_bytes();
            for (slot, byte) in key_column.iter_mut().zip(bytes.iter())
            {
                *slot = *byte;
            }
        }
    }
    return round_keys;
}

fn sub_word(word: u32) -> u32
{
    let bytes = word.to_be_bytes();
    let mut out = [0u8; 4];
    for (index, byte) in bytes.iter().enumerate()
    {
        if let Some(slot) = out.get_mut(index)
        {
            *slot = SBOX.get(usize::from(*byte)).copied().unwrap_or(0);
        }
    }
    return u32::from_be_bytes(out);
}

pub(super) fn decrypt_block(
    round_keys: &[[u8; BLOCK_SIZE]; ROUNDS + 1],
    block: [u8; BLOCK_SIZE],
) -> [u8; BLOCK_SIZE]
{
    let mut state = block;
    add_round_key(&mut state, round_keys.get(ROUNDS));
    for round in (1..ROUNDS).rev()
    {
        inv_shift_rows(&mut state);
        inv_sub_bytes(&mut state);
        add_round_key(&mut state, round_keys.get(round));
        inv_mix_columns(&mut state);
    }
    inv_shift_rows(&mut state);
    inv_sub_bytes(&mut state);
    add_round_key(&mut state, round_keys.first());
    return state;
}

fn add_round_key(state: &mut [u8; BLOCK_SIZE], round_key: Option<&[u8; BLOCK_SIZE]>)
{
    let Some(round_key) = round_key else
    {
        return;
    };
    for (index, slot) in state.iter_mut().enumerate()
    {
        let key_byte = round_key.get(index).copied().unwrap_or(0);
        *slot ^= key_byte;
    }
}

fn inv_sub_bytes(state: &mut [u8; BLOCK_SIZE])
{
    for slot in state.iter_mut()
    {
        *slot = INV_SBOX.get(usize::from(*slot)).copied().unwrap_or(0);
    }
}

fn inv_shift_rows(state: &mut [u8; BLOCK_SIZE])
{
    let original = *state;
    for row in 1..4usize
    {
        for column in 0..4usize
        {
            let source_column = column.saturating_add(4).saturating_sub(row).rem_euclid(4);
            let source = row.saturating_add(source_column.saturating_mul(4));
            let target = row.saturating_add(column.saturating_mul(4));
            if let (Some(value), Some(slot)) =
                (original.get(source).copied(), state.get_mut(target))
            {
                *slot = value;
            }
        }
    }
}

fn inv_mix_columns(state: &mut [u8; BLOCK_SIZE])
{
    for column in 0..4usize
    {
        let base = column.saturating_mul(4);
        let a0 = state.get(base).copied().unwrap_or(0);
        let a1 = state.get(base.saturating_add(1)).copied().unwrap_or(0);
        let a2 = state.get(base.saturating_add(2)).copied().unwrap_or(0);
        let a3 = state.get(base.saturating_add(3)).copied().unwrap_or(0);
        let values = [
            gf_mul(a0, 14) ^ gf_mul(a1, 11) ^ gf_mul(a2, 13) ^ gf_mul(a3, 9),
            gf_mul(a0, 9) ^ gf_mul(a1, 14) ^ gf_mul(a2, 11) ^ gf_mul(a3, 13),
            gf_mul(a0, 13) ^ gf_mul(a1, 9) ^ gf_mul(a2, 14) ^ gf_mul(a3, 11),
            gf_mul(a0, 11) ^ gf_mul(a1, 13) ^ gf_mul(a2, 9) ^ gf_mul(a3, 14),
        ];
        for (offset, value) in values.iter().enumerate()
        {
            if let Some(slot) = state.get_mut(base.saturating_add(offset))
            {
                *slot = *value;
            }
        }
    }
}

#[cfg(test)]
pub(super) fn encrypt_block(
    round_keys: &[[u8; BLOCK_SIZE]; ROUNDS + 1],
    block: [u8; BLOCK_SIZE],
) -> [u8; BLOCK_SIZE]
{
    let mut state = block;
    add_round_key(&mut state, round_keys.first());
    for round in 1..ROUNDS
    {
        sub_bytes(&mut state);
        shift_rows(&mut state);
        mix_columns(&mut state);
        add_round_key(&mut state, round_keys.get(round));
    }
    sub_bytes(&mut state);
    shift_rows(&mut state);
    add_round_key(&mut state, round_keys.get(ROUNDS));
    return state;
}

#[cfg(test)]
fn sub_bytes(state: &mut [u8; BLOCK_SIZE])
{
    for slot in state.iter_mut()
    {
        *slot = SBOX.get(usize::from(*slot)).copied().unwrap_or(0);
    }
}

#[cfg(test)]
fn shift_rows(state: &mut [u8; BLOCK_SIZE])
{
    let original = *state;
    for row in 1..4usize
    {
        for column in 0..4usize
        {
            let source_column = column.saturating_add(row).rem_euclid(4);
            let source = row.saturating_add(source_column.saturating_mul(4));
            let target = row.saturating_add(column.saturating_mul(4));
            if let (Some(value), Some(slot)) =
                (original.get(source).copied(), state.get_mut(target))
            {
                *slot = value;
            }
        }
    }
}

#[cfg(test)]
fn mix_columns(state: &mut [u8; BLOCK_SIZE])
{
    for column in 0..4usize
    {
        let base = column.saturating_mul(4);
        let a0 = state.get(base).copied().unwrap_or(0);
        let a1 = state.get(base.saturating_add(1)).copied().unwrap_or(0);
        let a2 = state.get(base.saturating_add(2)).copied().unwrap_or(0);
        let a3 = state.get(base.saturating_add(3)).copied().unwrap_or(0);
        let values = [
            gf_mul(a0, 2) ^ gf_mul(a1, 3) ^ a2 ^ a3,
            a0 ^ gf_mul(a1, 2) ^ gf_mul(a2, 3) ^ a3,
            a0 ^ a1 ^ gf_mul(a2, 2) ^ gf_mul(a3, 3),
            gf_mul(a0, 3) ^ a1 ^ a2 ^ gf_mul(a3, 2),
        ];
        for (offset, value) in values.iter().enumerate()
        {
            if let Some(slot) = state.get_mut(base.saturating_add(offset))
            {
                *slot = *value;
            }
        }
    }
}

fn gf_mul(value: u8, factor: u8) -> u8
{
    let mut result = 0u8;
    let mut multiplier = factor;
    let mut base = value;
    while multiplier != 0
    {
        if multiplier & 1 != 0
        {
            result ^= base;
        }
        base = xtime_byte(base);
        multiplier >>= 1;
    }
    return result;
}

fn xtime_byte(value: u8) -> u8
{
    let doubled = value.wrapping_shl(1);
    if value & 0x80 != 0
    {
        return doubled ^ 0x1b;
    }
    return doubled;
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn aes256_ecb_matches_the_nist_vector_and_round_trips()
    {
        let mut key = [0u8; 32];
        for (index, slot) in key.iter_mut().enumerate()
        {
            *slot = u8::try_from(index).expect("index fits");
        }
        let mut plain = [0u8; 16];
        for (index, slot) in plain.iter_mut().enumerate()
        {
            *slot = u8::try_from(index.saturating_mul(0x11)).expect("value fits");
        }
        let round_keys = expand_key(&key);
        let cipher = encrypt_block(&round_keys, plain);
        assert_eq!(
            cipher,
            [
                0x8e, 0xa2, 0xb7, 0xca, 0x51, 0x67, 0x45, 0xbf,
                0xea, 0xfc, 0x49, 0x90, 0x4b, 0x49, 0x60, 0x89,
            ]
        );
        assert_eq!(decrypt_block(&round_keys, cipher), plain);
    }
}
