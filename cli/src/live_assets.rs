//! The live ui built by `build.rs` from the `live/` crate and embedded in the binary: the page, the
//! js glue and the wasm. `tf live` serves them.

// `tf live` (task 1797368579) is the user of these; until it lands only the test reads them.
#![allow(dead_code)]

pub const INDEX_HTML: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/live/index.html"));
pub const JS: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/live/tf_live.js"));
pub const WASM: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/live/tf_live_bg.wasm"));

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
