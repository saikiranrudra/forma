use std::fs;
use std::io::IsTerminal;
use std::path::{Path, PathBuf};

use clap::Parser;

use crate::core::error::Error;
use crate::core::format::{ext_of, family, with_extension};
use crate::core::job::{resolve_jobs, Job, Preset, Resolved};
use crate::core::registry::{self, by_id};
use crate::core::router::groups;
use crate::core::suggest::{choices, reachable};
use crate::engine::progress::{Progress, Silent};
use crate::engine::{install_hint, locate, ready, runner};
use crate::route;

use self::args::Cli;
use self::prompt::{ask_format, ask_input, confirm_overwrite, is_tty, Prompt};
use self::render::{command_line, header, print_reports, quiet_line, receipt, Report, Theme};

mod args;
pub mod install;
pub mod prompt;
pub mod render;

pub fn execute() -> Result<(), Error> {
    let cli = Cli::try_parse().unwrap_or_else(|err| err.exit());
    let json = cli.globals.json;
    let theme = Theme::decide(cli.globals.color, json);
    match &cli.command {
        Some(args::Command::Doctor) => {
            doctor(&theme, json);
            Ok(())
        }
        Some(args::Command::Formats) => {
            formats(&theme, json);
            Ok(())
        }
        Some(args::Command::Which { from, to }) => which(&theme, from, to, json),
        Some(args::Command::Install(opts)) => install::run(
            install::InstallOptions {
                install_all: opts.all,
                dry_run: opts.dry_run,
                yes: opts.yes,
                with_pdf: opts.with_pdf,
            },
            json,
            &theme,
        ),
        None => convert(&cli, &theme),
    }
}

fn convert(cli: &Cli, theme: &Theme) -> Result<(), Error> {
    let Some(pairs) = gather(cli)? else {
        return Ok(());
    };
    let preset = Preset::from(cli.preset);
    let json_out = cli.globals.json || !std::io::stdout().is_terminal();
    let show_pretty = !json_out;
    let mut reports = Vec::new();

    for (input, output) in pairs {
        check_paths(&input, &output)?;
        if !cli.dry_run && output.exists() && !cli.overwrite {
            if !is_tty() {
                return Err(Error::Usage(format!(
                    "{} already exists. Pass --overwrite.",
                    output.display()
                )));
            }
            match confirm_overwrite(&output)? {
                Prompt::Cancelled | Prompt::Answer(false) => {
                    if show_pretty {
                        println!("  skipped {}", output.display());
                    }
                    reports.push(skipped_report(&input, &output));
                    continue;
                }
                Prompt::Answer(true) => {}
            }
        }

        let from =
            ext_of(&input).ok_or_else(|| Error::Usage("input file needs an extension".into()))?;
        let to =
            ext_of(&output).ok_or_else(|| Error::Usage("output file needs an extension".into()))?;
        let routed = route(&from, &to)?;
        let step = routed
            .steps
            .first()
            .ok_or_else(|| Error::Usage("no conversion step".into()))?;
        let converter =
            by_id(step.spec.id).ok_or_else(|| Error::Usage("unknown converter".into()))?;
        let job = Job {
            input: input.clone(),
            output: output.clone(),
            preset,
            overwrite: true,
        };
        let plan = converter.plan(&job)?;
        let found = locate(step.spec);
        let program = found
            .first()
            .and_then(|bin| bin.path.as_ref())
            .map(|path| path.display().to_string())
            .unwrap_or_else(|| plan.bin.clone());

        if cli.dry_run {
            let args = plan.preview();
            if show_pretty {
                if cli.globals.quiet {
                    println!("  {}", render::format_argv(&program, &args));
                } else {
                    header(theme, family(&from), &input, &output, step.spec.name);
                    command_line(&program, &args);
                    println!();
                }
            }
            let mut argv = vec![program];
            argv.extend(args);
            reports.push(Report {
                tool: step.spec.name.into(),
                input: input.display().to_string(),
                output: output.display().to_string(),
                dry_run: true,
                skipped: false,
                millis: None,
                bytes_in: None,
                bytes_out: None,
                argv,
            });
            continue;
        }

        if !input.is_file() {
            return Err(Error::Usage(format!("can't read {}", input.display())));
        }
        if let Some(parent) = output.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
        }

        if show_pretty && !cli.globals.quiet {
            header(theme, family(&from), &input, &output, step.spec.name);
        }
        let mut progress: Box<dyn Progress> = if show_pretty && !cli.globals.quiet {
            Box::new(render::Fancy::new(theme.color))
        } else {
            Box::new(Silent)
        };
        let outcome = runner::run(
            step.spec,
            &plan,
            converter.progress_mode(),
            &job,
            progress.as_mut(),
        )?;
        if show_pretty {
            if cli.globals.quiet {
                quiet_line(&output, outcome.millis, outcome.bytes_in, outcome.bytes_out);
            } else {
                receipt(outcome.millis, outcome.bytes_in, outcome.bytes_out);
                println!();
            }
        }
        let mut argv = vec![outcome.program];
        argv.extend(outcome.args);
        reports.push(Report {
            tool: step.spec.name.into(),
            input: input.display().to_string(),
            output: output.display().to_string(),
            dry_run: false,
            skipped: false,
            millis: Some(outcome.millis),
            bytes_in: Some(outcome.bytes_in),
            bytes_out: Some(outcome.bytes_out),
            argv,
        });
    }

    if json_out {
        print_reports(&reports);
    }
    Ok(())
}

fn gather(cli: &Cli) -> Result<Option<Vec<(PathBuf, PathBuf)>>, Error> {
    match resolve_jobs(&cli.paths, cli.to.as_deref(), cli.output.as_deref())? {
        Resolved::Jobs(jobs) => Ok(Some(jobs)),
        Resolved::Interactive => {
            if !is_tty() {
                return Err(examples());
            }
            let Prompt::Answer(input) = ask_input()? else {
                return Ok(None);
            };
            Ok(prompted(input)?.map(|pair| vec![pair]))
        }
        Resolved::AskFormat { input } => {
            if !is_tty() {
                return Err(Error::Usage("pass an output file or --to".into()));
            }
            Ok(prompted(input)?.map(|pair| vec![pair]))
        }
    }
}

fn prompted(input: PathBuf) -> Result<Option<(PathBuf, PathBuf)>, Error> {
    if !input.is_file() {
        return Err(Error::Usage(format!("can't read {}", input.display())));
    }
    let from =
        ext_of(&input).ok_or_else(|| Error::Usage("input file needs an extension".into()))?;
    let specs = registry::specs();
    let reachable = reachable(&specs, &from);
    if reachable.is_empty() {
        return Err(Error::NoRoute {
            from,
            to: "?".into(),
            reachable,
        });
    }
    let options = choices(&from, &reachable);
    let Prompt::Answer(ext) = ask_format(&from, options)? else {
        return Ok(None);
    };
    Ok(Some((input.clone(), with_extension(&input, &ext))))
}

fn examples() -> Error {
    Error::Usage(
        "pass an input and an output, or --to\n\n  forma input.mkv output.mp4\n  forma notes.md --to docx"
            .into(),
    )
}

fn check_paths(input: &Path, output: &Path) -> Result<(), Error> {
    if input.is_dir() {
        return Err(Error::Usage(format!("{} is a directory", input.display())));
    }
    if output.is_dir() {
        return Err(Error::Usage(format!(
            "{} is a directory. Pass a file name.",
            output.display()
        )));
    }
    if same_file(input, output) {
        return Err(Error::Usage("input and output are the same file".into()));
    }
    Ok(())
}

fn same_file(left: &Path, right: &Path) -> bool {
    if let (Ok(left), Ok(right)) = (left.canonicalize(), right.canonicalize()) {
        return left == right;
    }
    left == right
}

fn skipped_report(input: &Path, output: &Path) -> Report {
    Report {
        tool: String::new(),
        input: input.display().to_string(),
        output: output.display().to_string(),
        dry_run: false,
        skipped: true,
        millis: None,
        bytes_in: None,
        bytes_out: None,
        argv: Vec::new(),
    }
}

fn doctor(theme: &Theme, json: bool) {
    let converters = registry::all();
    if json {
        println!("{}", doctor_json(converters));
        return;
    }
    let accent = anstyle::Style::new()
        .bold()
        .fg_color(Some(anstyle::AnsiColor::Cyan.into()));
    println!("{}\n", theme.paint(accent, "forma doctor"));
    let mut any_ready = false;
    for converter in converters {
        let spec = converter.spec();
        let bins = locate(spec);
        if ready(&bins) {
            any_ready = true;
        }
        let mut hinted = false;
        for bin in bins {
            let label = if Some(bin.name) == spec.bins.first().copied() {
                spec.name.to_string()
            } else {
                bin.name.to_string()
            };
            match bin.path {
                Some(path) => {
                    let version = short_version(bin.version.as_deref());
                    println!("  {label:<16} {version:<24} {}", path.display());
                }
                None => {
                    println!("  {label:<16} missing");
                    if !hinted {
                        println!("  {:<16} {}", "", install_hint(spec.install));
                        hinted = true;
                    }
                }
            }
        }
        for note in converter.doctor_notes() {
            println!("  {note}");
        }
    }
    if !any_ready {
        println!("\n  Run forma install to install backends.");
    }
}

fn formats(theme: &Theme, json: bool) {
    let visible = visible_groups();
    if json {
        println!("{}", formats_json(&visible));
        return;
    }
    let accent = anstyle::Style::new()
        .bold()
        .fg_color(Some(anstyle::AnsiColor::Cyan.into()));
    println!("{}\n", theme.paint(accent, "forma formats"));
    if visible.is_empty() {
        println!("  No backends are installed.");
        println!("  forma doctor");
        return;
    }
    let mut current = "";
    for group in &visible {
        if group.id != current {
            if !current.is_empty() {
                println!();
            }
            println!("{}", group.name);
            current = group.id;
        }
        println!("  {}", group.from.join(", "));
        println!("    → {}", group.to.join(", "));
    }
}

fn which(_theme: &Theme, from: &str, to: &str, json: bool) -> Result<(), Error> {
    let routed = route(from, to)?;
    let step = routed
        .steps
        .first()
        .ok_or_else(|| Error::Usage("no conversion step".into()))?;
    let converter = by_id(step.spec.id).ok_or_else(|| Error::Usage("unknown converter".into()))?;
    let job = Job::example(from, to);
    let found = locate(step.spec);
    let installed = ready(&found);
    let planned = converter.plan(&job);
    let program = found
        .first()
        .and_then(|bin| bin.path.as_ref())
        .map(|path| path.display().to_string())
        .unwrap_or_else(|| {
            step.spec
                .bins
                .first()
                .copied()
                .unwrap_or(step.spec.id)
                .to_string()
        });

    let (args, blocked) = match planned {
        Ok(plan) => (plan.preview(), None),
        Err(Error::MissingBackend { tool, hint }) => (Vec::new(), Some((tool, hint))),
        Err(err) => return Err(err),
    };

    if json {
        println!(
            "{{\"from\":\"{}\",\"to\":\"{}\",\"tool\":\"{}\",\"id\":\"{}\",\"rank\":{},\"installed\":{},\"argv\":[{}]}}",
            render::esc(from),
            render::esc(to),
            render::esc(step.spec.name),
            render::esc(step.spec.id),
            step.rank,
            installed,
            args.iter().map(|arg| format!("\"{}\"", render::esc(arg))).collect::<Vec<_>>().join(",")
        );
        return Ok(());
    }

    println!("{from} → {to}");
    println!("  tool  {}", step.spec.name);
    println!("  rank  {}", step.rank);
    if !installed {
        println!("  status  not installed");
        println!("          {}", install_hint(step.spec.install));
    }
    if let Some((tool, hint)) = blocked {
        println!("  status  {tool} is not installed");
        if !hint.is_empty() {
            println!("          {hint}");
        }
    } else {
        println!();
        command_line(&program, &args);
    }
    Ok(())
}

fn visible_groups() -> Vec<crate::core::router::Group> {
    let specs = registry::specs();
    let mut listed = groups(&specs);
    for group in &mut listed {
        if let Some(converter) = by_id(group.id) {
            let hidden = converter.unavailable_targets();
            group.to.retain(|ext| !hidden.contains(ext));
        }
    }
    listed.retain(|group| !group.to.is_empty() && tool_ready(group.id));
    listed
}

fn tool_ready(id: &str) -> bool {
    by_id(id).is_some_and(|converter| ready(&locate(converter.spec())))
}

fn short_version(version: Option<&str>) -> String {
    let Some(version) = version else {
        return "unknown".into();
    };
    let compact = version
        .split_whitespace()
        .take(4)
        .collect::<Vec<_>>()
        .join(" ");
    if compact.chars().count() > 24 {
        let end = compact
            .char_indices()
            .nth(21)
            .map(|(idx, _)| idx)
            .unwrap_or(compact.len());
        format!("{}...", &compact[..end])
    } else {
        compact
    }
}

fn doctor_json(converters: &[&dyn crate::engine::Converter]) -> String {
    let tools = converters
        .iter()
        .map(|converter| {
            let spec = converter.spec();
            let bins = locate(spec)
                .into_iter()
                .map(|bin| {
                    format!(
                        "{{\"name\":\"{}\",\"path\":{},\"version\":{}}}",
                        render::esc(bin.name),
                        json_opt_str(bin.path.as_ref().map(|path| path.display().to_string())),
                        json_opt_str(bin.version)
                    )
                })
                .collect::<Vec<_>>()
                .join(",");
            format!(
                "{{\"id\":\"{}\",\"name\":\"{}\",\"bins\":[{bins}]}}",
                render::esc(spec.id),
                render::esc(spec.name)
            )
        })
        .collect::<Vec<_>>()
        .join(",");
    format!("{{\"tools\":[{tools}]}}")
}

fn formats_json(groups: &[crate::core::router::Group]) -> String {
    let body = groups
        .iter()
        .map(|group| {
            format!(
                "{{\"id\":\"{}\",\"tool\":\"{}\",\"from\":[{}],\"to\":[{}]}}",
                render::esc(group.id),
                render::esc(group.name),
                json_strs(&group.from),
                json_strs(&group.to)
            )
        })
        .collect::<Vec<_>>()
        .join(",");
    format!("{{\"groups\":[{body}]}}")
}

fn json_strs(values: &[&str]) -> String {
    values
        .iter()
        .map(|value| format!("\"{}\"", render::esc(value)))
        .collect::<Vec<_>>()
        .join(",")
}

fn json_opt_str(value: Option<impl AsRef<str>>) -> String {
    match value {
        Some(text) => format!("\"{}\"", render::esc(text.as_ref())),
        None => "null".into(),
    }
}
