#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(not(windows))]
fn main()
{
    eprintln!("the Steam launch shim is Windows-only");
    std::process::exit(1);
}

#[cfg(windows)]
fn main()
{
    std::process::exit(shim::run());
}

#[cfg(windows)]
#[path = "sa-mod-manager-shim/shim.rs"]
mod shim;
