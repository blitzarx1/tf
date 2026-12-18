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

pub fn run() -> ExitCode {
    println!("{}", text());
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shows_versions() {
        assert_eq!(show("0.3.0", "b63fe36b6b9093c4"), "0.3.0 (b63fe36)");
        assert_eq!(show("", "abcdef0123"), "(abcdef0)");
        assert_eq!(show("0.3.0", ""), "0.3.0");
        assert_eq!(show("", ""), "unknown");
    }
}
