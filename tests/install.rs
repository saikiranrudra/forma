use forma::{plan_commands, BackendState, InstallOptions};

fn state(id: &'static str, command: &str, ready: bool) -> BackendState {
    BackendState {
        id,
        command: command.into(),
        ready,
    }
}

#[test]
fn nothing_to_install_when_every_backend_is_ready() {
    let states = vec![
        state("ffmpeg", "brew install ffmpeg", true),
        state("magick", "brew install imagemagick", true),
        state("pandoc", "brew install pandoc", true),
        state("libreoffice", "brew install --cask libreoffice", true),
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
    assert!(plan.commands.is_empty());
    assert_eq!(plan.skipped.len(), 4);
}

#[test]
fn missing_backends_collect_install_hints() {
    let states = vec![
        state("ffmpeg", "brew install ffmpeg", false),
        state("magick", "brew install imagemagick", true),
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
    assert_eq!(
        plan.commands,
        vec![
            "brew install ffmpeg".to_string(),
            "brew install pandoc".to_string(),
        ]
    );
    assert_eq!(plan.skipped, vec!["magick"]);
}
