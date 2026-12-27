//! The JOOAT ("one at a time") hash GTA V uses for checksums and names.

pub(crate) fn jooat_update(mut state: u32, bytes: &[u8]) -> u32
{
    for byte in bytes
    {
        let signed = i8::from_ne_bytes([*byte]);
        let delta = u32::from_ne_bytes(i32::from(signed).to_ne_bytes());
        state = state.wrapping_add(delta);
        state = state.wrapping_add(state.wrapping_shl(10));
        state ^= state >> 6;
    }
    return state;
}

pub(crate) fn jooat_digest(mut state: u32) -> u32
{
    state = state.wrapping_add(state.wrapping_shl(3));
    state ^= state >> 11;
    state = state.wrapping_add(state.wrapping_shl(15));
    return state;
}

/// The hash of a script save member name, which keeps its letter case.
pub(crate) fn member_hash(name: &str) -> u32
{
    return jooat_digest(jooat_update(0, name.as_bytes()));
}

/// The hash of the name of a stat or a weapon, which is taken over the
/// lower-case name.
pub(crate) fn stat_hash(name: &str) -> u32
{
    return member_hash(&name.to_ascii_lowercase());
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn names_hash_to_the_values_real_saves_store()
    {
        assert_eq!(member_hash("fSaveVersion"), 0x2f9e_e305);
        assert_eq!(member_hash("COMP_PERCENT_SAVED_ARRAY"), 0x866c_e621);
        assert_eq!(stat_hash("TOTAL_PROGRESS_MADE"), 0x486c_dcff);
        assert_eq!(stat_hash("USJS_COMPLETED_MASK"), 0xaae2_a953);
    }
}
