use crate::core::error::Error;
use crate::core::job::Job;
use crate::engine::{Arg, Converter, InstallHint, Plan, ProgressMode, RouteSpec, ToolSpec};

/// Raster formats. Invoked as `magick` only — `convert` is the Windows disk utility.
const RASTER: &[&str] = &[
    "png", "jpg", "jpeg", "webp", "avif", "tiff", "tif", "bmp", "gif", "heic", "heif",
];

const INSTALL: &[InstallHint] = &[
    InstallHint {
        os: "macos",
        command: "brew install imagemagick",
    },
    InstallHint {
        os: "linux",
        command: "sudo apt install imagemagick",
    },
    InstallHint {
        os: "windows",
        command: "winget install ImageMagick.ImageMagick",
    },
];

static SPEC: ToolSpec = ToolSpec {
    id: "imagemagick",
    name: "ImageMagick",
    bins: &["magick"],
    extra_bins: &[],
    install: INSTALL,
    routes: &[RouteSpec {
        from: RASTER,
        to: RASTER,
        rank: 100,
    }],
};

pub struct ImageMagick;

pub static MAGICK: ImageMagick = ImageMagick;

impl Converter for ImageMagick {
    fn spec(&self) -> &'static ToolSpec {
        &SPEC
    }

    fn plan(&self, job: &Job) -> Result<Plan, Error> {
        Ok(Plan {
            bin: "magick".into(),
            args: vec![
                Arg::Lit("-monitor".into()),
                Arg::Lit("-quality".into()),
                Arg::Lit(job.preset.magick_quality().into()),
                Arg::Lit(job.input.display().to_string()),
                Arg::Lit(job.output.display().to_string()),
            ],
            scratch_output: None,
        })
    }

    fn progress_mode(&self) -> ProgressMode {
        ProgressMode::MagickMonitor
    }
}
