//! Tests of reading assembly.xml: metadata, install targets, nested and loose adds, and entity decoding.

use crate::assembly_reading::parse_assembly;
use crate::xml_entities::{xml_escape, xml_unescape};
use serde_json::json;

const SAMPLE_TARGET_COUNT: usize = 3;
const THIRD_TARGET_INDEX: usize = 2;

const ASSEMBLY: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<package version="2.0" id="{E875303D}" target="Five">
<metadata>
<name>Realistic Euphoria Reactions</name>
<version>
<major>1</major>
<minor>1</minor>
<tag>Stable</tag>
</version>
<author>
<displayName>ChrisPy</displayName>
</author>
<description><![CDATA[Thanks <for> downloading!]]></description>
</metadata>
<content>
<archive path="update\update.rpf" createIfNotExist="True" type="RPF7">
<add source="tune\physicstasks.ymt">\x64\data\tune\physicstasks.ymt</add>
</archive>
<archive path="common.rpf" createIfNotExist="True" type="RPF7">
<add source="common\pedhealth.meta">\data\pedhealth.meta</add>
<add source="common\pedbounds.xml">\data\pedbounds.xml</add>
</archive>
</content>
</package>"#;

#[test]
fn an_assembly_lists_metadata_and_install_targets()
{
    let assembly = parse_assembly(ASSEMBLY);
    assert_eq!(assembly.name.as_deref(), Some("Realistic Euphoria Reactions"));
    assert_eq!(assembly.version.as_deref(), Some("1.1")); // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
    assert_eq!(assembly.author.as_deref(), Some("ChrisPy"));
    assert_eq!(assembly.targets.len(), SAMPLE_TARGET_COUNT);
    let first = assembly.targets.first().expect("the update.rpf target");
    assert_eq!(first.archive, "update/update.rpf");
    assert_eq!(first.source, "tune/physicstasks.ymt");
    assert_eq!(
        first.destination,
        "x64/data/tune/physicstasks.ymt"
    );
    let third = assembly.targets.get(THIRD_TARGET_INDEX).expect("the pedbounds.xml target");
    assert_eq!(third.archive, "common.rpf");
    assert_eq!(third.destination, "data/pedbounds.xml");
}

#[test]
fn a_loose_add_writes_a_bare_destination()
{
    let assembly = parse_assembly(
        r#"<package><content><add source="QuantV.asi">QuantV.asi</add></content></package>"#,
    );
    assert_eq!(assembly.targets.len(), 1);
    let loose = assembly.targets.first().expect("the loose target");
    assert_eq!((loose.archive.as_str(), loose.destination.as_str()), ("", "QuantV.asi"));
}

const NESTED_ARCHIVE_TARGETS: usize = 2;
#[test]
fn a_nested_archive_keeps_the_archive_it_sits_in()
{
    // Base-game replacements nest one archive inside another. Opening
    // the inner one replaced the outer path and closing it forgot the
    // outer archive, so the inner target lost its `update/update.rpf`
    // prefix and the next add read as a loose game file.
    let assembly = parse_assembly(
        r#"<archive path="update\update.rpf"><archive path="x64\data\lang\americanrel.rpf"><add source="g">global.gxt2</add></archive><add source="h">common\data\handling.meta</add></archive>"#,
    );
    assert_eq!(assembly.targets.len(), NESTED_ARCHIVE_TARGETS);
    let inner = assembly.targets.first().expect("the inner archive's target");
    assert_eq!(
        (inner.archive.as_str(), inner.destination.as_str()),
        ("update/update.rpf/x64/data/lang/americanrel.rpf", "global.gxt2")
    );
    let outer = assembly.targets.get(1).expect("the outer archive's target");
    assert_eq!(
        (outer.archive.as_str(), outer.destination.as_str()),
        ("update/update.rpf", "common/data/handling.meta")
    );
}

#[test]
fn a_self_closing_add_needs_no_destination()
{
    let assembly = parse_assembly(
        r#"<archive path="common.rpf"><add source="x.meta"/></archive>"#,
    );
    assert!(assembly.targets.is_empty());
}

#[test]
fn entities_are_decoded_in_paths_and_metadata()
{
    let assembly = parse_assembly(
        r#"<package><metadata><name>Tom &amp; Jerry</name></metadata><content><add source="sounds\Drum &amp; Bass\hit.wav">\data\Drum &amp; Bass\hit.wav</add></content></package>"#,
    );
    assert_eq!(assembly.name.as_deref(), Some("Tom & Jerry"));
    assert_eq!(assembly.targets.len(), 1);
    let target = assembly.targets.first().expect("one target");
    assert_eq!(target.source, "sounds/Drum & Bass/hit.wav");
    assert_eq!(
        target.destination,
        "data/Drum & Bass/hit.wav"
    );
}

#[test]
fn xml_escapes_file_names()
{
    assert_eq!(xml_escape("a&b<c>\"d\""), "a&amp;b&lt;c&gt;&quot;d&quot;");
    assert_eq!(
        xml_unescape("a&amp;b&lt;c&gt;&quot;d&quot;"),
        "a&b<c>\"d\""
    );
    // One level only: a doubly escaped ampersand stays a literal sequence.
    assert_eq!(xml_unescape("&amp;amp;"), "&amp;");
}

#[test]
fn a_new_package_names_every_file_it_adds()
{
    let answer = crate::answer(&json!({
        "operation": "tool_package",
        "action": "write",
        "target": "GTAIV",
        "game_name": "GTA IV",
        "archive": "update/update.rpf",
        "destination": "common/data/",
        "additions": [{ "source": "files/a&b.wdr", "destination": "common/data/a&b.wdr" }],
    }));
    let text = |name: &str| -> String {
        return answer
            .get("files")
            .and_then(serde_json::Value::as_array)
            .into_iter()
            .flatten()
            .find(|file| return file.get("name").and_then(serde_json::Value::as_str) == Some(name))
            .and_then(|file| return file.get("text").and_then(serde_json::Value::as_str))
            .expect("the package has this file")
            .to_string();
    };
    let assembly = parse_assembly(&text("assembly.xml"));
    let target = assembly.targets.first().expect("one target");
    assert_eq!(target.archive, "update/update.rpf");
    assert_eq!(target.source, "files/a&b.wdr");
    assert_eq!(target.destination, "common/data/a&b.wdr");
    assert!(text("README.txt").contains("edit mode for GTA IV"));
    assert!(text("plan.json").contains("\"destination\": \"common/data/\""));
}
