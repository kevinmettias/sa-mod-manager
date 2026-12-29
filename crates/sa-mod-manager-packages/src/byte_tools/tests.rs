use super::*;

fn tool(more: &str) -> Result<Vec<ByteTool>, AppError>
{
    return parse_byte_tools(&format!("[[tool]]\nid = \"one\"\nname = \"One\"\nprograms = ['C:\\one.exe']\n{more}\n"));
}

fn arguments(tool: &ByteTool, opening: &Opening<'_>) -> Vec<String>
{
    return tool.arguments(opening).expect("it opens that");
}

#[test]
fn a_tool_is_told_the_place_the_stretch_and_the_template_in_its_own_words()
{
    let tools = tool(
        "file = ['{file}']\nplace = ['-goto:{place}']\nselection = ['-select:{place}:{length}', '{last}']\ntemplate = ['-t', '{template}', '{template_name}']\ntemplate_format = 'bt'",
    ).expect("the tool is right");
    let file = Path::new("C:/a {place}.bin");
    let whole = Opening { file: Some(file), ..Opening::default() };
    assert_eq!(arguments(&tools[0], &whole), ["C:/a {place}.bin"], "braces in the name of the file stay");
    assert_eq!(arguments(&tools[0], &Opening { place: Some(0x1F0), ..whole })[1..], ["-goto:0x1F0"]);
    assert_eq!(arguments(&tools[0], &Opening { place: Some(0x1F0), length: Some(4), ..whole })[1..], ["-select:0x1F0:4", "0x1F3"]);
    let template = Opening { template: Some(Path::new("templates/save.bt")), ..whole };
    assert_eq!(arguments(&tools[0], &template)[1..], ["-t", "templates/save.bt", "save.bt"]);
    assert!(tools[0].arguments(&Opening { table: Some(file), ..Opening::default() }).is_err(), "it opens no tables");
}

#[test]
fn a_tool_that_cannot_be_told_a_place_still_opens_the_file()
{
    let tools = tool("file = ['{file}']").expect("the tool is right");
    assert!(!tools[0].goes_to_places());
    let opening = Opening { file: Some(Path::new("a.bin")), place: Some(16), length: Some(4), ..Opening::default() };
    assert_eq!(arguments(&tools[0], &opening), ["a.bin"]);
}

#[test]
fn a_mistake_in_a_tool_is_named()
{
    let refused = |more: &str| return tool(more).expect_err("it is wrong").to_string();
    assert!(refused("").contains("opens neither"));
    assert!(refused("file = ['{fil}']").contains("`{fil}` is not filled in"));
    assert!(refused("file = ['{file}']\ntemplate = ['{template}']").contains("template_format"));
    assert!(refused("file = ['{file}']\ntemplate = ['{template}']\ntemplate_format = 'txt'").contains("hexpat and bt"));
    assert!(refused("file = ['{file}']\nopens = 1").contains("opens"));
}

#[test]
fn the_tools_that_come_with_the_manager_are_right()
{
    let tools = byte_tools().expect("they can be read");
    assert!(tools.iter().any(|tool| return tool.goes_to_places() && tool.template_format.is_some()));
    assert!(tools.iter().any(|tool| return !tool.table.is_empty()));
}
