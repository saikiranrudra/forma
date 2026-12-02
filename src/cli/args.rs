use std::path::PathBuf;

use clap::{Args, Parser, Subcommand, ValueEnum};

#[derive(Debug, Parser)]
#[command(
    name = "forma",
    version,
    about = "Convert a file by naming the result",
    long_about = "forma turns one file into another and picks FFmpeg, ImageMagick, Pandoc, or LibreOffice.\n\n  forma input.mkv output.mp4\n  forma notes.md --to docx\n  forma photo.png\n\nAfter cargo install, run forma install to pull in converters via your package manager.",
    subcommand_precedence_over_arg = true
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Option<Command>,

    #[command(flatten)]
    pub globals: Globals,

    /// fast is CRF 28, balanced is CRF 23, small is CRF 18 (higher quality).
    #[arg(long, value_enum, default_value_t = PresetArg::Balanced)]
    pub preset: PresetArg,

    /// Replace an existing output file without asking.
    #[arg(long)]
    pub overwrite: bool,

    /// Print the command without running it.
    #[arg(long)]
    pub dry_run: bool,

    /// Output extension. Every PATH is then an input.
    #[arg(long, value_name = "EXT")]
    pub to: Option<String>,

    /// Destination file for a single input.
    #[arg(short, long, value_name = "FILE")]
    pub output: Option<PathBuf>,

    /// Input file. A second path is the output unless --to is set.
    #[arg(value_name = "PATH")]
    pub paths: Vec<PathBuf>,
}

#[derive(Debug, Args)]
pub struct Globals {
    /// Colorize the output. `auto` follows the terminal and `NO_COLOR`.
    #[arg(long, global = true, value_enum, default_value_t = ColorMode::Auto)]
    pub color: ColorMode,

    /// Hide the progress bar and print one line per file.
    #[arg(long, global = true)]
    pub quiet: bool,

    /// Print JSON instead of the receipt.
    #[arg(long, global = true)]
    pub json: bool,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum ColorMode {
    Auto,
    Always,
    Never,
}

#[derive(Debug, Clone, Copy, Default, ValueEnum)]
pub enum PresetArg {
    Fast,
    #[default]
    Balanced,
    Small,
}

impl From<PresetArg> for crate::core::job::Preset {
    fn from(value: PresetArg) -> Self {
        match value {
            PresetArg::Fast => Self::Fast,
            PresetArg::Balanced => Self::Balanced,
            PresetArg::Small => Self::Small,
        }
    }
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Show which backends are installed
    Doctor,
    /// List conversions this install can run
    Formats,
    /// Show the tool and command for a conversion
    Which {
        /// Source extension, such as mkv
        from: String,
        /// Target extension, such as mp4
        to: String,
    },
    /// Install missing converter backends via brew, apt, or winget
    Install(InstallArgs),
}

#[derive(Debug, Args)]
pub struct InstallArgs {
    /// Install every backend, not only missing ones
    #[arg(long)]
    pub all: bool,
    /// Print install commands without running them
    #[arg(long)]
    pub dry_run: bool,
    /// Run without a confirmation prompt
    #[arg(short, long)]
    pub yes: bool,
    /// Also install a Pandoc PDF engine (e.g. typst) when none is on PATH
    #[arg(long)]
    pub with_pdf: bool,
}
