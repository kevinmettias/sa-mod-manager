//! Tests that the environment item requires isolation, freshness and a recipe digest.

use super::*;

#[test]
fn environment_gate_requires_isolation_freshness_and_a_recipe()
{
    assert_eq!(
        environment_gate_status(EnvironmentGateFacts { isolated: true, stale: false, has_recipe: true }),
        GateStatus::Ok
    );
    assert_eq!(
        environment_gate_status(EnvironmentGateFacts { isolated: false, stale: false, has_recipe: true }),
        GateStatus::Attention,
        "hardlinked storage is not a write barrier"
    );
    assert_eq!(
        environment_gate_status(EnvironmentGateFacts { isolated: true, stale: true, has_recipe: true }),
        GateStatus::Attention,
        "a stale environment is not reproducible"
    );
    assert_eq!(
        environment_gate_status(EnvironmentGateFacts { isolated: true, stale: false, has_recipe: false }),
        GateStatus::Attention,
        "without a recipe digest the build cannot be compared"
    );
}
