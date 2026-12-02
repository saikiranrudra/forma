use std::path::{Path, PathBuf};

use super::error::Error;
use super::format::{ext_of, normalize_ext, with_extension};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Preset {
    Fast,
    Balanced,
    Small,
}

impl Preset {
    /// CRF for `fast`, `balanced`, and `small`, in that order.
    pub fn crf(self) -> &'static str {
        match self {
            Self::Fast => "28",
            Self::Balanced => "23",
            Self::Small => "18",
        }
    }

    pub fn magick_quality(self) -> &'static str {
        match self {
            Self::Fast => "70",
            Self::Balanced => "85",
            Self::Small => "95",
        }
    }

    pub fn x264_preset(self) -> &'static str {
        match self {
            Self::Fast => "veryfast",
            Self::Balanced => "medium",
            Self::Small => "slow",
        }
    }

    pub fn mp3_quality(self) -> &'static str {
        match self {
            Self::Fast => "6",
            Self::Balanced => "4",
            Self::Small => "2",
        }
    }

    pub fn audio_bitrate(self) -> &'static str {
        match self {
            Self::Fast => "128k",
            Self::Balanced => "192k",
            Self::Small => "256k",
        }
    }

    pub fn vorbis_quality(self) -> &'static str {
        match self {
            Self::Fast => "3",
            Self::Balanced => "5",
            Self::Small => "8",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Job {
    pub input: PathBuf,
    pub output: PathBuf,
    pub preset: Preset,
    pub overwrite: bool,
}

impl Job {
    pub fn new(input: impl Into<PathBuf>, output: impl Into<PathBuf>, preset: Preset) -> Self {
        Self {
            input: input.into(),
            output: output.into(),
            preset,
            overwrite: true,
        }
    }

    pub fn example(from: &str, to: &str) -> Self {
        let from = normalize_ext(from);
        let to = normalize_ext(to);
        Self::new(
            format!("input.{from}"),
            format!("output.{to}"),
            Preset::Balanced,
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Resolved {
    Interactive,
    AskFormat { input: PathBuf },
    Jobs(Vec<(PathBuf, PathBuf)>),
}

pub fn resolve_jobs(
    paths: &[PathBuf],
    to: Option<&str>,
    output: Option<&Path>,
) -> Result<Resolved, Error> {
    let to = to.map(normalize_ext).filter(|ext| !ext.is_empty());

    if paths.is_empty() {
        if to.is_some() || output.is_some() {
            return Err(Error::Usage("pass an input file".into()));
        }
        return Ok(Resolved::Interactive);
    }

    if let Some(ext) = to.as_deref() {
        if paths.len() > 1 && output.is_some() {
            return Err(Error::Usage("--output applies to a single input".into()));
        }
        let jobs = paths
            .iter()
            .map(|input| {
                let dest = if paths.len() == 1 {
                    output
                        .map(Path::to_path_buf)
                        .unwrap_or_else(|| with_extension(input, ext))
                } else {
                    with_extension(input, ext)
                };
                (input.clone(), dest)
            })
            .collect();
        return Ok(Resolved::Jobs(jobs));
    }

    if output.is_some() && paths.len() != 1 {
        return Err(Error::Usage("--output applies to a single input".into()));
    }

    match paths {
        [input] if output.is_none() => Ok(Resolved::AskFormat {
            input: input.clone(),
        }),
        [input] => {
            let dest = output.expect("output checked above").to_path_buf();
            if ext_of(&dest).is_none() {
                return Err(Error::Usage("output file needs an extension".into()));
            }
            Ok(Resolved::Jobs(vec![(input.clone(), dest)]))
        }
        [input, dest] => Ok(Resolved::Jobs(vec![(input.clone(), dest.clone())])),
        _ => Err(Error::Usage(
            "pass --to when converting more than one file".into(),
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_paths_are_input_and_output() {
        let paths = [PathBuf::from("film.mkv"), PathBuf::from("film.mp4")];
        let resolved = resolve_jobs(&paths, None, None).unwrap();
        assert_eq!(
            resolved,
            Resolved::Jobs(vec![(PathBuf::from("film.mkv"), PathBuf::from("film.mp4"))])
        );
    }

    #[test]
    fn to_flag_names_every_output() {
        let paths = [PathBuf::from("a.png"), PathBuf::from("dir/b.png")];
        let resolved = resolve_jobs(&paths, Some("webp"), None).unwrap();
        assert_eq!(
            resolved,
            Resolved::Jobs(vec![
                (PathBuf::from("a.png"), PathBuf::from("a.webp")),
                (PathBuf::from("dir/b.png"), PathBuf::from("dir/b.webp")),
            ])
        );
    }

    #[test]
    fn a_single_path_asks_for_a_format() {
        let paths = [PathBuf::from("photo.png")];
        assert_eq!(
            resolve_jobs(&paths, None, None).unwrap(),
            Resolved::AskFormat {
                input: PathBuf::from("photo.png")
            }
        );
    }
}
