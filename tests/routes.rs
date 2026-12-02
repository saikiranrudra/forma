use std::path::{Path, PathBuf};

use forma::{plan_for, preferred, reachable, route, specs, with_extension, Job, Preset};

fn job(input: &str, output: &str) -> Job {
    Job::new(input, output, Preset::Balanced)
}

#[test]
fn mkv_to_mp4_uses_ffmpeg() {
    let routed = route("mkv", "mp4").unwrap();
    assert_eq!(routed.steps.len(), 1);
    assert_eq!(routed.steps[0].spec.id, "ffmpeg");
    assert_eq!(routed.steps[0].rank, 100);
    let plan = plan_for("ffmpeg", &job("film.mkv", "film.mp4")).unwrap();
    assert_eq!(
        plan.preview(),
        vec![
            "-y",
            "-hide_banner",
            "-i",
            "film.mkv",
            "-c:v",
            "libx264",
            "-preset",
            "medium",
            "-crf",
            "23",
            "-c:a",
            "aac",
            "-movflags",
            "+faststart",
            "-progress",
            "pipe:1",
            "-nostats",
            "film.mp4",
        ]
    );
    assert_eq!(plan.argv(None).unwrap(), plan.preview());
}

#[test]
fn preset_fast_lowers_crf() {
    let plan = plan_for("ffmpeg", &Job::new("film.mkv", "film.mp4", Preset::Fast)).unwrap();
    let args = plan.preview();
    let crf = args.iter().position(|arg| arg == "-crf").unwrap();
    assert_eq!(args[crf + 1], "28");
    let preset = args.iter().position(|arg| arg == "-preset").unwrap();
    assert_eq!(args[preset + 1], "veryfast");
}

#[test]
fn png_to_webp_uses_imagemagick() {
    let routed = route("png", "webp").unwrap();
    assert_eq!(routed.steps[0].spec.id, "imagemagick");
    let plan = plan_for("imagemagick", &job("photo.png", "photo.webp")).unwrap();
    assert_eq!(
        plan.preview(),
        vec!["-monitor", "-quality", "85", "photo.png", "photo.webp"]
    );
    assert_eq!(plan.argv(None).unwrap(), plan.preview());
}

#[test]
fn png_to_mp4_is_a_still_for_ffmpeg() {
    let routed = route("png", "mp4").unwrap();
    assert_eq!(routed.steps[0].spec.id, "ffmpeg");
    assert_eq!(routed.steps[0].rank, 80);
    let args = plan_for("ffmpeg", &job("photo.png", "photo.mp4"))
        .unwrap()
        .preview();
    assert!(args.windows(2).any(|pair| pair == ["-loop", "1"]));
    assert!(args.iter().any(|arg| arg == "-pix_fmt"));
}

#[test]
fn gif_routes_split_by_family() {
    assert_eq!(route("gif", "mp4").unwrap().steps[0].spec.id, "ffmpeg");
    assert_eq!(route("gif", "png").unwrap().steps[0].spec.id, "imagemagick");
}

#[test]
fn markup_and_office_stay_with_their_owners() {
    assert_eq!(route("md", "docx").unwrap().steps[0].spec.id, "pandoc");
    assert_eq!(
        plan_for("pandoc", &job("notes.md", "notes.docx"))
            .unwrap()
            .preview(),
        vec!["notes.md", "-o", "notes.docx"]
    );
    assert_eq!(route("docx", "md").unwrap().steps[0].spec.id, "pandoc");
    assert_eq!(
        route("docx", "pdf").unwrap().steps[0].spec.id,
        "libreoffice"
    );
    assert_eq!(
        route("xlsx", "csv").unwrap().steps[0].spec.id,
        "libreoffice"
    );
    assert_eq!(
        route("pptx", "pdf").unwrap().steps[0].spec.id,
        "libreoffice"
    );
    let office = plan_for("libreoffice", &job("notes.docx", "notes.pdf")).unwrap();
    assert_eq!(
        office.preview(),
        vec![
            "--headless",
            "-env:UserInstallation=file://forma-scratch/profile/",
            "--convert-to",
            "pdf",
            "--outdir",
            "forma-scratch/out",
            "notes.docx",
        ]
    );
    assert_eq!(office.scratch_output.as_deref(), Some("notes.pdf"));
}

#[test]
fn unknown_pair_lists_reachable_formats() {
    let err = route("mkv", "docx").unwrap_err();
    assert_eq!(err.exit_code(), 3);
    let forma::Error::NoRoute { reachable, .. } = err else {
        panic!("expected no route");
    };
    assert!(reachable.iter().any(|ext| ext == "mp4"));
    assert!(!reachable.iter().any(|ext| ext == "docx"));
    assert!(err_text_has_which(&forma::Error::NoRoute {
        from: "mkv".into(),
        to: "docx".into(),
        reachable: reachable.clone(),
    }));
}

fn err_text_has_which(err: &forma::Error) -> bool {
    err.details().contains("forma which mkv mp4")
}

#[test]
fn suggestions_prefer_a_human_default() {
    let owned = specs();
    let png = reachable(&owned, "png");
    assert_eq!(preferred("png", &png), Some("webp"));
    let mkv = reachable(&owned, "mkv");
    assert_eq!(preferred("mkv", &mkv), Some("mp4"));
    let docx = reachable(&owned, "docx");
    assert_eq!(preferred("docx", &docx), Some("pdf"));
}

#[test]
fn output_path_keeps_the_directory() {
    assert_eq!(
        with_extension(Path::new("dir/a.mkv"), "mp4"),
        PathBuf::from("dir/a.mp4")
    );
}
