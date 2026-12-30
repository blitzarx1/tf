//! The images of a task: files in the folder `images` beside `tf.md`, which its description links to with a line
//! `![<name>](images/<file>)`. The window of the live page brings them with a new task, and the page shows them.

use std::io::Write;
use std::path::{Path, PathBuf};

/// The folder of the images, in the `.tf` of the task.
const FOLDER: &str = "images";
/// The most bytes of one image, and of all the images of a task. The window has the same limits.
pub const MOST: usize = 10 * 1024 * 1024;
pub const MOST_ALL: usize = 30 * 1024 * 1024;

/// The formats: the extension and the content type.
const FORMATS: [(&str, &str); 4] = [
    ("png", "image/png"),
    ("jpg", "image/jpeg"),
    ("gif", "image/gif"),
    ("webp", "image/webp"),
];

/// The extension of the image `bytes`, by its first bytes, whatever its name says; None when it is none
/// of the formats.
fn format(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("png")
    } else if bytes.starts_with(b"\xff\xd8\xff") {
        Some("jpg")
    } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        Some("gif")
    } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        Some("webp")
    } else {
        None
    }
}

/// The content type of the stored image `file`; None for a name that `store` does not give, so a name never
/// leaves the folder.
pub fn content_type(file: &str) -> Option<&'static str> {
    let (name, ext) = file.split_once('.')?;
    let (at, n) = name.split_once('-')?;
    let number = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let known = FORMATS.iter().find(|f| f.0 == ext)?;
    (number(at) && number(n)).then_some(known.1)
}

/// The path of the image `file` of the `.tf` in `root`.
pub fn path(root: &Path, file: &str) -> PathBuf {
    root.join(".tf").join(FOLDER).join(file)
}

/// An image that came with a new task: the name its file had, and what is in it.
#[derive(Debug)]
pub struct Image<'a> {
    pub name: String,
    pub bytes: &'a [u8],
}

/// Cuts `bytes` into the images whose names and sizes are `list`; an error when they do not fit each other, or
/// one is too large or no image.
pub fn split(list: Vec<(String, usize)>, mut bytes: &[u8]) -> Result<Vec<Image<'_>>, String> {
    if bytes.len() > MOST_ALL {
        return Err("the images are larger than 30 MB together".into());
    }
    let mut out = Vec::new();
    for (name, size) in list {
        let cut = bytes.split_at_checked(size);
        let (own, rest) = cut.ok_or("the images are not complete")?;
        if size > MOST {
            return Err(format!("`{name}` is larger than 10 MB"));
        }
        if format(own).is_none() {
            return Err(format!("`{name}` is no PNG, JPEG, GIF or WebP image"));
        }
        out.push(Image { name, bytes: own });
        bytes = rest;
    }
    match bytes.is_empty() {
        true => Ok(out),
        false => Err("the images are longer than they say".into()),
    }
}

/// Writes the images into the `.tf` of `root`, named by the time `now` and a number: nothing is overwritten,
/// and the name of the owner is no path. Returns the paths and the lines for the description. When one
/// fails none is left.
pub fn store(
    root: &Path,
    images: &[Image],
    now: u64,
) -> Result<(Vec<PathBuf>, Vec<String>), String> {
    let (mut paths, mut lines) = (Vec::new(), Vec::new());
    let mut n = 0;
    for image in images {
        match one(root, image, now, &mut n) {
            Ok((path, line)) => {
                paths.push(path);
                lines.push(line);
            }
            Err(e) => {
                remove(&paths);
                return Err(format!("`{}` is not stored: {e}", image.name));
            }
        }
    }
    Ok((paths, lines))
}

fn one(root: &Path, image: &Image, now: u64, n: &mut u32) -> Result<(PathBuf, String), String> {
    let ext = format(image.bytes).ok_or("it is no image")?;
    std::fs::create_dir_all(path(root, "")).map_err(|e| e.to_string())?;
    loop {
        *n += 1;
        let file = format!("{now}-{n}.{ext}");
        let path = path(root, &file);
        let made = std::fs::File::create_new(&path);
        let mut to = match made {
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            made => made.map_err(|e| e.to_string())?,
        };
        if let Err(e) = to.write_all(image.bytes) {
            remove(std::slice::from_ref(&path));
            return Err(e.to_string());
        }
        let line = format!("![{}]({FOLDER}/{file})", label(&image.name));
        return Ok((path, line));
    }
}

pub fn remove(paths: &[PathBuf]) {
    for p in paths {
        let _ = std::fs::remove_file(p);
    }
}

/// The name of a file as the text of a link: what markdown reads as more than text is gone, and it is short, so
/// that the line of the image is never wrapped.
fn label(name: &str) -> String {
    let plain = |c: char| match c {
        '[' | ']' | '(' | ')' | '<' | '>' | '`' | '\\' | '*' => ' ',
        c if c.is_control() => ' ',
        c => c,
    };
    let text: String = name.chars().map(plain).collect();
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let text: String = text.chars().take(60).collect();
    match text.trim() {
        "" => "image".into(),
        text => text.into(),
    }
}

/// The file an image line of a description links to: `![<name>](images/<file>)`, alone on its line.
fn linked(line: &str) -> Option<&str> {
    let (_, file) = line.trim().strip_prefix("![")?.split_once("](images/")?;
    let file = file.strip_suffix(')')?;
    content_type(file).map(|_| file)
}

/// `new` with the images of `old` it does not have any more, at its end: a text that is written again loses none.
pub fn keep(old: &str, new: &str) -> String {
    let mut out = new.trim_end().to_string();
    let mut code = false;
    for l in old.lines() {
        code ^= l.trim_start().starts_with("```");
        let Some(file) = linked(l).filter(|_| !code) else {
            continue;
        };
        if !out.contains(&format!("({FOLDER}/{file})")) {
            out.push_str(&format!("\n\n{}", l.trim()));
        }
    }
    out
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) const PNG: &[u8] = b"\x89PNG\r\n\x1a\nrest";

    #[test]
    fn an_image_is_known_by_its_first_bytes() {
        for (bytes, ext) in [
            (PNG, Some("png")),
            (b"\xff\xd8\xff\xe0", Some("jpg")),
            (b"GIF89a..", Some("gif")),
            (b"RIFF\0\0\0\0WEBPVP8 ", Some("webp")),
            (b"RIFF\0\0\0\0WAVE", None),
            (b"<svg/>", None),
            (b"", None),
        ] {
            assert_eq!(format(bytes), ext);
        }
        let two = [PNG, b"GIF89a"].concat();
        let list = |a: usize, b: usize| vec![("a".to_string(), a), ("b".to_string(), b)];
        assert_eq!(split(list(12, 6), &two).unwrap()[1].bytes, b"GIF89a");
        for (a, b) in [(12, 5), (12, 7), (11, 7), (usize::MAX, 1)] {
            assert!(split(list(a, b), &two).is_err(), "{a} {b}");
        }
        let big = [PNG, &vec![0; MOST]].concat();
        let said = split(vec![("a".into(), big.len())], &big).unwrap_err();
        assert!(said.contains("10 MB"), "{said}");
    }

    #[test]
    fn only_the_name_of_a_stored_image_is_served() {
        assert_eq!(content_type("17-1.png"), Some("image/png"));
        for bad in [
            "",
            "17-1",
            "17-1.svg",
            "-1.png",
            "17-.png",
            "../17-1.png",
            "17-1.png/..",
            "a-1.png",
            "17-1.x.png",
        ] {
            assert_eq!(content_type(bad), None, "{bad}");
        }
    }

    #[test]
    fn an_image_is_stored_under_a_name_of_its_own_and_linked() {
        let root = std::env::temp_dir().join(format!("tf-images-{}", std::process::id()));
        let image = |name: &str| Image {
            name: name.into(),
            bytes: PNG,
        };
        let all = [image("../a [b]\n(c).png"), image("")];
        let (paths, lines) = store(&root, &all, 17).unwrap();
        assert_eq!(
            lines,
            [
                "![../a b c .png](images/17-1.png)",
                "![image](images/17-2.png)"
            ]
        );
        assert_eq!(std::fs::read(&paths[0]).unwrap(), PNG);
        // what is there stays
        let (more, _) = store(&root, &all[..1], 17).unwrap();
        assert!(more[0].ends_with(".tf/images/17-3.png"));
        remove(&paths);
        assert!(!paths[0].exists() && more[0].exists());
        std::fs::remove_dir_all(root).unwrap();
        // the longest line is not wrapped in a note, which hangs at column 3
        let line = format!(
            "![{}](images/1798620611-99.webp)",
            label(&"x y ".repeat(60))
        );
        assert!(line.chars().count() <= 97, "{line}");
    }

    #[test]
    fn a_text_that_is_written_again_keeps_its_images() {
        let old = "a\n\n![x](images/17-1.png)\n\n![y](images/17-2.gif)\n\n```\n![z](images/17-3.png)\n```";
        // the name may change, the link counts
        let new = "b ![other](images/17-1.png)\n";
        assert_eq!(
            keep(old, new),
            "b ![other](images/17-1.png)\n\n![y](images/17-2.gif)"
        );
        assert_eq!(keep("no image", "b"), "b");
    }
}
