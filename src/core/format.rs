use std::path::Path;

pub fn normalize_ext(ext: &str) -> String {
    ext.trim().trim_start_matches('.').to_ascii_lowercase()
}

pub fn ext_of(path: &Path) -> Option<String> {
    path.extension()
        .and_then(|ext| ext.to_str())
        .map(normalize_ext)
        .filter(|ext| !ext.is_empty())
}

pub fn with_extension(input: &Path, ext: &str) -> std::path::PathBuf {
    let mut output = input.to_path_buf();
    output.set_extension(normalize_ext(ext));
    output
}

pub fn family(ext: &str) -> &'static str {
    match normalize_ext(ext).as_str() {
        "mkv" | "mp4" | "webm" | "mov" | "avi" => "video",
        "mp3" | "wav" | "flac" | "aac" | "ogg" | "m4a" => "audio",
        "gif" | "png" | "jpg" | "jpeg" | "webp" | "avif" | "tiff" | "tif" | "bmp" | "heic"
        | "heif" => "image",
        "md" | "markdown" | "html" | "htm" | "rst" | "tex" | "org" | "typ" => "markup",
        "docx" | "xlsx" | "pptx" | "odt" | "ods" | "odp" | "rtf" | "csv" | "pdf" | "epub"
        | "txt" => "document",
        _ => "file",
    }
}

pub fn is_still_image(ext: &str) -> bool {
    matches!(
        normalize_ext(ext).as_str(),
        "png" | "jpg" | "jpeg" | "webp" | "avif" | "tiff" | "tif" | "bmp" | "heic" | "heif"
    )
}

pub fn is_audio(ext: &str) -> bool {
    matches!(
        normalize_ext(ext).as_str(),
        "mp3" | "wav" | "flac" | "aac" | "ogg" | "m4a"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::{Path, PathBuf};

    #[test]
    fn replaces_the_extension_beside_the_source() {
        assert_eq!(
            with_extension(Path::new("dir/a.mkv"), "mp4"),
            PathBuf::from("dir/a.mp4")
        );
        assert_eq!(
            with_extension(Path::new("notes.md"), ".DOCX"),
            PathBuf::from("notes.docx")
        );
    }

    #[test]
    fn family_names_match_the_receipt() {
        assert_eq!(family("mkv"), "video");
        assert_eq!(family(".PNG"), "image");
        assert_eq!(family("md"), "markup");
        assert_eq!(family("docx"), "document");
    }
}
