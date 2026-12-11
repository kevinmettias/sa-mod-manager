//! Format-aware inspection of linked experiment artifacts.
//!
//! A linked artifact is evidence only if its bytes are what its provider and
//! format claim. This module validates the two formats the manager currently
//! understands:
//!
//! - an Input Lab / XVPE capture trace, in the canonical XVPE
//!   `xvpe-trainer-capture::InputTrace` shape (`profile`, `arrivals`, optional
//!   `sticks`, `triggers`, `pointers`, `clicks`) as TOML or JSON. The canonical
//!   crate is an application crate in the XVPE workspace and is not published,
//!   so the manager validates the documented wire shape rather than linking it;
//! - an emulator save state, identified by its declared format or extension,
//!   with structural bounds. The manager never claims to parse a third-party
//!   machine-state layout it has no contract for.
//!
//! Anything else is an opaque artifact: hashed and allowed, with a note that no
//! format validation was performed. A declared format that fails validation is
//! refused, so an artifact cannot quietly claim to be a trace it is not.
include!("artifact_inspect_parts/part_01.rs");
include!("artifact_inspect_parts/part_02.rs");
include!("artifact_inspect_parts/part_03.rs");
