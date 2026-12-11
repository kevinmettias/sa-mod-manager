//! Package discovery over a local source directory.
//!
//! The update system answers "is an installed package newer?". This module
//! answers "what packages are available here?" for a folder of archives or
//! extracted packages, using the same analysis and refusals as import. It is a
//! provider-neutral starting point: a network provider can return the same
//! entries later without changing the review surface.
include!("storefront_parts/part_01.rs");
include!("storefront_parts/part_02.rs");
include!("storefront_parts/part_03.rs");
include!("storefront_parts/part_04.rs");
