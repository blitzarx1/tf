//! `tf version`: the version baked into the binary by `build.rs`.

use std::process::ExitCode;

/// `0.1.0 (a4ac87d)`: the tag and the first 7 characters of the commit; `(a4ac87d)` without a tag;
/// `unknown` when the binary was built outside a git checkout.
fn show(tag: &str, commit: &str) -> String {
    let hash: String = commit.chars().take(7).collect();
    match (tag.is_empty(), hash.is_empty()) {
        (_, true) if tag.is_empty() => "unknown".into(),
        (_, true) => tag.into(),
        (true, false) => format!("({hash})"),
        (false, false) => format!("{tag} ({hash})"),
    }
}

/// The version of this binary, as `tf version` prints it.
pub fn text() -> String {
    show(env!("TF_VERSION_TAG"), env!("TF_VERSION_COMMIT"))
}

/// Whether a tag (with no leading `v`) names a stable version: three numbers. `0.3.0-dev` (a commit
/// after the tag) and `0.4.0-rc1` are dev versions.
pub fn stable(tag: &str) -> bool {
    let parts: Vec<&str> = tag.split('.').collect();
    let number = |p: &&str| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit());
    parts.len() == 3 && parts.iter().all(number)
}

/// Whether this binary is a stable version.
pub fn is_stable() -> bool {
    stable(env!("TF_VERSION_TAG"))
}

/// The whole commit this binary was built from; empty outside a git checkout.
pub fn commit() -> &'static str {
    env!("TF_VERSION_COMMIT")
}

/// The unix time of that commit; None outside a git checkout.
pub fn time() -> Option<u64> {
    env!("TF_VERSION_TIME").parse().ok()
}

pub fn run() -> ExitCode {
    println!("{}", text());
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stable_version_is_three_numbers() {
        assert!(stable("0.3.0") && stable("10.20.30"));
        for dev in [
            "0.3.0-dev",
            "0.4.0-rc1",
            "0.3",
            "0.3.0.1",
            "0..1",
            "v0.3.0",
            "",
        ] {
            assert!(!stable(dev), "{dev}");
        }
    }

    #[test]
    fn shows_versions() {
        assert_eq!(show("0.3.0", "b63fe36b6b9093c4"), "0.3.0 (b63fe36)");
        assert_eq!(show("", "abcdef0123"), "(abcdef0)");
        assert_eq!(show("0.3.0", ""), "0.3.0");
        assert_eq!(show("", ""), "unknown");
    }
}
