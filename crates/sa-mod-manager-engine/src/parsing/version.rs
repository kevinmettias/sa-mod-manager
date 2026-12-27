//! Dependency version predicates.
//!
//! Package metadata states what a dependency must satisfy: Fabric uses
//! predicates such as `>=1.2 <1.4`, `~1.2`, `^0.2.3`, `1.2.x` or `a || b`, and
//! Forge/NeoForge use Maven ranges such as `[1.20,1.21)`. This module answers
//! one question — does a provider's declared version satisfy the predicate —
//! and answers `None` when either side is a shape it does not understand, so an
//! unrecognised expression is never mistaken for a satisfied or violated one.

mod requirement;
mod maven_range;
mod predicate_term;
mod numeric_components;
mod release_order;
mod release_label;
mod semver;
mod scheme;
mod calendar_date;

pub(crate) use self::requirement::version_satisfies;
use self::maven_range::{is_maven_range, maven_range_satisfied};
use self::predicate_term::term_satisfied;
use self::numeric_components::{compare_versions, parse_version};
pub(crate) use self::release_order::{VersionRelation, version_relation};
#[cfg(test)]
pub(crate) use self::release_order::{compare_release_versions, compare_versions_text};
use self::release_label::normalize_release;
use self::semver::compare_semver;
pub(crate) use self::scheme::{VersionScheme, infer_version_scheme, version_scheme_from_label};
use self::calendar_date::{CALVER_COMPONENTS, MIN_CALENDAR_YEAR, is_date_not_year_first};

#[cfg(test)]
mod tests;
