use std::path::{Path, PathBuf};
use std::process::Command;

use crate::core::error::Error;
use crate::core::job::Job;

pub mod progress;
pub mod runner;

pub use progress::ProgressMode;

#[derive(Debug, Clone, Copy)]
pub struct InstallHint {
    pub os: &'static str,
    pub command: &'static str,
}

#[derive(Debug, Clone, Copy)]
pub struct RouteSpec {
    pub from: &'static [&'static str],
    pub to: &'static [&'static str],
    pub rank: u8,
}

#[derive(Debug, Clone, Copy)]
pub struct ToolSpec {
    pub id: &'static str,
    pub name: &'static str,
    pub bins: &'static [&'static str],
    pub extra_bins: &'static [&'static str],
    pub install: &'static [InstallHint],
    pub routes: &'static [RouteSpec],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Arg {
    Lit(String),
    ProfileEnv,
    ScratchOut,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    pub bin: String,
    pub args: Vec<Arg>,
    pub scratch_output: Option<String>,
}

impl Plan {
    pub fn preview(&self) -> Vec<String> {
        self.args
            .iter()
            .map(|arg| match arg {
                Arg::Lit(value) => value.clone(),
                Arg::ProfileEnv => "-env:UserInstallation=file://forma-scratch/profile/".into(),
                Arg::ScratchOut => "forma-scratch/out".into(),
            })
            .collect()
    }

    pub fn argv(&self, scratch: Option<&Path>) -> Result<Vec<String>, Error> {
        self.args
            .iter()
            .map(|arg| match arg {
                Arg::Lit(value) => Ok(value.clone()),
                Arg::ProfileEnv => {
                    let dir = scratch_path(scratch)?.join("profile");
                    Ok(format!(
                        "-env:UserInstallation={}/",
                        file_url(&dir).trim_end_matches('/')
                    ))
                }
                Arg::ScratchOut => Ok(scratch_path(scratch)?.join("out").display().to_string()),
            })
            .collect()
    }
}

fn scratch_path(scratch: Option<&Path>) -> Result<&Path, Error> {
    scratch.ok_or_else(|| Error::Failed {
        tool: "forma".into(),
        message: "internal: scratch dir missing".into(),
    })
}

pub trait Converter: Send + Sync {
    fn spec(&self) -> &'static ToolSpec;
    fn plan(&self, job: &Job) -> Result<Plan, Error>;
    fn progress_mode(&self) -> ProgressMode;

    /// Targets this install cannot produce even though a route lists them.
    fn unavailable_targets(&self) -> Vec<&'static str> {
        Vec::new()
    }

    fn doctor_notes(&self) -> Vec<String> {
        Vec::new()
    }
}

#[derive(Debug, Clone)]
pub struct FoundBin {
    pub name: &'static str,
    pub path: Option<PathBuf>,
    pub version: Option<String>,
}

pub fn locate(spec: &ToolSpec) -> Vec<FoundBin> {
    spec.bins
        .iter()
        .enumerate()
        .map(|(index, name)| {
            let path =
                find_program(name).or_else(|| if index == 0 { extra_bin(spec) } else { None });
            let version = path.as_ref().and_then(|bin| version_line(bin));
            FoundBin {
                name,
                path,
                version,
            }
        })
        .collect()
}

pub fn ready(found: &[FoundBin]) -> bool {
    !found.is_empty() && found.iter().all(|bin| bin.path.is_some())
}

pub const PDF_ENGINES: &[&str] = &["typst", "weasyprint", "xelatex", "pdflatex"];

pub fn pdf_engine_hint() -> String {
    match std::env::consts::OS {
        "macos" => "brew install typst",
        "linux" => "sudo apt install texlive-xetex  # or install typst",
        "windows" => "winget install Typst.Typst",
        _ => "Install typst, weasyprint, or a LaTeX distribution",
    }
    .into()
}

pub fn pdf_engine_ready() -> bool {
    PDF_ENGINES.iter().any(|name| find_program(name).is_some())
}

pub fn install_hint(hints: &[InstallHint]) -> String {
    let key = std::env::consts::OS;
    if let Some(hint) = hints.iter().find(|hint| hint.os == key) {
        return hint.command.to_string();
    }
    hints
        .iter()
        .map(|hint| format!("{}: {}", hint.os, hint.command))
        .collect::<Vec<_>>()
        .join("\n  ")
}

pub fn find_program(name: &str) -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    let mut names = vec![name.to_string()];
    if cfg!(windows) && !name.to_ascii_lowercase().ends_with(".exe") {
        names.push(format!("{name}.exe"));
    }
    for dir in std::env::split_paths(&path_var) {
        for candidate_name in &names {
            let candidate = dir.join(candidate_name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

fn extra_bin(spec: &ToolSpec) -> Option<PathBuf> {
    spec.extra_bins
        .iter()
        .map(PathBuf::from)
        .find(|path| path.is_file())
}

pub fn version_line(path: &Path) -> Option<String> {
    for flag in ["--version", "-version", "-v"] {
        let Ok(output) = Command::new(path).arg(flag).output() else {
            continue;
        };
        if !output.status.success() {
            continue;
        }
        let text = if output.stdout.is_empty() {
            String::from_utf8_lossy(&output.stderr).into_owned()
        } else {
            String::from_utf8_lossy(&output.stdout).into_owned()
        };
        if let Some(line) = text.lines().find(|line| !line.trim().is_empty()) {
            return Some(line.trim().to_string());
        }
    }
    None
}

pub fn file_url(path: &Path) -> String {
    let text = path.to_string_lossy().replace('\\', "/");
    let mut encoded = String::new();
    for ch in text.chars() {
        match ch {
            ' ' => encoded.push_str("%20"),
            other => encoded.push(other),
        }
    }
    if encoded.starts_with('/') {
        format!("file://{encoded}")
    } else {
        format!("file:///{encoded}")
    }
}

pub fn missing(spec: &ToolSpec) -> Error {
    Error::MissingBackend {
        tool: spec.name.into(),
        hint: install_hint(spec.install),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_urls_have_a_scheme() {
        assert_eq!(
            file_url(Path::new("/tmp/forma profile")),
            "file:///tmp/forma%20profile"
        );
        assert_eq!(
            file_url(Path::new("C:/Libre/profile")),
            "file:///C:/Libre/profile"
        );
    }
}
