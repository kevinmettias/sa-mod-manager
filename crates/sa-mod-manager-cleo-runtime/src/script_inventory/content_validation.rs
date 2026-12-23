//! Scripts and plugins whose bytes contradict their extension, found by the PE image magic.

use sa_mod_manager_file_system::sandbox_fs as fs;
use std::path::{Path, PathBuf};

pub(super) const SHORT_MAGIC_BYTES: usize = 2;

/// Warn about files whose bytes contradict their extension: `.cleo` plugins and
/// `.asi` plugins must be DLLs (PE image, `MZ` magic); compiled `.cs` scripts are
/// SCM bytecode and must not be. A `.cs` that is really a DLL, or a `.cleo` that
/// is empty/corrupt, will silently fail to load — this surfaces it up front.
pub(super) fn print_cleo_content_validation(cleo_scripts: &[PathBuf], cleo_plugins: &[PathBuf])
{
    let mut problems = Vec::new();
    for script in cleo_scripts
    {
        if is_pe_image(script)
        {
            problems.push(format!(
                "{} looks like a DLL, not a compiled CLEO script (a misnamed .cleo/.asi?)",
                script.display()
            ));
        }
    }
    for plugin in cleo_plugins
    {
        if !is_pe_image(plugin)
        {
            problems.push(format!(
                "{} is not a valid plugin DLL (empty or corrupt .cleo)",
                plugin.display()
            ));
        }
    }
    if problems.is_empty()
    {
        return;
    }
    inventory_println!("CLEO content check:");
    for problem in problems
    {
        inventory_println!("  WARNING: {problem}");
    }
}

/// Whether a file begins with the PE/DLL magic `MZ`. CLEO plugins (`.cleo`) and
/// ASI plugins are DLLs; compiled CLEO scripts (`.cs`/`.cs4`/`.cs3`) are not.
pub fn is_pe_image(path: &Path) -> bool
{
    use std::io::Read;
    let Ok(mut file) = fs::File::open(path) else {
        return false;
    };
    let mut magic = [0u8; SHORT_MAGIC_BYTES];
    return file.read_exact(&mut magic).is_ok() && &magic == b"MZ";
}
