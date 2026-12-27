//! The local contract every typed selection enum holds: stable ids, unique ids, validated
//! resolution, human-readable display and a wire form that matches the persisted id.

use super::*;
use crate::model::{
    AdoptStyle, CompatRuleFixKind, CompatRuleKind, HazardRuleKind, RuntimeCapability, Severity,
};
use serde::de::DeserializeOwned;

fn assert_selection_contract<T>()
where
    T: Copy + PartialEq + Eq + std::fmt::Debug + std::fmt::Display + Serialize + DeserializeOwned,
{
}

macro_rules! selection_contract {
    ($ty:ty) => {{
        let all: &[$ty] = &<$ty>::ALL;
        assert!(!all.is_empty(), "{} has no variants", stringify!($ty));
        let mut ids = std::collections::BTreeSet::new();
        for value in all
        {
            let id = value.id();
            assert!(!id.is_empty(), "{} has an empty id", stringify!($ty));
            assert!(ids.insert(id.to_string()), "{} repeats id `{id}`", stringify!($ty));
            assert_eq!(
                <$ty>::from_id(id),
                Some(*value),
                "{}::from_id({id:?}) resolves back",
                stringify!($ty)
            );
            assert_eq!(value.to_string(), id, "{} Display matches id", stringify!($ty));
            let encoded = serde_json::to_string(value).expect("selection serializes");
            assert_eq!(
                encoded,
                format!("\"{id}\""),
                "{} serde wire form matches id",
                stringify!($ty)
            );
            let decoded: $ty = serde_json::from_str(&encoded).expect("selection deserializes");
            assert_eq!(decoded, *value, "{} serde round trip", stringify!($ty));
        }
        let _ = assert_selection_contract::<$ty>;
    }};
}

#[test]
fn every_selection_enum_has_a_consistent_id_and_wire_contract()
{
    selection_contract!(Severity);
    selection_contract!(AdoptStyle);
    selection_contract!(RuntimeCapability);
    selection_contract!(HazardRuleKind);
    selection_contract!(CompatRuleKind);
    selection_contract!(CompatRuleFixKind);
    selection_contract!(CowEntryKind);
    selection_contract!(CowBuildPhase);
    selection_contract!(DeployEventKind);
    selection_contract!(UpdateSourceKind);
    selection_contract!(UpdatePolicyMode);
    selection_contract!(ReadmeOrderKind);
    selection_contract!(GameCompatMode);
    selection_contract!(GameCompatOrigin);
    selection_contract!(ReviewState);
    selection_contract!(VersionScheme);
    selection_contract!(DeclaredDependencyKind);
    selection_contract!(MetadataFormat);
    selection_contract!(StrategyConcern);
    selection_contract!(crate::model::ViewerGrouping);
    selection_contract!(crate::model::ViewerBadge);
    selection_contract!(crate::model::ViewerColumnKind);
    selection_contract!(PackageShapeRuleKind);
}

#[test]
fn legacy_wire_spellings_still_deserialize()
{
    assert_eq!(
        serde_json::from_str::<UpdatePolicyMode>("\"ignored\"").expect("legacy pinned alias"),
        UpdatePolicyMode::Pinned
    );
    assert_eq!(
        serde_json::from_str::<VersionScheme>("\"manual\"").expect("manual scheme"),
        VersionScheme::Manual
    );
    assert_eq!(
        serde_json::from_str::<crate::model::PackageShape>("\"modloader-archive-root\"")
            .expect("modloader shape"),
        crate::model::PackageShape::ModLoaderArchiveRoot
    );
}
