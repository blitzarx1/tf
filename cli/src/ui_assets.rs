//! The ui built by `build.rs` from the `ui/` crate and embedded in the binary: the page, the
//! js glue and the wasm. `tf ui` serves them.

pub const INDEX_HTML: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/ui/index.html"));
pub const JS: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/ui/tf_ui.js"));
pub const WASM: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/ui/tf_ui_bg.wasm"));

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ui_is_embedded() {
        assert!(INDEX_HTML.starts_with(b"<!doctype html>"));
        assert!(!JS.is_empty());
        assert_eq!(&WASM[..4], b"\0asm");
    }
}
