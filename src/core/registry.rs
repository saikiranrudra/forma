//! Rank bands: 100 owns the family, 50 is a capable fallback, 10 is last resort.
//! Ties break by registration order: the earlier converter wins.

use crate::converters::{FFMPEG, LIBREOFFICE, MAGICK, PANDOC};
use crate::engine::{Converter, ToolSpec};

pub fn all() -> &'static [&'static dyn Converter] {
    static CONVERTERS: [&dyn Converter; 4] = [&FFMPEG, &MAGICK, &PANDOC, &LIBREOFFICE];
    &CONVERTERS
}

pub fn specs() -> Vec<&'static ToolSpec> {
    all().iter().map(|converter| converter.spec()).collect()
}

pub fn by_id(id: &str) -> Option<&'static dyn Converter> {
    all()
        .iter()
        .copied()
        .find(|converter| converter.spec().id == id)
}
