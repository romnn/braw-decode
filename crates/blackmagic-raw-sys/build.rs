extern crate bindgen;
extern crate cc;

use std::env;
use std::path::PathBuf;

#[cfg(target_os = "macos")]
fn macos_sdk_root() -> Option<String> {
    if let Ok(v) = env::var("SDKROOT") {
        let v = v.trim().to_string();
        if !v.is_empty() {
            return Some(v);
        }
    }

    let out = std::process::Command::new("xcrun")
        .args(["--sdk", "macosx", "--show-sdk-path"])
        .output()
        .ok()?;

    if !out.status.success() {
        return None;
    }

    let s = String::from_utf8(out.stdout).ok()?;
    let s = s.trim().to_string();
    if s.is_empty() { None } else { Some(s) }
}

#[cfg(not(target_os = "macos"))]
fn main() {
    eprintln!(
        "blackmagic-raw-sys currently supports only macOS. See the workspace README for how to install the Blackmagic RAW SDK 5.1 files under sdk/..."
    );
    std::process::exit(1);
}

#[cfg(target_os = "macos")]
fn main() {
    if let Err(e) = try_main() {
        eprintln!("blackmagic-raw-sys build.rs failed: {e}");
        std::process::exit(1);
    }
}

#[cfg(target_os = "macos")]
fn try_main() -> Result<(), Box<dyn std::error::Error>> {
    println!("cargo:rustc-link-lib=c++");
    println!("cargo:rustc-link-lib=framework=CoreFoundation");
    println!("cargo:rustc-link-lib=framework=Metal");
    println!("cargo:rustc-link-lib=objc");

    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR")?);
    let sdk_include = manifest_dir.join("../../sdk/blackmagic_raw_5_1/macos/Include");

    println!("cargo:rerun-if-changed=src/lib.cpp");
    println!("cargo:rerun-if-changed=src/lib.hpp");
    println!(
        "cargo:rerun-if-changed={}",
        sdk_include.join("BlackmagicRawAPI.h").display()
    );
    println!(
        "cargo:rerun-if-changed={}",
        sdk_include.join("BlackmagicRawAPIDispatch.cpp").display()
    );

    let sdk_root = macos_sdk_root();

    let mut cc_build = cc::Build::new();
    cc_build
        .cpp(true)
        .flag("-x")
        .flag("objective-c++")
        .include(&sdk_include)
        .file("src/lib.cpp")
        .file(sdk_include.join("BlackmagicRawAPIDispatch.cpp"));

    if let Some(ref sdk_root) = sdk_root {
        cc_build.flag("-isysroot").flag(sdk_root);
    }

    cc_build.compile("braw");

    let mut builder = bindgen::Builder::default()
        .clang_arg("-x")
        .clang_arg("objective-c++")
        .clang_arg(format!("-I{}", sdk_include.to_string_lossy()));

    if let Some(sdk_root) = sdk_root {
        builder = builder.clang_arg("-isysroot").clang_arg(sdk_root);
    }

    let bindings = builder
        .header("src/lib.hpp")
        .allowlist_function(".*blackmagic_raw.+")
        .allowlist_function("Variant.+")
        .allowlist_function("buffer_.+")
        .allowlist_function("SafeArray.+")
        .allowlist_type("_BlackmagicRaw.+")
        .generate()?;

    let out_path = PathBuf::from(env::var("OUT_DIR")?);
    bindings.write_to_file(out_path.join("bindings.rs"))?;

    Ok(())
}
