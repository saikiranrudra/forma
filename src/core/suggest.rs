use crate::engine::ToolSpec;

use super::format::normalize_ext;
use super::router::destinations;

const PREFERRED: &[(&str, &str)] = &[
    ("mkv", "mp4"),
    ("mov", "mp4"),
    ("avi", "mp4"),
    ("webm", "mp4"),
    ("mp4", "webm"),
    ("gif", "mp4"),
    ("wav", "mp3"),
    ("flac", "mp3"),
    ("aac", "mp3"),
    ("ogg", "mp3"),
    ("m4a", "mp3"),
    ("mp3", "wav"),
    ("png", "webp"),
    ("jpg", "webp"),
    ("jpeg", "webp"),
    ("bmp", "png"),
    ("tiff", "png"),
    ("tif", "png"),
    ("heic", "jpg"),
    ("heif", "jpg"),
    ("avif", "webp"),
    ("webp", "png"),
    ("md", "docx"),
    ("markdown", "docx"),
    ("rst", "html"),
    ("tex", "pdf"),
    ("org", "html"),
    ("typ", "pdf"),
    ("html", "md"),
    ("htm", "md"),
    ("docx", "pdf"),
    ("xlsx", "csv"),
    ("pptx", "pdf"),
    ("odt", "pdf"),
    ("ods", "csv"),
    ("odp", "pdf"),
    ("rtf", "docx"),
    ("csv", "xlsx"),
];

pub fn reachable(specs: &[&ToolSpec], from: &str) -> Vec<String> {
    destinations(specs, from)
}

pub fn preferred<'a>(from: &str, reachable: &'a [String]) -> Option<&'a str> {
    let from = normalize_ext(from);
    if let Some((_, want)) = PREFERRED.iter().find(|(src, _)| *src == from) {
        if let Some(found) = reachable.iter().find(|ext| ext == want) {
            return Some(found.as_str());
        }
    }
    reachable.first().map(String::as_str)
}

pub fn choices(from: &str, reachable: &[String]) -> Vec<String> {
    let mut ordered = Vec::new();
    if let Some(best) = preferred(from, reachable) {
        ordered.push(best.to_string());
    }
    for ext in reachable {
        if ordered.first().is_none_or(|top| top != ext) {
            ordered.push(ext.clone());
        }
    }
    ordered
}
