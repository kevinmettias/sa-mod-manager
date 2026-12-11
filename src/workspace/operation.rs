//! Typed package operations for AI and storefront callers.
//!
//! An operation records the phases a consequential package action passes
//! through: inspection, proposal, preview, validation, authorization,
//! execution and verification. The proposal binds the exact update plan by a
//! content digest; authorization names that digest; execution can only begin
//! from an authorized operation whose plan is still byte-identical; and
//! verification records the terminal outcome rather than assuming success.
//!
//! This is a bounded adapter over the existing update-plan engine, not a second
//! executor: `update apply` remains the thing that mutates the library.
include!("operation_parts/part_01.rs");
include!("operation_parts/part_02.rs");
include!("operation_parts/part_03.rs");
include!("operation_parts/part_04.rs");
include!("operation_parts/part_05.rs");
include!("operation_parts/part_06.rs");
