//! Gives the program files their icon and their name in Windows.

use std::path::PathBuf;
use std::{env, fs, io};

fn main() -> io::Result<()>
{
    println!("cargo:rerun-if-changed=build.rs");
    let is = |variable: &str, wanted: &str| return env::var(variable).is_ok_and(|value| return value == wanted);
    // Only this linker takes the file as it is.
    if is("CARGO_CFG_TARGET_OS", "windows") && is("CARGO_CFG_TARGET_ENV", "msvc")
    {
        let folder = env::var_os("OUT_DIR").map(PathBuf::from).ok_or_else(|| return io::Error::other("cargo names no folder for the build"))?;
        let file = folder.join("program.res");
        fs::write(&file, sa_mod_manager_logo::program_resources(env!("CARGO_PKG_VERSION")))?;
        println!("cargo:rustc-link-arg-bins={}", file.display());
    }
    return Ok(());
}
