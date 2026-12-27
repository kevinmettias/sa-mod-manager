use crate::prelude::*;

pub struct Summary
{
    pub count: usize,
    pub total_bytes: u64,
    pub(crate) by_kind: BTreeMap<String, usize>,
}
