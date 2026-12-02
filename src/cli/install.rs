use std::process::{Command, Stdio};

use anstyle::Style;
use inquire::Confirm;

use crate::core::error::Error;
use crate::core::registry;
use crate::engine::{install_hint, locate, pdf_engine_hint, pdf_engine_ready, ready};

use super::prompt::is_tty;
use super::render::Theme;

#[derive(Debug, Clone)]
pub struct InstallOptions {
    pub install_all: bool,
    pub dry_run: bool,
    pub yes: bool,
    pub with_pdf: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackendState {
    pub id: &'static str,
    pub command: String,
    pub ready: bool,
}

pub fn backend_states() -> Vec<BackendState> {
    registry::all()
        .iter()
        .map(|converter| {
            let spec = converter.spec();
            BackendState {
                id: spec.id,
                command: install_hint(spec.install),
                ready: ready(&locate(spec)),
            }
        })
        .collect()
}

pub fn plan_commands(states: &[BackendState], options: &InstallOptions) -> PlanResult {
    let mut commands = Vec::new();
    let mut skipped = Vec::new();

    for state in states {
        if options.install_all || !state.ready {
            push_unique(&mut commands, state.command.clone());
        } else {
            skipped.push(state.id);
        }
    }

    if options.with_pdf && should_add_pdf_engine(states, options) {
        push_unique(&mut commands, pdf_engine_hint());
    }

    PlanResult { commands, skipped }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanResult {
    pub commands: Vec<String>,
    pub skipped: Vec<&'static str>,
}

fn should_add_pdf_engine(states: &[BackendState], options: &InstallOptions) -> bool {
    if pdf_engine_ready() {
        return false;
    }
    let Some(pandoc) = states.iter().find(|state| state.id == "pandoc") else {
        return false;
    };
    pandoc.ready || options.install_all || !pandoc.ready
}

fn push_unique(commands: &mut Vec<String>, command: String) {
    if command.is_empty() {
        return;
    }
    if !commands.iter().any(|existing| existing == &command) {
        commands.push(command);
    }
}

pub fn run(options: InstallOptions, json: bool, theme: &Theme) -> Result<(), Error> {
    let states = backend_states();
    let plan = plan_commands(&states, &options);

    if json {
        println!("{}", install_json(&plan, options.dry_run));
        if plan.commands.is_empty() {
            return Ok(());
        }
        if options.dry_run {
            return Ok(());
        }
        if !options.yes && !is_tty() {
            return Err(Error::Usage(
                "pass --yes when stdout is not a terminal".into(),
            ));
        }
        if !options.yes && !confirm_install(&plan.commands)? {
            return Ok(());
        }
        return run_commands(&plan.commands);
    }

    let accent = Style::new()
        .bold()
        .fg_color(Some(anstyle::AnsiColor::Cyan.into()));

    if plan.commands.is_empty() {
        println!(
            "{}",
            theme.paint(accent, "All converter backends are already installed.")
        );
        if options.with_pdf && !pdf_engine_ready() {
            println!("  {}", pdf_engine_hint());
        }
        return Ok(());
    }

    println!("{}\n", theme.paint(accent, "forma install"));
    for command in &plan.commands {
        println!("  {command}");
    }
    if !plan.skipped.is_empty() {
        println!("\n  skipping: {}", plan.skipped.join(", "));
    }

    if options.dry_run {
        return Ok(());
    }

    if !options.yes {
        if !is_tty() {
            return Err(Error::Usage(
                "pass --yes when stdout is not a terminal".into(),
            ));
        }
        if !confirm_install(&plan.commands)? {
            println!("  cancelled");
            return Ok(());
        }
    }

    println!();
    run_commands(&plan.commands)
}

fn confirm_install(commands: &[String]) -> Result<bool, Error> {
    let count = commands.len();
    let noun = if count == 1 { "command" } else { "commands" };
    match Confirm::new(&format!("Run {count} install {noun}?"))
        .with_default(false)
        .prompt()
    {
        Ok(value) => Ok(value),
        Err(inquire::InquireError::OperationCanceled)
        | Err(inquire::InquireError::OperationInterrupted) => Ok(false),
        Err(other) => Err(Error::Usage(other.to_string())),
    }
}

fn run_commands(commands: &[String]) -> Result<(), Error> {
    for command in commands {
        execute_shell(command)?;
    }
    Ok(())
}

fn execute_shell(command: &str) -> Result<(), Error> {
    let status = shell_command(command)
        .stdin(Stdio::inherit())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit())
        .status()?;
    if status.success() {
        return Ok(());
    }
    Err(Error::Failed {
        tool: "forma install".into(),
        message: format!("command failed: {command}"),
    })
}

#[cfg(unix)]
fn shell_command(command: &str) -> Command {
    let mut cmd = Command::new("sh");
    cmd.arg("-c").arg(command);
    cmd
}

#[cfg(windows)]
fn shell_command(command: &str) -> Command {
    let mut cmd = Command::new("cmd");
    cmd.arg("/C").arg(command);
    cmd
}

fn install_json(plan: &PlanResult, dry_run: bool) -> String {
    let commands = plan
        .commands
        .iter()
        .map(|command| format!("\"{}\"", escape_json(command)))
        .collect::<Vec<_>>()
        .join(",");
    let skipped = plan
        .skipped
        .iter()
        .map(|id| format!("\"{id}\""))
        .collect::<Vec<_>>()
        .join(",");
    format!(
        "{{\"commands\":[{commands}],\"skipped\":[{skipped}],\"dry_run\":{dry_run},\"ran\":{}}}",
        !dry_run && !plan.commands.is_empty()
    )
}

fn escape_json(text: &str) -> String {
    text.replace('\\', "\\\\").replace('"', "\\\"")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(id: &'static str, command: &str, ready: bool) -> BackendState {
        BackendState {
            id,
            command: command.into(),
            ready,
        }
    }

    #[test]
    fn skips_ready_backends_by_default() {
        let states = vec![
            state("ffmpeg", "brew install ffmpeg", true),
            state("pandoc", "brew install pandoc", false),
        ];
        let plan = plan_commands(
            &states,
            &InstallOptions {
                install_all: false,
                dry_run: false,
                yes: false,
                with_pdf: false,
            },
        );
        assert_eq!(plan.commands, vec!["brew install pandoc".to_string()]);
        assert_eq!(plan.skipped, vec!["ffmpeg"]);
    }

    #[test]
    fn install_all_includes_every_backend() {
        let states = vec![
            state("ffmpeg", "brew install ffmpeg", true),
            state("pandoc", "brew install pandoc", true),
        ];
        let plan = plan_commands(
            &states,
            &InstallOptions {
                install_all: true,
                dry_run: false,
                yes: false,
                with_pdf: false,
            },
        );
        assert_eq!(
            plan.commands,
            vec![
                "brew install ffmpeg".to_string(),
                "brew install pandoc".to_string(),
            ]
        );
        assert!(plan.skipped.is_empty());
    }

    #[test]
    fn dedupes_identical_commands() {
        let states = vec![
            state("ffmpeg", "brew install ffmpeg", false),
            state("magick", "brew install ffmpeg", false),
        ];
        let plan = plan_commands(
            &states,
            &InstallOptions {
                install_all: false,
                dry_run: false,
                yes: false,
                with_pdf: false,
            },
        );
        assert_eq!(plan.commands, vec!["brew install ffmpeg".to_string()]);
    }

    #[test]
    fn with_pdf_appends_engine_hint() {
        let states = vec![state("pandoc", "brew install pandoc", false)];
        let plan = plan_commands(
            &states,
            &InstallOptions {
                install_all: false,
                dry_run: false,
                yes: false,
                with_pdf: true,
            },
        );
        assert_eq!(plan.commands.len(), 2);
        assert_eq!(plan.commands[0], "brew install pandoc");
        assert_eq!(plan.commands[1], pdf_engine_hint());
    }
}
