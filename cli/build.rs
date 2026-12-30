//! Bakes the tf version into the binary: the release tag of the commit it is built from (no
//! leading `v`), or the nearest earlier tag plus `-dev`, or empty without tags; the commit hash; and
//! the unix time of the commit. Outside a git checkout all are empty.
//!
//! It also builds the live ui, the `live/` crate, for `wasm32-unknown-unknown`, runs
//! `wasm-bindgen` on it and puts the page, the js and the wasm in `$OUT_DIR/live`, where
//! `src/live_assets.rs` embeds them. The build fails, with the commands to run, when the target or
//! `wasm-bindgen-cli` of the version in `live/Cargo.lock` is missing.

use std::path::{Path, PathBuf};
use std::process::Command;

fn git(args: &[&str]) -> Option<String> {
    let out = Command::new("git").args(args).output().ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// The version of the `wasm-bindgen` crate that `live/Cargo.lock` pins: the CLI must match it.
fn locked_wasm_bindgen(lock: &Path) -> String {
    let text = std::fs::read_to_string(lock).unwrap_or_else(|e| panic!("{}: {e}", lock.display()));
    let mut lines = text.lines();
    while let Some(l) = lines.next() {
        if l == "name = \"wasm-bindgen\"" {
            if let Some(v) = lines.next().and_then(|v| v.strip_prefix("version = \"")) {
                return v.trim_end_matches('"').to_string();
            }
        }
    }
    panic!("no wasm-bindgen in {}", lock.display());
}

fn run(cmd: &mut Command, what: &str) {
    match cmd.status() {
        Ok(s) if s.success() => {}
        Ok(s) => panic!("tf build: {what} failed ({s})"),
        Err(e) => panic!("tf build: {what} failed: {e}"),
    }
}

fn build_live() {
    let root = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap()).join("../live");
    let out = PathBuf::from(std::env::var_os("OUT_DIR").unwrap()).join("live");
    // `tf update` and the installer build `live/` first, visibly, into the folder this names
    let target_dir =
        std::env::var_os("TF_LIVE_TARGET_DIR").map_or_else(|| out.join("target"), PathBuf::from);
    let version = locked_wasm_bindgen(&root.join("Cargo.lock"));

    let has_target = Command::new("rustc")
        .args([
            "--print",
            "target-libdir",
            "--target",
            "wasm32-unknown-unknown",
        ])
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .is_some_and(|dir| {
            Path::new(dir.trim()).join("libcore.rlib").exists() || {
                std::fs::read_dir(dir.trim()).is_ok_and(|mut d| {
                    d.any(|e| {
                        e.is_ok_and(|e| e.file_name().to_string_lossy().starts_with("libcore"))
                    })
                })
            }
        });
    if !has_target {
        panic!("tf build: the wasm32 target is required for the live ui, install it: rustup target add wasm32-unknown-unknown");
    }
    let has_cli = Command::new("wasm-bindgen")
        .arg("--version")
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .is_some_and(|v| v.trim() == format!("wasm-bindgen {version}"));
    if !has_cli {
        panic!("tf build: wasm-bindgen-cli {version} is required for the live ui, install it: cargo install wasm-bindgen-cli --version {version} --locked");
    }

    run(
        Command::new("cargo")
            .args([
                "build",
                "--release",
                "--locked",
                "--target",
                "wasm32-unknown-unknown",
            ])
            .arg("--manifest-path")
            .arg(root.join("Cargo.toml"))
            .env("CARGO_TARGET_DIR", &target_dir),
        "cargo build of the live ui",
    );
    run(
        Command::new("wasm-bindgen")
            .args(["--target", "web", "--no-typescript", "--out-dir"])
            .arg(&out)
            .arg(target_dir.join("wasm32-unknown-unknown/release/tf_live.wasm")),
        "wasm-bindgen",
    );
    std::fs::copy(root.join("index.html"), out.join("index.html")).unwrap();
    println!("cargo:rerun-if-env-changed=TF_LIVE_TARGET_DIR");
    for p in ["src", "assets", "Cargo.toml", "Cargo.lock", "index.html"] {
        println!("cargo:rerun-if-changed=../live/{p}");
    }
    println!("cargo:rerun-if-changed=../search/src");
}

fn main() {
    build_live();
    // only a semver tag is a version
    let semver = "--match=v[0-9]*.[0-9]*.[0-9]*";
    let tag = git(&["describe", "--tags", "--exact-match", semver])
        .or_else(|| git(&["describe", "--tags", "--abbrev=0", semver]).map(|t| format!("{t}-dev")))
        .unwrap_or_default();
    let tag = tag.strip_prefix('v').unwrap_or(&tag);
    let commit = git(&["rev-parse", "HEAD"]).unwrap_or_default();
    println!("cargo:rustc-env=TF_VERSION_TAG={tag}");
    println!("cargo:rustc-env=TF_VERSION_COMMIT={commit}");
    let time = git(&["show", "--no-patch", "--format=%ct", "HEAD"]).unwrap_or_default();
    println!("cargo:rustc-env=TF_VERSION_TIME={time}");
    if let Some(git_dir) = git(&["rev-parse", "--git-dir"]) {
        println!("cargo:rerun-if-changed={git_dir}/HEAD");
        println!("cargo:rerun-if-changed={git_dir}/refs");
        println!("cargo:rerun-if-changed={git_dir}/packed-refs");
    }
}
