use crate::core::error::Error;
use crate::core::format::{ext_of, is_audio, is_still_image};
use crate::core::job::{Job, Preset};
use crate::engine::{Arg, Converter, InstallHint, Plan, ProgressMode, RouteSpec, ToolSpec};

const MEDIA: &[&str] = &[
    "mkv", "mp4", "webm", "mov", "avi", "gif", "mp3", "wav", "flac", "aac", "ogg", "m4a",
];
const STILLS: &[&str] = &[
    "png", "jpg", "jpeg", "webp", "avif", "tiff", "tif", "bmp", "heic", "heif",
];
const VIDEO: &[&str] = &["mkv", "mp4", "webm", "mov", "avi", "gif"];

const INSTALL: &[InstallHint] = &[
    InstallHint {
        os: "macos",
        command: "brew install ffmpeg",
    },
    InstallHint {
        os: "linux",
        command: "sudo apt install ffmpeg",
    },
    InstallHint {
        os: "windows",
        command: "winget install Gyan.FFmpeg",
    },
];

static SPEC: ToolSpec = ToolSpec {
    id: "ffmpeg",
    name: "FFmpeg",
    bins: &["ffmpeg", "ffprobe"],
    extra_bins: &[],
    install: INSTALL,
    routes: &[
        RouteSpec {
            from: MEDIA,
            to: MEDIA,
            rank: 100,
        },
        RouteSpec {
            from: STILLS,
            to: VIDEO,
            rank: 80,
        },
    ],
};

pub struct Ffmpeg;

pub static FFMPEG: Ffmpeg = Ffmpeg;

impl Converter for Ffmpeg {
    fn spec(&self) -> &'static ToolSpec {
        &SPEC
    }

    fn plan(&self, job: &Job) -> Result<Plan, Error> {
        plan(job)
    }

    fn progress_mode(&self) -> ProgressMode {
        ProgressMode::Ffmpeg
    }
}

fn plan(job: &Job) -> Result<Plan, Error> {
    let input_ext = ext_of(&job.input).unwrap_or_default();
    let output_ext = ext_of(&job.output).unwrap_or_default();
    let still = is_still_image(&input_ext);
    let mut args = vec![Arg::Lit("-y".into()), Arg::Lit("-hide_banner".into())];

    if still && !is_audio(&output_ext) && output_ext != "gif" {
        push(&mut args, ["-loop", "1", "-framerate", "1", "-t", "5"]);
    }
    push(&mut args, ["-i"]);
    args.push(Arg::Lit(job.input.display().to_string()));

    if is_audio(&output_ext) {
        push(&mut args, ["-vn"]);
        push_audio(&mut args, &output_ext, job.preset);
    } else {
        push_video(&mut args, &output_ext, job.preset, still);
    }

    push(&mut args, ["-progress", "pipe:1", "-nostats"]);
    args.push(Arg::Lit(job.output.display().to_string()));

    Ok(Plan {
        bin: "ffmpeg".into(),
        args,
        scratch_output: None,
    })
}

fn push_video(args: &mut Vec<Arg>, ext: &str, preset: Preset, still: bool) {
    match ext {
        "webm" => {
            push(
                args,
                ["-c:v", "libvpx-vp9", "-crf", preset.crf(), "-b:v", "0"],
            );
            if !still {
                push(args, ["-c:a", "libopus"]);
            }
        }
        "gif" => push(args, ["-loop", "0"]),
        _ => {
            push(
                args,
                [
                    "-c:v",
                    "libx264",
                    "-preset",
                    preset.x264_preset(),
                    "-crf",
                    preset.crf(),
                ],
            );
            if still {
                push(args, ["-pix_fmt", "yuv420p"]);
            } else {
                push(args, ["-c:a", "aac", "-movflags", "+faststart"]);
            }
        }
    }
}

fn push_audio(args: &mut Vec<Arg>, ext: &str, preset: Preset) {
    match ext {
        "mp3" => push(args, ["-c:a", "libmp3lame", "-q:a", preset.mp3_quality()]),
        "wav" => push(args, ["-c:a", "pcm_s16le"]),
        "flac" => push(args, ["-c:a", "flac"]),
        "aac" | "m4a" => push(args, ["-c:a", "aac", "-b:a", preset.audio_bitrate()]),
        "ogg" => push(args, ["-c:a", "libvorbis", "-q:a", preset.vorbis_quality()]),
        _ => {}
    }
}

fn push<const N: usize>(args: &mut Vec<Arg>, parts: [&str; N]) {
    args.extend(parts.into_iter().map(|part| Arg::Lit(part.to_string())));
}
