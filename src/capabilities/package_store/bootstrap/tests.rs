use super::*;
use crate::prelude::FixtureValue;
use crate::test_support::{remove_fixture_tree, test_fixture_root};

#[test]
fn a_strategy_of_the_package_needs_no_fixed_checks()
{
    let fixture = test_fixture_root("bootstrap-own-strategy");
    let path = fixture.join("bootstrap.toml");
    fs::write(&path, "strategy = \"my-checks\"\n").fixture("write the policy");
    let spec = parse_bootstrap_spec(&path).fixture("the package's own strategy checks the game");
    assert!(spec.checks.is_empty());

    fs::write(&path, "strategy = \"verification-rules\"\n").fixture("write the policy again");
    let refused = parse_bootstrap_spec(&path).expect_err("the fixed strategy has nothing to check");
    assert!(refused.contains("[[check]]"), "{refused}");
    remove_fixture_tree(&fixture);
}
