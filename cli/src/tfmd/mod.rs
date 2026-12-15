//! The `tf.md` format: lexer, parser, graph, and the lookup of the file.

pub mod graph;
pub mod lexer;
pub mod parser;
pub mod wrap;

use parser::Document;
use std::path::{Path, PathBuf};
use std::{env, fs};

/// The `tf.md` of the nearest `.tf`: the first `.tf/tf.md` walking up from `dir`, else the one of
/// `$HOME/.tf`.
pub fn find_tf_md(dir: &Path) -> Option<PathBuf> {
    for d in dir.ancestors() {
        let p = d.join(".tf").join("tf.md");
        if p.is_file() {
            return Some(p);
        }
    }
    let p = PathBuf::from(env::var_os("HOME")?).join(".tf").join("tf.md");
    p.is_file().then_some(p)
}

/// Finds, reads and parses the `tf.md` of the current folder.
pub fn load(cmd: &str) -> Result<(PathBuf, Document), String> {
    let cwd = env::current_dir().map_err(|e| format!("tf {cmd}: cannot read the current folder: {e}"))?;
    let path = find_tf_md(&cwd).ok_or_else(|| format!("tf {cmd}: no .tf/tf.md found"))?;
    let text = fs::read_to_string(&path).map_err(|e| format!("tf {cmd}: {}: {e}", path.display()))?;
    Ok((path, Document::parse(&text)))
}

/// Writes the document back through a temporary file in the same folder.
pub fn save(path: &Path, doc: &Document) -> std::io::Result<()> {
    let tmp = path.with_extension("md.tmp");
    fs::write(&tmp, doc.render())?;
    fs::rename(tmp, path)
}
