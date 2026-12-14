mod covered_operations;
mod enclosing_split;
mod option_collision;
mod placement;

pub(crate) use self::covered_operations::collapse_covered_operations;
pub(crate) use self::enclosing_split::split_enclosing_operations;
pub(crate) use self::option_collision::{option_collision_message, selected_option_collisions};
use self::placement::{operation_placements, operation_source_key, operation_target_key};

#[cfg(test)]
mod tests;
