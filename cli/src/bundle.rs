//! The app of macOS that is the native window of `tf ui`: `$HOME/.tf/tf.app`, made by `tf` itself of its own binary.
//! macOS gives a window its name, its icon and its notifications only by such a folder. It is derived: it is made
//! again when the binary is another one, and deleting it loses nothing.

use crate::version;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::{fs, io};

/// The name of the binary in the app: called by it and with no arguments, `tf` is the window.
pub const NAME: &str = "tf-ui";

const ICON: &[u8] = include_bytes!("../../ui/assets/tf.icns");

const PLIST: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>CFBundleIdentifier</key><string>io.github.blitzarx1.tf</string>
	<key>CFBundleName</key><string>tf</string>
	<key>CFBundleDisplayName</key><string>tf</string>
	<key>CFBundleExecutable</key><string>tf-ui</string>
	<key>CFBundleIconFile</key><string>tf</string>
	<key>CFBundlePackageType</key><string>APPL</string>
	<key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
	<key>CFBundleShortVersionString</key><string>VERSION</string>
	<key>CFBundleVersion</key><string>VERSION</string>
	<key>NSHighResolutionCapable</key><true/>
	<key>NSAppTransportSecurity</key>
	<dict><key>NSAllowsLocalNetworking</key><true/></dict>
</dict>
</plist>
"#;

/// The text of `Info.plist`; a version there is numbers and dots.
fn plist(version: &str) -> String {
    let number = |c: &char| c.is_ascii_digit() || *c == '.';
    let version: String = version.chars().take_while(number).collect();
    let version = match version.trim_matches('.') {
        "" => "0",
        v => v,
    };
    PLIST.replace("VERSION", version)
}

pub fn path(home: &Path) -> PathBuf {
    home.join(".tf/tf.app")
}

/// What says that the app is made of the binary `exe`: the version, the size and the time of the file.
fn stamp(exe: &Path) -> io::Result<String> {
    let file = fs::metadata(exe)?;
    let at = file.modified()?.duration_since(std::time::UNIX_EPOCH);
    let at = at.map_or(0, |d| d.as_nanos());
    Ok(format!("{} {} {at}\n", version::text(), file.len()))
}

/// Makes the app of the binary `exe` when it is missing or of another one, and returns its path. It is made beside
/// its place and takes it with a rename, so a window that is open keeps the files it runs.
pub fn make(home: &Path, exe: &Path) -> Result<PathBuf, String> {
    let app = path(home);
    let say = |what: &Path, e: io::Error| format!("{}: {e}", what.display());
    let stamp = stamp(exe).map_err(|e| say(exe, e))?;
    if fs::read_to_string(app.join("Contents/Resources/made-of")).is_ok_and(|s| s == stamp) {
        return Ok(app);
    }
    let new = home.join(format!(".tf/.tf.app.{}", std::process::id()));
    let fill = || -> io::Result<()> {
        let _ = fs::remove_dir_all(&new);
        fs::create_dir_all(new.join("Contents/MacOS"))?;
        fs::create_dir_all(new.join("Contents/Resources"))?;
        fs::write(new.join("Contents/Info.plist"), plist(&version::text()))?;
        fs::write(new.join("Contents/Resources/tf.icns"), ICON)?;
        fs::write(new.join("Contents/Resources/made-of"), &stamp)?;
        fs::copy(exe, new.join("Contents/MacOS").join(NAME))?;
        Ok(())
    };
    let done = fill().map_err(|e| say(&new, e)).and_then(|_| {
        // signed for this machine only: without it macOS gives the app no notifications
        let mut sign = Command::new("codesign");
        let out = sign.args(["--force", "--sign", "-"]).arg(&new).output();
        let out = out.map_err(|e| format!("codesign: {e}"))?;
        if !out.status.success() {
            let why = String::from_utf8_lossy(&out.stderr);
            return Err(format!("codesign: {}", why.trim()));
        }
        let _ = fs::remove_dir_all(&app);
        fs::rename(&new, &app).map_err(|e| say(&app, e))
    });
    if done.is_err() {
        let _ = fs::remove_dir_all(&new);
    }
    done.map(|_| app)
}

/// Opens the app: macOS starts it, or brings the one that runs to the front.
pub fn open(home: &Path) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let app = make(home, &exe)?;
    let mut open = Command::new("open");
    let env = format!("HOME={}", home.display());
    let out = open.args(["--env", &env]).arg(&app).output();
    let out = out.map_err(|e| format!("open: {e}"))?;
    match out.status.success() {
        true => Ok(()),
        false => Err(String::from_utf8_lossy(&out.stderr).trim().to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_app_is_made_once_for_a_binary() {
        let home = crate::index::tests::tmp("ui-bundle");
        fs::create_dir_all(home.join(".tf")).unwrap();
        // a small binary that can be signed
        let exe = home.join("exe");
        fs::copy("/usr/bin/true", &exe).unwrap();
        let app = make(&home, &exe).unwrap();
        assert_eq!(app, home.join(".tf/tf.app"));
        let bin = app.join("Contents/MacOS/tf-ui");
        assert!(bin.is_file() && app.join("Contents/Resources/tf.icns").is_file());
        let lint = Command::new("plutil")
            .arg("-lint")
            .arg(app.join("Contents/Info.plist"))
            .output()
            .unwrap();
        assert!(lint.status.success(), "{lint:?}");
        // the same binary: nothing is made again
        fs::write(app.join("mark"), "").unwrap();
        make(&home, &exe).unwrap();
        assert!(app.join("mark").exists());
        // another one
        fs::copy("/usr/bin/false", &exe).unwrap();
        let file = fs::File::options().write(true).open(&exe).unwrap();
        file.set_modified(std::time::SystemTime::now()).unwrap();
        make(&home, &exe).unwrap();
        assert!(!app.join("mark").exists());
        let left = fs::read_dir(home.join(".tf")).unwrap().count();
        assert_eq!(left, 1, "nothing is left beside it");
        fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn a_version_of_the_app_is_a_number() {
        assert!(plist("0.3.0-dev (b22cc37)").contains("<string>0.3.0</string>"));
        assert!(plist("unknown").contains("<string>0</string>"));
        assert!(plist("1").contains("<key>CFBundleExecutable</key><string>tf-ui</string>"));
        assert_eq!(NAME, "tf-ui");
    }
}
