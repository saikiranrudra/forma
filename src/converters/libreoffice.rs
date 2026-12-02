use std::path::Path;

use crate::core::error::Error;
use crate::core::format::{ext_of, normalize_ext};
use crate::core::job::Job;
use crate::engine::{Arg, Converter, InstallHint, Plan, ProgressMode, RouteSpec, ToolSpec};

const OFFICE: &[&str] = &["docx", "xlsx", "pptx", "odt", "ods", "odp", "rtf", "csv"];
const OFFICE_OUT: &[&str] = &[
    "pdf", "docx", "odt", "xlsx", "ods", "pptx", "odp", "csv", "txt", "rtf",
];

const INSTALL: &[InstallHint] = &[
    InstallHint {
        os: "macos",
        command: "brew install --cask libreoffice",
    },
    InstallHint {
        os: "linux",
        command: "sudo apt install libreoffice",
    },
    InstallHint {
        os: "windows",
        command: "winget install TheDocumentFoundation.LibreOffice",
    },
];

const EXTRA: &[&str] = &[
    "/Applications/LibreOffice.app/Contents/MacOS/soffice",
    "C:\\Program Files\\LibreOffice\\program\\soffice.exe",
    "C:\\Program Files (x86)\\LibreOffice\\program\\soffice.exe",
];

static SPEC: ToolSpec = ToolSpec {
    id: "libreoffice",
    name: "LibreOffice",
    bins: &["soffice"],
    extra_bins: EXTRA,
    install: INSTALL,
    routes: &[RouteSpec {
        from: OFFICE,
        to: OFFICE_OUT,
        rank: 100,
    }],
};

pub struct LibreOffice;

pub static LIBREOFFICE: LibreOffice = LibreOffice;

impl Converter for LibreOffice {
    fn spec(&self) -> &'static ToolSpec {
        &SPEC
    }

    fn plan(&self, job: &Job) -> Result<Plan, Error> {
        let ext = ext_of(&job.output).unwrap_or_else(|| "pdf".into());
        let ext = normalize_ext(&ext);
        let stem = Path::new(&job.input)
            .file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
            .unwrap_or_else(|| "output".into());
        Ok(Plan {
            bin: "soffice".into(),
            args: vec![
                Arg::Lit("--headless".into()),
                Arg::ProfileEnv,
                Arg::Lit("--convert-to".into()),
                Arg::Lit(ext.clone()),
                Arg::Lit("--outdir".into()),
                Arg::ScratchOut,
                Arg::Lit(job.input.display().to_string()),
            ],
            scratch_output: Some(format!("{stem}.{ext}")),
        })
    }

    fn progress_mode(&self) -> ProgressMode {
        ProgressMode::Spinner {
            stages: &["starting LibreOffice", "writing"],
        }
    }
}
