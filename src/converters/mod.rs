//! Backends implement [`crate::engine::Converter`] and register in [`crate::core::registry`].
//!
//! Adding a tool:
//! 1. Create a file here with a [`crate::engine::ToolSpec`], `plan`, and [`crate::engine::ProgressMode`].
//! 2. Register it in `core::registry::all`.
//! 3. Add rows to `tests/routes.rs`.

pub mod ffmpeg;
pub mod imagemagick;
pub mod libreoffice;
pub mod pandoc;

pub use ffmpeg::FFMPEG;
pub use imagemagick::MAGICK;
pub use libreoffice::LIBREOFFICE;
pub use pandoc::PANDOC;
