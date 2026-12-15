//! `preset export-patches`: write a preset mix as portable profile patches.

use super::{refuse_output_over_input, PathBuf, AppError, MIN_POSITIONALS, usage_error, read_preset_document, Path, inspect_preset, preset_patch_document, write_text_atomic};

pub(in crate::cli) struct PresetExportRequest
{
    pub(in crate::cli) output: Option<PathBuf>,
    pub(in crate::cli) target: Option<String>,
    pub(in crate::cli) only: Vec<String>,
    pub(in crate::cli) dry_run: bool,
}

pub(in crate::cli) fn handle_preset_export(
    positional: &[String],
    request: PresetExportRequest,
) -> Result<(), AppError>
{
    let [base_path, overlay_path, ..] = positional else {
        return Err(usage_error(
            "preset export-patches needs <base> and <overlay> files",
        ));
    };
    let Some(target) = request.target else {
        return Err(usage_error(
            "preset export-patches needs --target <game-relative path>",
        ));
    };
    let Some(output) = request.output else {
        return Err(usage_error("preset export-patches needs --output <file>"));
    };
    let inputs: Vec<&Path> = positional.iter().take(MIN_POSITIONALS).map(Path::new).collect();
    refuse_output_over_input(&output, &inputs)?;
    let base_text = read_preset_document(Path::new(base_path))?.text;
    let overlay = inspect_preset(Path::new(overlay_path))?;
    let document = preset_patch_document(&base_text, &overlay, &request.only, &target)?;
    let operations = document
        .get("patches")
        .and_then(|patches| patches.get(&target))
        .and_then(serde_json::Value::as_array)
        .map(Vec::len)
        .unwrap_or(0);
    println!("operations: {operations}");
    if request.dry_run
    {
        println!("dry run: would write {}", output.display());
        return Ok(());
    }
    let text = serde_json::to_string_pretty(&document)
        .map_err(|err| AppError::Tool(format!("serialize preset patches: {err}")))?;
    write_text_atomic(&output, &format!("{text}\n"))?;
    println!("wrote: {}", output.display());
    return Ok(());
}
