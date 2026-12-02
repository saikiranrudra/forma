use std::fs;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::core::error::Error;
use crate::core::job::Job;

use super::progress::{parse_ffmpeg_us, parse_percent, Progress, ProgressMode, Tick};
use super::{locate, ready, Plan, ToolSpec};

#[derive(Debug)]
pub struct Outcome {
    pub program: String,
    pub args: Vec<String>,
    pub millis: u128,
    pub bytes_in: u64,
    pub bytes_out: u64,
}

#[derive(Clone, Copy)]
enum Pipe {
    Out,
    Err,
}

struct Line {
    pipe: Pipe,
    text: String,
}

pub fn run(
    spec: &ToolSpec,
    plan: &Plan,
    mode: ProgressMode,
    job: &Job,
    progress: &mut dyn Progress,
) -> Result<Outcome, Error> {
    let found = locate(spec);
    if !ready(&found) {
        return Err(super::missing(spec));
    }
    let program = found[0].path.clone().expect("ready bin");
    let started = Instant::now();
    let duration = ffmpeg_duration(mode, &found, &job.input);

    let scratch = if needs_scratch(plan) {
        Some(Scratch::create()?)
    } else {
        None
    };
    let args = plan.argv(scratch.as_ref().map(|dir| dir.path.as_path()))?;
    announce(mode, progress, duration);

    let mut child = Command::new(&program)
        .args(&args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|err| Error::Failed {
            tool: spec.name.into(),
            message: err.to_string(),
        })?;

    if let ProgressMode::Spinner { stages } = mode {
        if let Some(label) = stages.get(1) {
            progress.tick(Tick {
                fraction: None,
                message: (*label).into(),
            });
        }
    }

    let stdout = child.stdout.take().ok_or_else(|| Error::Failed {
        tool: spec.name.into(),
        message: "could not read stdout".into(),
    })?;
    let stderr = child.stderr.take().ok_or_else(|| Error::Failed {
        tool: spec.name.into(),
        message: "could not read stderr".into(),
    })?;
    let (tx, rx) = mpsc::channel();
    let err_tx = tx.clone();
    thread::spawn(move || copy_lines(stdout, Pipe::Out, tx));
    thread::spawn(move || copy_lines(stderr, Pipe::Err, err_tx));

    let mut stderr_log = String::new();
    while let Ok(line) = rx.recv() {
        match (&line.pipe, mode) {
            (Pipe::Out, ProgressMode::Ffmpeg) => {
                if let Some(micros) = parse_ffmpeg_us(&line.text) {
                    let fraction =
                        duration.map(|total| micros as f64 / (total.as_secs_f64() * 1_000_000.0));
                    let message = match duration {
                        Some(total) => format!(
                            "{} / {}",
                            super::progress::clock(Duration::from_micros(
                                micros.min(u128::from(u64::MAX)) as u64
                            )),
                            super::progress::clock(total)
                        ),
                        None => super::progress::clock(Duration::from_micros(
                            micros.min(u128::from(u64::MAX)) as u64,
                        )),
                    };
                    progress.tick(Tick { fraction, message });
                }
            }
            (Pipe::Err, ProgressMode::MagickMonitor) => {
                if let Some(percent) = parse_percent(&line.text) {
                    progress.tick(Tick {
                        fraction: Some(f64::from(percent) / 100.0),
                        message: String::new(),
                    });
                }
                push_tail(&mut stderr_log, &line.text);
            }
            (Pipe::Err, _) => push_tail(&mut stderr_log, &line.text),
            (Pipe::Out, _) => {}
        }
    }

    let status = child.wait().map_err(|err| Error::Failed {
        tool: spec.name.into(),
        message: err.to_string(),
    })?;
    if !status.success() {
        let code = status.code().unwrap_or(1);
        let detail = if stderr_log.trim().is_empty() {
            format!("exited with status {code}")
        } else {
            format!("exited with status {code}\n{}", stderr_log.trim())
        };
        return Err(Error::Failed {
            tool: spec.name.into(),
            message: detail,
        });
    }

    if let Some(name) = &plan.scratch_output {
        let dir = scratch.as_ref().ok_or_else(|| Error::Failed {
            tool: spec.name.into(),
            message: "internal: scratch output missing".into(),
        })?;
        let produced = find_produced(&dir.path.join("out"), name, spec.name)?;
        place(&produced, &job.output).map_err(|err| Error::Failed {
            tool: spec.name.into(),
            message: err.to_string(),
        })?;
    }

    progress.finish();
    Ok(Outcome {
        program: program.display().to_string(),
        args,
        millis: started.elapsed().as_millis(),
        bytes_in: file_len(&job.input),
        bytes_out: file_len(&job.output),
    })
}

fn announce(mode: ProgressMode, progress: &mut dyn Progress, duration: Option<Duration>) {
    let message = match mode {
        ProgressMode::Spinner { stages } => {
            stages.first().copied().unwrap_or("converting").to_string()
        }
        ProgressMode::Ffmpeg => duration
            .map(|total| format!("00:00 / {}", super::progress::clock(total)))
            .unwrap_or_else(|| "reading".into()),
        ProgressMode::MagickMonitor => "reading".into(),
    };
    progress.tick(Tick {
        fraction: duration.map(|_| 0.0),
        message,
    });
}

fn ffmpeg_duration(
    mode: ProgressMode,
    found: &[super::FoundBin],
    input: &Path,
) -> Option<Duration> {
    if !matches!(mode, ProgressMode::Ffmpeg) {
        return None;
    }
    let ffprobe = found.get(1).and_then(|bin| bin.path.as_deref())?;
    let output = Command::new(ffprobe)
        .args([
            "-v",
            "error",
            "-show_entries",
            "format=duration",
            "-of",
            "default=noprint_wrappers=1:nokey=1",
        ])
        .arg(input)
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&output.stdout);
    let seconds: f64 = text.trim().parse().ok()?;
    if seconds.is_finite() && seconds > 0.0 {
        Some(Duration::from_secs_f64(seconds))
    } else {
        None
    }
}

fn needs_scratch(plan: &Plan) -> bool {
    plan.scratch_output.is_some()
        || plan
            .args
            .iter()
            .any(|arg| matches!(arg, super::Arg::ProfileEnv | super::Arg::ScratchOut))
}

fn copy_lines<R>(reader: R, pipe: Pipe, tx: mpsc::Sender<Line>)
where
    R: Read,
{
    for line in BufReader::new(reader).lines() {
        let Ok(text) = line else {
            break;
        };
        if tx.send(Line { pipe, text }).is_err() {
            break;
        }
    }
}

fn push_tail(buf: &mut String, line: &str) {
    buf.push_str(line);
    buf.push('\n');
    if buf.len() > 4_000 {
        let extra = buf.len() - 4_000;
        buf.drain(..extra);
    }
}

fn find_produced(dir: &Path, expected: &str, tool: &str) -> Result<PathBuf, Error> {
    let exact = dir.join(expected);
    if exact.is_file() {
        return Ok(exact);
    }
    let mut files = Vec::new();
    let entries = fs::read_dir(dir).map_err(|err| Error::Failed {
        tool: tool.into(),
        message: err.to_string(),
    })?;
    for entry in entries {
        let entry = entry.map_err(|err| Error::Failed {
            tool: tool.into(),
            message: err.to_string(),
        })?;
        if entry.path().is_file() {
            files.push(entry.path());
        }
    }
    if files.len() == 1 {
        return Ok(files.remove(0));
    }
    Err(Error::Failed {
        tool: tool.into(),
        message: format!("no output named {expected}"),
    })
}

fn place(from: &Path, to: &Path) -> std::io::Result<()> {
    if let Some(parent) = to.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }
    if to.exists() {
        fs::remove_file(to)?;
    }
    if fs::rename(from, to).is_ok() {
        return Ok(());
    }
    fs::copy(from, to)?;
    fs::remove_file(from)?;
    Ok(())
}

fn file_len(path: &Path) -> u64 {
    fs::metadata(path).map(|meta| meta.len()).unwrap_or(0)
}

struct Scratch {
    path: PathBuf,
}

impl Scratch {
    fn create() -> Result<Self, Error> {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let path = std::env::temp_dir().join(format!("forma-{}-{nanos}", std::process::id()));
        fs::create_dir_all(path.join("out"))?;
        Ok(Self { path })
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}
