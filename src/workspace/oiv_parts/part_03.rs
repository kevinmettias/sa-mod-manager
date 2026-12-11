
#[cfg(test)]
mod oiv_inspect_tests
{
    use super::*;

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
        let assembly = parse_oiv_assembly(ASSEMBLY);
        assert_eq!(assembly.name.as_deref(), Some("Realistic Euphoria Reactions"));
        assert_eq!(assembly.version.as_deref(), Some("1.1"));
        assert_eq!(assembly.author.as_deref(), Some("ChrisPy"));
        assert_eq!(assembly.targets.len(), SAMPLE_TARGET_COUNT);
        assert_eq!(assembly.targets[0].archive, "update/update.rpf");
        assert_eq!(assembly.targets[0].source, "tune/physicstasks.ymt");
        assert_eq!(
            assembly.targets[0].destination,
            "x64/data/tune/physicstasks.ymt"
        );
        assert_eq!(assembly.targets[THIRD_TARGET_INDEX].archive, "common.rpf");
        assert_eq!(assembly.targets[THIRD_TARGET_INDEX].destination, "data/pedbounds.xml");
    }

    #[test]
    fn a_loose_add_writes_a_bare_destination()
    {
        let assembly = parse_oiv_assembly(
            r#"<package><content><add source="QuantV.asi">QuantV.asi</add></content></package>"#,
        );
        assert_eq!(assembly.targets.len(), 1);
        assert_eq!(
            oiv_target_label(&assembly.targets[0].archive, &assembly.targets[0].destination),
            "QuantV.asi"
        );
        assert_eq!(
            oiv_target_label("update/update.rpf", "common/data/ai/weapons.meta"),
            "update/update.rpf::common/data/ai/weapons.meta"
        );
    }

    #[test]
    fn a_self_closing_add_needs_no_destination()
    {
        let assembly = parse_oiv_assembly(
            r#"<archive path="common.rpf"><add source="x.meta"/></archive>"#,
        );
        assert!(assembly.targets.is_empty());
    }

    #[test]
    fn entities_are_decoded_in_paths_and_metadata()
    {
        let assembly = parse_oiv_assembly(
            r#"<package><metadata><name>Tom &amp; Jerry</name></metadata><content><add source="sounds\Drum &amp; Bass\hit.wav">\data\Drum &amp; Bass\hit.wav</add></content></package>"#,
        );
        assert_eq!(assembly.name.as_deref(), Some("Tom & Jerry"));
        assert_eq!(assembly.targets.len(), 1);
        assert_eq!(assembly.targets[0].source, "sounds/Drum & Bass/hit.wav");
        assert_eq!(
            assembly.targets[0].destination,
            "data/Drum & Bass/hit.wav"
        );
    }
}
