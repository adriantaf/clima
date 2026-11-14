use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=data/schemas");
    println!("cargo:rerun-if-changed=data/icons");

    let manifest_dir = PathBuf::from(
        env::var_os("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR is always set by cargo"),
    );
    let schema_dir = manifest_dir.join("data/schemas");
    let icon_dir = manifest_dir.join("data/icons");

    match Command::new("glib-compile-schemas")
        .arg("--strict")
        .arg(&schema_dir)
        .status()
    {
        Ok(status) if status.success() => {}
        Ok(status) => panic!("glib-compile-schemas failed with status {status}"),
        Err(error) => println!(
            "cargo:warning=could not run glib-compile-schemas: {error}. \
             Install glib development tools to build the settings schema."
        ),
    }

    // used by debug builds to find the uninstalled schema
    println!("cargo:rustc-env=CLIMA_SCHEMA_DIR={}", schema_dir.display());
    // used by development builds to find the application icon
    println!("cargo:rustc-env=CLIMA_ICON_DIR={}", icon_dir.display());
}
