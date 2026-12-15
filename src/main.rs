#![cfg_attr(windows, windows_subsystem = "windows")]
#![cfg_attr(not(windows), allow(dead_code))]
// Catalog parsing is shared with build.rs; the release executable only
// needs the normalised constants and payload validation.
#[cfg_attr(not(test), allow(dead_code))]
mod catalog;
mod raster;
mod stage;
mod ui;
#[cfg(windows)]
mod window;
use catalog::Package;
include!(concat!(env!("OUT_DIR"), "/packages.rs"));
#[cfg(windows)]
fn main() {
    window::open()
}
#[cfg(not(windows))]
fn main() {
    println!(
        "Orbit Installer requires Windows 10/11 x64. Run cargo test to verify the catalog and interface on another OS."
    );
}
#[cfg(test)]
mod tests;
