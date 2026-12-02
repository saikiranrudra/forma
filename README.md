# forma

One command for file conversion. You name the output. `forma` picks the tool.

```text
forma input.mkv output.mp4
forma notes.md --to docx
forma *.png --to webp
```

FFmpeg, ImageMagick, Pandoc, and LibreOffice stay behind that command. Adding another converter later does not add a new subcommand, and it does not change how you type a conversion.

`forma` is a single Rust binary. It does not bundle those programs. They are large, and their codecs and licenses belong with their own installers. `forma doctor` tells you exactly what to install when something is missing.

## What a run looks like

While a video conversion is running, `forma` prints a header and a progress bar. When the process exits, the bar clears and a receipt stays on screen. Sizes below are an example of that receipt, not a measured encode.

![A conversion in progress, then the receipt that replaces the bar](docs/receipt.png)

Office and markup tools are usually silent, so those runs use a labeled spinner (`starting LibreOffice`, then `writing`) instead of a percentage.

`forma which` shows which backend would run, why it won, and the command it would execute.

![forma which mkv mp4, showing FFmpeg at rank 100 and the ffmpeg command](docs/which.png)

If stdout is not a terminal, or you pass `--json`, the same run prints one JSON object and no color. `NO_COLOR` is honored.

## Getting started

You need Rust and a clone of this repository (or a Git install). `cargo install` only places the `forma` binary in `~/.cargo/bin`; FFmpeg, ImageMagick, Pandoc, and LibreOffice still come from your system package manager. Run `forma install` after install to pull in missing backends.

### 1. Install Rust

On macOS with Homebrew:

```sh
brew install rust
```

On macOS, Linux, or Windows, [rustup](https://rustup.rs) is the other install path:

```sh
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

Open a new terminal afterward so `cargo` is on your `PATH`.

### 2. Clone the repository

This repository is private, so GitHub has to recognize your account.

```sh
git clone https://github.com/saikiranrudra/forma.git
cd forma
```

### 3. Install the `forma` command

```sh
cargo install --path .
```

That builds the release binary and puts `forma` in `~/.cargo/bin`. If the shell cannot find it:

```sh
export PATH="$HOME/.cargo/bin:$PATH"
```

Check the CLI:

```sh
forma --version
```

You can skip the clone and install `main` directly if you already have access:

```sh
cargo install --git https://github.com/saikiranrudra/forma
```

### 4. Install converters

Install whatever backends are missing on this machine (brew on macOS, apt on Linux, winget on Windows):

```sh
forma install
```

That runs the same commands `forma doctor` would suggest. Use `forma install --dry-run` to print them without running, `-y` to skip confirmation, and `--with-pdf` to also install a Pandoc PDF engine when Markdown→PDF is on your list.

Check the result:

```sh
forma doctor
forma formats
```

#### Install à la carte

Install only the tools you need instead of `forma install`. On macOS:

```sh
brew install pandoc          # Markdown, HTML, and other text
brew install imagemagick     # PNG, JPG, WebP, and other images
brew install ffmpeg          # video and audio
brew install --cask libreoffice
```

PDF from Markdown also needs one of `typst`, `weasyprint`, `xelatex`, or `pdflatex`. `forma doctor` names the right package for your system, or pass `forma install --with-pdf`.

### 5. Convert a file

Make a small Markdown note and turn it into HTML:

```sh
printf '# Hello\n\nThis is forma.\n' > notes.md
forma notes.md notes.html
```

The same shape works for any pair `forma` knows:

```sh
forma input.mkv output.mp4
forma photo.png photo.webp
forma notes.md --to docx
forma report.docx report.pdf
```

`--to` writes the new file next to the source, with the same name and the new extension. A second path is the output file when you want a different name or folder.

Before a slow conversion, print the command without running it:

```sh
forma input.mkv output.mp4 --dry-run
forma which mkv mp4
```

`forma formats` lists every conversion the tools on this machine can actually run.

Release builds can later publish shell, PowerShell, and npm installers. That wiring is in [`dist-workspace.toml`](dist-workspace.toml) and uses [cargo-dist](https://github.com/axodotdev/cargo-dist). The Homebrew formula stays commented until a `homebrew-tap` repository exists.

## Commands

| You type | What happens |
| --- | --- |
| `forma input.mkv output.mp4` | Convert one file. The second path is the output. |
| `forma notes.md --to docx` | Write `notes.docx` beside the source. |
| `forma *.png --to webp` | Convert every path the shell expands. |
| `forma photo.png` | Ask which reachable format to use. |
| `forma` | Ask for the file, then the format. |
| `forma install` | Install missing backends via brew, apt, or winget. |
| `forma doctor` | Show each backend, its version, and how to install what is missing. |
| `forma formats` | List the conversions this machine can actually run. |
| `forma which mkv mp4` | Show the chosen tool, its rank, and the command. |
| `forma input.mkv output.mp4 --dry-run` | Print the command without running it. |

| Flag | Effect |
| --- | --- |
| `--preset fast\|balanced\|small` | FFmpeg CRF 28 / 23 / 18 and ImageMagick quality 70 / 85 / 95. `small` is the higher-quality end of that scale. |
| `--overwrite` | Replace an existing file. Without it, a terminal asks and a pipe refuses. |
| `--quiet` | Hide the progress bar and print one line per file. |
| `--json` | Print JSON instead of the receipt. |
| `--color auto\|always\|never` | Color the header. `auto` follows the terminal and `NO_COLOR`. |

Exit codes: `0` ok, `2` bad usage, `3` no route, `4` backend missing, `5` conversion failed.

## Which tool runs

`forma` does not guess from the file name alone and then special-case it in `main`. Each backend publishes routes: input extensions, output extensions, and a rank. The router keeps the highest rank. A tie keeps the backend that was registered earlier.

| Rank | Meaning |
| --- | --- |
| 100 | This tool owns the family. |
| 50 | A capable fallback. |
| 10 | Last resort. |

| You are converting | Backend |
| --- | --- |
| Video and audio, including animated GIF to video | FFmpeg |
| A still image into a short video | FFmpeg |
| Raster images, including GIF to PNG | ImageMagick (`magick` only) |
| Markdown, HTML, reStructuredText, and similar text | Pandoc |
| DOCX, XLSX, PPTX, and other office files to PDF | LibreOffice |
| DOCX to Markdown | Pandoc, not LibreOffice |

ImageMagick is never invoked as `convert`. On Windows that name is the disk utility.

```mermaid
flowchart LR
  user[You] --> forma[forma]
  forma --> router[Router]
  router --> ffmpeg[FFmpeg]
  router --> magick[ImageMagick]
  router --> pandoc[Pandoc]
  router --> office[LibreOffice]
```

`forma formats` is the live list. It only includes pairs the installed backends can run, so a missing PDF engine hides Markdown to PDF until you install one.

## Contributing

New backends should feel like they were always part of the command. The work is a new route in the registry, not a new way to talk to `forma`.

### Set up

```sh
git clone https://github.com/saikiranrudra/forma
cd forma
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

You need a recent stable Rust. You do not need FFmpeg or the other backends installed to run the tests. Command building is pure. Tests assert the route and the argv without spawning those programs.

### Add a backend

1. Add `src/converters/vips.rs` with a `ToolSpec`, a `plan` method, and a `ProgressMode`.
2. Register it in [`src/core/registry.rs`](src/core/registry.rs). Put the rank on the route, not in an `if` in `main`.
3. Add rows to [`tests/routes.rs`](tests/routes.rs) for the pairs you own, including any pair another backend could also claim.

`forma which`, `forma formats`, and the interactive suggestions read the registry. They pick up the new tool without a CLI change.

Use `ProgressMode::Ffmpeg` or `ProgressMode::MagickMonitor` only when the program actually prints progress. Otherwise use a spinner with honest stage labels. Do not invent a percentage.

If the tool can write somewhere other than the path the user asked for, say so on the plan and let the runner move the file. LibreOffice is the pattern: it writes into a scratch directory with its own profile, then the runner moves the result.

### Change a route

Prefer a rank change over a special case. If two tools can both do a job, give the better one a higher rank and add a test that names the winner. `tests/routes.rs` is the contract for those choices.

### Pull requests

- Keep a PR to one backend or one fix.
- Run `cargo fmt` and `cargo clippy --all-targets -- -D warnings` before you open it.
- Describe the conversion a user can newly type, or the command that was wrong.
- Do not add a per-tool flag. Shared flags are `--to`, `--preset`, `--overwrite`, `--dry-run`, `--json`, `--quiet`, and `--color`.

Questions and route disputes are welcome as issues. A short example of the input, the output you wanted, and the command `forma which` printed is enough to start.
