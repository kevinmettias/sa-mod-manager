//! What packages say about tools that work beside a game: graphics overlays, and tools that apply
//! packages of their own.

use super::*;

fn with_file<Answer>(name: &str, text: &str, read: impl Fn(&Path) -> Answer) -> Answer
{
    let root = temp_root("tool-files");
    let file = root.join(name);
    fs::create_dir_all(&root).expect("create fixture");
    fs::write(&file, text).expect("write fixture");
    let answer = read(&file);
    fs::remove_dir_all(&root).expect("remove fixture");
    return answer;
}

#[test]
fn an_overlay_is_known_by_the_files_its_package_names()
{
    let text = "[[overlay]]\nname = \"Skypaint\"\nsettings_files = [\"Skypaint.ini\"]\nfile_prefix = \"sky\"\nfile_extensions = [\".FX\"]\nshader_folder = \"sky-shaders\"\nshader_extensions = [\"fx\"]\n";
    let overlays = with_file("graphics-overlays.toml", text, parse_graphics_overlays).expect("the file is valid");
    let overlay = overlays.first().expect("one overlay");
    assert!(overlay.has_file("SKYPAINT.INI"), "a settings file by name");
    assert!(overlay.has_file("skybloom.fx"), "a file by its beginning and extension");
    assert!(!overlay.has_file("skybloom.dll") && !overlay.has_file("bloom.fx") && !overlay.has_file("sky"));
    let shaders = overlay.shaders.as_ref().expect("a shader folder");
    assert!(shaders.has_shader("Shaders/Blur.FX") && !shaders.has_shader("Shaders/blur.txt"));
}

#[test]
fn an_overlay_with_half_of_a_pair_is_refused()
{
    for wrong in [
        "[[overlay]]\nname = \"S\"\nfile_prefix = \"sky\"\n",
        "[[overlay]]\nname = \"S\"\nfile_extensions = [\"fx\"]\n",
        "[[overlay]]\nname = \"S\"\nshader_folder = \"shaders\"\n",
        "[[overlay]]\nname = \"S\"\nshader_extensions = [\"fx\"]\n",
        "[[overlay]]\nname = \"S\"\nfolder = \"../outside\"\n",
        "",
    ]
    {
        assert!(with_file("graphics-overlays.toml", wrong, parse_graphics_overlays).is_err(), "{wrong}");
    }
}

#[test]
fn a_tool_package_needs_a_module_that_knows_its_format()
{
    let text = "[package]\ntool = \"Editor\"\nextension = \".SAE\"\nmanifest = \"manifest.json\"\ncontent_folder = \"files\"\n";
    let reason = with_file("tool-package.toml", text, |file| return parse_tool_package_spec(file, &[]))
        .expect_err("nothing reads the format");
    assert!(reason.contains("`tool_package`"), "{reason}");
    let plugin = ExternalPluginSpec {
        id: CodecId::parse("editor.format").expect("a plugin id"),
        module: "editor.wasm".to_string(),
        contract: "1.0".to_string(),
        operations: vec!["tool_package".to_string()],
        module_path: PathBuf::from("editor.wasm"),
    };
    let spec = with_file("tool-package.toml", text, |file| return parse_tool_package_spec(file, std::slice::from_ref(&plugin)))
        .expect("the file is valid");
    assert_eq!(spec.label(), "Editor package (.sae)");
    assert_eq!(spec.written_entries().collect::<Vec<_>>(), ["files", "manifest.json"]);
}

#[test]
fn a_tool_package_names_files_and_never_paths()
{
    for (field, value) in [("manifest", "../manifest.json"), ("content_folder", "C:/files"), ("extension", "s e")]
    {
        let mut fields = BTreeMap::from([
            ("tool", "Editor"), ("extension", "sae"), ("manifest", "manifest.json"), ("content_folder", "files"),
        ]);
        fields.insert(field, value);
        let lines: Vec<String> = fields.iter().map(|(name, value)| return format!("{name} = \"{value}\"")).collect();
        let text = format!("[package]\n{}\n", lines.join("\n"));
        assert!(with_file("tool-package.toml", &text, |file| return parse_tool_package_fields(file).map(drop)).is_err(), "{field}");
    }
}
