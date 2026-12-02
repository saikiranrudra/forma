use std::io::IsTerminal;
use std::path::Path;
use std::time::Duration;

use anstyle::{AnsiColor, Style};
use indicatif::{ProgressBar, ProgressStyle};

use crate::core::error::Error;
use crate::engine::progress::{human_bytes, human_time, size_delta, Progress, Tick};

use super::args::ColorMode;

pub struct Theme {
    pub color: bool,
}

impl Theme {
    pub fn decide(mode: ColorMode, json: bool) -> Self {
        let color = !json
            && match mode {
                ColorMode::Always => true,
                ColorMode::Never => false,
                ColorMode::Auto => {
                    std::env::var_os("NO_COLOR").is_none() && std::io::stdout().is_terminal()
                }
            };
        Self { color }
    }

    pub fn paint(&self, style: Style, text: &str) -> String {
        if !self.color {
            text.to_string()
        } else {
            format!("{style}{text}{style:#}")
        }
    }
}

pub fn header(theme: &Theme, kind: &str, input: &Path, output: &Path, tool: &str) {
    let accent = Style::new().bold().fg_color(Some(AnsiColor::Cyan.into()));
    let dim = Style::new().dimmed();
    println!(
        "{} · {}",
        theme.paint(accent, "forma"),
        theme.paint(dim, kind)
    );
    println!("  {}  →  {}", input.display(), output.display());
    println!("  via {tool}");
    println!();
}

pub fn receipt(millis: u128, bytes_in: u64, bytes_out: u64) {
    println!("  {}", summary(millis, bytes_in, bytes_out));
}

pub fn quiet_line(output: &Path, millis: u128, bytes_in: u64, bytes_out: u64) {
    println!(
        "  {}  {}",
        output.display(),
        summary(millis, bytes_in, bytes_out)
    );
}

fn summary(millis: u128, bytes_in: u64, bytes_out: u64) -> String {
    let mut line = format!("done in {}", human_time(millis));
    if bytes_in > 0 && bytes_out > 0 {
        line.push_str(&format!(
            " · {} → {}",
            human_bytes(bytes_in),
            human_bytes(bytes_out)
        ));
        if let Some(delta) = size_delta(bytes_in, bytes_out) {
            line.push_str(" · ");
            line.push_str(&delta);
        }
    }
    line
}

pub fn command_line(program: &str, args: &[String]) {
    println!("  {}", format_argv(program, args));
}

pub fn format_argv(program: &str, args: &[String]) -> String {
    std::iter::once(program.to_string())
        .chain(args.iter().cloned())
        .map(|part| quote(&part))
        .collect::<Vec<_>>()
        .join(" ")
}

fn quote(part: &str) -> String {
    if part.contains([' ', '"']) {
        format!("\"{}\"", part.replace('"', "\\\""))
    } else {
        part.to_string()
    }
}

pub fn eprint_error(err: &Error) {
    eprintln!("{err}{}", err.details());
}

pub struct Report {
    pub tool: String,
    pub input: String,
    pub output: String,
    pub dry_run: bool,
    pub skipped: bool,
    pub millis: Option<u128>,
    pub bytes_in: Option<u64>,
    pub bytes_out: Option<u64>,
    pub argv: Vec<String>,
}

pub fn print_reports(reports: &[Report]) {
    if reports.len() == 1 {
        println!("{}", report_json(&reports[0]));
        return;
    }
    let body = reports
        .iter()
        .map(report_json)
        .collect::<Vec<_>>()
        .join(",");
    println!("[{body}]");
}

fn report_json(report: &Report) -> String {
    let argv = report
        .argv
        .iter()
        .map(|part| format!("\"{}\"", esc(part)))
        .collect::<Vec<_>>()
        .join(",");
    format!(
        "{{\"tool\":\"{}\",\"input\":\"{}\",\"output\":\"{}\",\"dry_run\":{},\"skipped\":{},\"ms\":{},\"bytes_in\":{},\"bytes_out\":{},\"argv\":[{argv}]}}",
        esc(&report.tool),
        esc(&report.input),
        esc(&report.output),
        report.dry_run,
        report.skipped,
        json_opt_u128(report.millis),
        json_opt_u64(report.bytes_in),
        json_opt_u64(report.bytes_out),
    )
}

fn json_opt_u128(value: Option<u128>) -> String {
    value
        .map(|n| n.to_string())
        .unwrap_or_else(|| "null".into())
}

fn json_opt_u64(value: Option<u64>) -> String {
    value
        .map(|n| n.to_string())
        .unwrap_or_else(|| "null".into())
}

pub fn esc(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            ch if ch.is_control() => out.push_str(&format!("\\u{:04x}", u32::from(ch))),
            ch => out.push(ch),
        }
    }
    out
}

pub struct Fancy {
    color: bool,
    bar: Option<ProgressBar>,
    determinate: bool,
}

impl Fancy {
    pub fn new(color: bool) -> Self {
        Self {
            color,
            bar: None,
            determinate: false,
        }
    }
}

impl Progress for Fancy {
    fn tick(&mut self, tick: Tick) {
        let want_bar = tick.fraction.is_some();
        if self.bar.is_none() || (want_bar && !self.determinate) {
            if let Some(old) = self.bar.take() {
                old.finish_and_clear();
            }
            self.determinate = want_bar;
            self.bar = Some(if want_bar {
                bar(self.color)
            } else {
                spinner(self.color)
            });
        }
        let Some(bar) = self.bar.as_ref() else {
            return;
        };
        if let Some(fraction) = tick.fraction {
            bar.set_position((fraction.clamp(0.0, 1.0) * 100.0) as u64);
        }
        bar.set_message(tick.message);
    }

    fn finish(&mut self) {
        if let Some(bar) = self.bar.take() {
            bar.finish_and_clear();
        }
    }
}

fn bar(color: bool) -> ProgressBar {
    let bar = ProgressBar::new(100);
    let template = if color {
        "  {bar:16.cyan/blue}  {percent:>3}%   {msg}"
    } else {
        "  {bar:16}  {percent:>3}%   {msg}"
    };
    if let Ok(style) = ProgressStyle::with_template(template) {
        bar.set_style(style.progress_chars("█░"));
    }
    bar
}

fn spinner(color: bool) -> ProgressBar {
    let bar = ProgressBar::new_spinner();
    let template = if color {
        "  {spinner:.cyan} {msg}"
    } else {
        "  {spinner} {msg}"
    };
    if let Ok(style) = ProgressStyle::with_template(template) {
        bar.set_style(style);
    }
    bar.enable_steady_tick(Duration::from_millis(80));
    bar
}
