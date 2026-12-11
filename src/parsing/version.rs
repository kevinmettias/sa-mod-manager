//! Dependency version predicates.
//!
//! Package metadata states what a dependency must satisfy: Fabric uses
//! predicates such as `>=1.2 <1.4`, `~1.2`, `^0.2.3`, `1.2.x` or `a || b`, and
//! Forge/NeoForge use Maven ranges such as `[1.20,1.21)`. This module answers
//! one question — does a provider's declared version satisfy the predicate —
//! and answers `None` when either side is a shape it does not understand, so an
//! unrecognised expression is never mistaken for a satisfied or violated one.
include!("version_parts/part_01.rs");
include!("version_parts/part_02.rs");
