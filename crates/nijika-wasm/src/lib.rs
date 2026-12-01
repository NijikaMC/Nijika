//! Thin JavaScript bindings. Native workspace tests intentionally compile an empty binding layer.
#[cfg(target_arch = "wasm32")]
mod bindings;
#[cfg(target_arch = "wasm32")]
mod transport;
#[cfg(target_arch = "wasm32")]
pub use bindings::*;
