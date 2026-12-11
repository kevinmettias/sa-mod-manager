
    fn reference_fowler_noll_vo_hash(bytes: &[u8]) -> String
    {
        let mut hash = FNV_OFFSET_BASIS;
        for &byte in bytes
        {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(FNV_PRIME);
        }
        return format!("fnv64:{hash:016x}");
    }
