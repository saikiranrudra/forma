use crate::core::error::Error;
use crate::core::format::ext_of;
use crate::core::job::Job;
use crate::engine::{
    find_program, Arg, Converter, InstallHint, Plan, ProgressMode, RouteSpec, ToolSpec,
};

const MARKUP: &[&str] = &["md", "markdown", "html", "htm", "rst", "tex", "org", "typ"];
const FROM_MARKUP: &[&str] = &[
    "md", "markdown", "html", "htm", "rst", "tex", "docx", "odt", "rtf", "pdf", "epub", "txt",
];
const OFFICE_IN: &[&str] = &["docx", "odt", "rtf", "epub"];
const TO_TEXT: &[&str] = &["md", "markdown", "html", "htm", "rst", "txt", "docx"];

const ENGINES: &[&str] = &["typst", "weasyprint", "xelatex", "pdflatex"];

const INSTALL: &[InstallHint] = &[
    InstallHint {
        os: "macos",
        command: "brew install pandoc",
    },
    InstallHint {
        os: "linux",
        command: "sudo apt install pandoc",
    },
    InstallHint {
        os: "windows",
        command: "winget install JohnMacFarlane.Pandoc",
    },
];

static SPEC: ToolSpec = ToolSpec {
    id: "pandoc",
    name: "Pandoc",
    bins: &["pandoc"],
    extra_bins: &[],
    install: INSTALL,
    routes: &[
        RouteSpec {
            from: MARKUP,
            to: FROM_MARKUP,
            rank: 100,
        },
        RouteSpec {
            from: OFFICE_IN,
            to: TO_TEXT,
            rank: 100,
        },
    ],
};

pub struct Pandoc;

pub static PANDOC: Pandoc = Pandoc;

impl Converter for Pandoc {
    fn spec(&self) -> &'static ToolSpec {
        &SPEC
    }

    fn plan(&self, job: &Job) -> Result<Plan, Error> {
        Self::plan_with(job, |name| find_program(name).is_some())
    }

    fn progress_mode(&self) -> ProgressMode {
        ProgressMode::Spinner {
            stages: &["converting"],
        }
    }

    fn unavailable_targets(&self) -> Vec<&'static str> {
        if find_program_engine(|name| find_program(name).is_some()).is_none() {
            vec!["pdf"]
        } else {
            Vec::new()
        }
    }

    fn doctor_notes(&self) -> Vec<String> {
        if find_program("pandoc").is_none() {
            return Vec::new();
        }
        if self.unavailable_targets().contains(&"pdf") {
            vec![format!("pdf engine is not installed. {}", pdf_hint())]
        } else {
            Vec::new()
        }
    }
}

impl Pandoc {
    pub fn plan_with(job: &Job, has: impl Fn(&str) -> bool) -> Result<Plan, Error> {
        let mut args = vec![
            Arg::Lit(job.input.display().to_string()),
            Arg::Lit("-o".into()),
            Arg::Lit(job.output.display().to_string()),
        ];
        if ext_of(&job.output).as_deref() == Some("pdf") {
            let engine = find_program_engine(&has).ok_or_else(|| Error::MissingBackend {
                tool: "a PDF engine".into(),
                hint: pdf_hint(),
            })?;
            args.push(Arg::Lit("--pdf-engine".into()));
            args.push(Arg::Lit(engine.into()));
        }
        Ok(Plan {
            bin: "pandoc".into(),
            args,
            scratch_output: None,
        })
    }
}

fn find_program_engine(has: impl Fn(&str) -> bool) -> Option<&'static str> {
    ENGINES.iter().copied().find(|engine| has(engine))
}

fn pdf_hint() -> String {
    match std::env::consts::OS {
        "macos" => "brew install typst",
        "linux" => "sudo apt install texlive-xetex  # or install typst",
        "windows" => "winget install Typst.Typst",
        _ => "Install typst, weasyprint, or a LaTeX distribution",
    }
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::job::Preset;

    #[test]
    fn pdf_requires_an_engine() {
        let job = Job::new("notes.md", "notes.pdf", Preset::Balanced);
        let err = Pandoc::plan_with(&job, |_| false).unwrap_err();
        assert_eq!(err.exit_code(), 4);
    }

    #[test]
    fn pdf_uses_the_first_engine_that_exists() {
        let job = Job::new("notes.md", "notes.pdf", Preset::Balanced);
        let plan = Pandoc::plan_with(&job, |name| name == "xelatex").unwrap();
        assert!(plan.preview().iter().any(|arg| arg == "xelatex"));
    }
}
