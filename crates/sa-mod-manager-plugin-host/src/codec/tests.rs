use super::*;

fn codec(contract: &str) -> Codec<'_>
{
    return Codec { id: "seventh.items", module: Path::new("absent.wasm"), contract, kept_in: None, install_root: Path::new(".") };
}

#[test]
fn a_module_for_another_contract_is_refused_before_it_is_opened()
{
    let refused = codec("2.0").item_names("items.dat", "prefix").expect_err("a newer major version").to_string();
    assert!(refused.contains("contract `2.0` is not supported"), "{refused}");
    let missing = codec("1.0").item_names("items.dat", "prefix").expect_err("no such module").to_string();
    assert!(missing.contains("absent.wasm"), "{missing}");
}

#[test]
fn item_names_are_pairs()
{
    let names = codec("1.0").item_names_in(r#"{"items":[["key","Name"]]}"#);
    assert_eq!(names, Ok(Some(vec![("key".to_string(), "Name".to_string())])));
    assert_eq!(codec("1.0").item_names_in(r#"{"items":null}"#), Ok(None));
    let error = codec("1.0").item_names_in(r#"{"items":"not pairs"}"#).expect_err("refused").to_string();
    assert!(error.contains("codec `seventh.items`") && error.contains("invalid response"), "{error}");
}

#[test]
fn marker_positions_keep_their_ids_and_an_empty_answer_is_refused()
{
    let parse = |text: &str| return codec("1.0").marker_positions_in(text);
    let at = |id: Option<&str>, world| {
        return MarkerPosition { id: id.map(str::to_string), world, height: None, end: None, choice: None, name: None, note: None };
    };
    assert_eq!(
        parse(r#"{"positions":[[1.5,2.5],[3,4]]}"#),
        Ok(Some(vec![at(None, [1.5, 2.5]), at(None, [3.0, 4.0])]))
    );
    assert_eq!(
        parse(r#"{"positions":[[1.5,2.5]],"ids":["spot"]}"#),
        Ok(Some(vec![at(Some("spot"), [1.5, 2.5])]))
    );
    assert_eq!(
        parse(r#"{"positions":[[1,2],[3,4]],"ends":[[5,6],null]}"#),
        Ok(Some(vec![MarkerPosition { end: Some([5.0, 6.0]), ..at(None, [1.0, 2.0]) }, at(None, [3.0, 4.0])]))
    );
    assert_eq!(
        parse(r#"{"positions":[[1,2],[3,4]],"heights":[null,-7.5]}"#),
        Ok(Some(vec![at(None, [1.0, 2.0]), MarkerPosition { height: Some(-7.5), ..at(None, [3.0, 4.0]) }]))
    );
    assert_eq!(
        parse(r#"{"positions":[[1,2],[3,4]],"names":["Bar",null],"notes":[null,"Open at night"]}"#),
        Ok(Some(vec![
            MarkerPosition { name: Some("Bar".to_string()), ..at(None, [1.0, 2.0]) },
            MarkerPosition { note: Some("Open at night".to_string()), ..at(None, [3.0, 4.0]) },
        ]))
    );
    assert_eq!(parse(r#"{"positions":null}"#), Ok(None));
    for (text, reason) in [
        (r#"{"positions":[]}"#, "found no positions"),
        (r#"{"positions":[[1,2]],"names":[]}"#, "0 names do not fit 1 positions"),
        (r#"{"positions":[[1,2]],"notes":[" "]}"#, "one of the notes is empty"),
        (r#"{"positions":[[1,2]],"ids":[]}"#, "0 ids do not fit 1 positions"),
        (r#"{"positions":[[1,2]],"ends":[]}"#, "0 ends do not fit 1 positions"),
        (r#"{"positions":[[1,2]],"heights":[3,4]}"#, "2 heights do not fit 1 positions"),
    ]
    {
        let error = parse(text).expect_err("refused").to_string();
        assert!(error.contains(reason), "{text}: {error}");
    }
}

#[test]
fn choices_number_the_places_of_one_item()
{
    let parse = |text: &str| return codec("1.0").marker_positions_in(text);
    let at = |world, choice| return MarkerPosition { id: Some("ann".to_string()), world, height: None, end: None, choice, name: None, note: None };
    assert_eq!(
        parse(r#"{"positions":[[1,2],[3,4]],"ids":["ann","ann"],"choices":[null,7]}"#),
        Ok(Some(vec![at([1.0, 2.0], None), at([3.0, 4.0], Some(7))]))
    );
    for (text, reason) in [
        (r#"{"positions":[[1,2]],"ids":["ann"],"choices":[]}"#, "0 choices do not fit 1 positions"),
        (r#"{"positions":[[1,2]],"choices":[1]}"#, "choices need ids"),
        (r#"{"positions":[[1,2],[3,4]],"ids":["ann","ann"],"choices":[1,1]}"#, "`ann` has number 1 twice"),
        (r#"{"positions":[[1,2],[3,4]],"ids":["ann","ann"],"choices":[null,null]}"#, "`ann` has a place without a number twice"),
    ]
    {
        let error = parse(text).expect_err("refused").to_string();
        assert!(error.contains(reason), "{text}: {error}");
    }
}

#[test]
fn areas_are_named_polygons_and_an_empty_answer_is_refused()
{
    let parse = |text: &str| return codec("1.0").areas_in(text);
    assert_eq!(
        parse(r#"{"areas":[{"name":"Harbour","outline":[[0,0],[4,0],[0,4.5]]}]}"#),
        Ok(Some(vec![NamedArea { name: "Harbour".to_string(), region: None, outline: vec![[0.0, 0.0], [4.0, 0.0], [0.0, 4.5]] }]))
    );
    assert_eq!(parse(r#"{"areas":null}"#), Ok(None));
    for (text, reason) in [
        (r#"{"areas":[]}"#, "found no areas"),
        (r#"{"areas":[{"name":" ","outline":[[0,0],[4,0],[0,4]]}]}"#, "no name"),
        (r#"{"areas":[{"name":"Line","outline":[[0,0],[4,0]]}]}"#, "`Line` is no polygon"),
    ]
    {
        let error = parse(text).expect_err("refused").to_string();
        assert!(error.contains(reason), "{text}: {error}");
    }
}

#[test]
fn roads_are_lines_between_numbered_crossings()
{
    let parse = |text: &str| return codec("1.0").roads_in(text);
    assert_eq!(
        parse(r#"{"roads":[{"ends":[0,1],"kind":"highway","one_way":true,"line":[[0,0],[4,0.5]]},{"ends":[1,0],"kind":"lane","line":[[4,0.5],[0,0]]}]}"#),
        Ok(Some(vec![
            Road { ends: [0, 1], kind: RoadKind::Highway, one_way: true, line: vec![[0.0, 0.0], [4.0, 0.5]] },
            Road { ends: [1, 0], kind: RoadKind::Lane, one_way: false, line: vec![[4.0, 0.5], [0.0, 0.0]] },
        ]))
    );
    assert_eq!(parse(r#"{"roads":null}"#), Ok(None));
    for (text, reason) in [
        (r#"{"roads":[]}"#, "found no roads"),
        (r#"{"roads":[{"ends":[3,4],"kind":"street","line":[[0,0]]}]}"#, "from 3 to 4 is no line"),
        (r#"{"roads":[{"ends":[3,4],"kind":"river","line":[[0,0],[1,1]]}]}"#, "river"),
    ]
    {
        let error = parse(text).expect_err("refused").to_string();
        assert!(error.contains(reason), "{text}: {error}");
    }
}
