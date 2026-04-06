//! # Crystal — GPU Glass Rendering
//!
//! GPU-accelerated liquid glass effects for Omnidea. Uses wgpu for
//! cross-platform rendering with the same WGSL shaders as the TypeScript
//! Crystal library.
//!
//! ## Architecture
//!
//! - **blur** — Kawase multi-pass blur (ping-pong textures)
//! - **sdf** — JFA compute pipeline for text/SVG SDF generation
//! - **glass** — Glass composite render pipeline (refraction, frost, lighting)
//! - **blit** — Texture region copy for compositing
//! - **element** — Individual glass element with position, shape, and style
//! - **crystal** — Main orchestrator that ties everything together

pub mod blit;
pub mod blur;
pub mod crystal;
pub mod element;
pub mod glass;
pub mod raster;
pub mod sdf;
pub mod types;

pub use crystal::Crystal;
pub use element::CrystalElement;
pub use types::*;
