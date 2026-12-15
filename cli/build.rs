//! Bakes the tf version into the binary: the release tag of the commit it is built from (no
//! leading `v`), or the nearest earlier tag plus `-dev`, or empty without tags; and the commit
//! hash. Outside a git checkout both are empty.

use std::process::Command;

fn git(args: &[&str]) -> Option<String> {
    let out = Command::new("git").args(args).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn main() {
    let tag = git(&["describe", "--tags", "--exact-match"])
        .or_else(|| git(&["describe", "--tags", "--abbrev=0"]).map(|t| format!("{t}-dev")))
        .unwrap_or_default();
    let tag = tag.strip_prefix('v').unwrap_or(&tag);
    let commit = git(&["rev-parse", "HEAD"]).unwrap_or_default();
    println!("cargo:rustc-env=TF_VERSION_TAG={tag}");
    println!("cargo:rustc-env=TF_VERSION_COMMIT={commit}");
    if let Some(git_dir) = git(&["rev-parse", "--git-dir"]) {
        println!("cargo:rerun-if-changed={git_dir}/HEAD");
        println!("cargo:rerun-if-changed={git_dir}/refs");
        println!("cargo:rerun-if-changed={git_dir}/packed-refs");
    }
}
