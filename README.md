# Kruk Screenshots

![GitHub Release](https://img.shields.io/github/v/release/bodrovis-learning/kruk_screenshots)
![GitHub Downloads](https://img.shields.io/github/downloads/bodrovis-learning/kruk_screenshots/total)
![GitHub Stars](https://img.shields.io/github/stars/bodrovis-learning/kruk_screenshots)
![Rust](https://img.shields.io/badge/Rust-000000?logo=rust&logoColor=white)

A lightweight, cross-platform screenshot utility for Windows, macOS, and Linux, written in Rust.

Press a single keyboard shortcut to capture all your monitors and automatically save each screenshot as a separate PNG file.

No installation, no accounts, no cloud services. Your screenshots stay on your machine.

[**Download the latest release**](https://github.com/bodrovis-learning/kruk_screenshots/releases/latest)

## Features

- Capture all connected monitors with a single hotkey.
- Save each monitor as a separate lossless PNG image.
- Automatically generate unique, timestamped filenames.
- Choose where your screenshots are saved.
- Capture and save screenshots in a background worker.
- Keep existing screenshots safe from accidental overwrites.
- Run a standalone executable without an installer.
- Work entirely offline.

## Downloads

Prebuilt binaries are available on the [GitHub Releases](https://github.com/bodrovis-learning/kruk_screenshots/releases) page.

| Operating system | Architectures |
| --- | --- |
| Windows | x64, x86, ARM64 |
| macOS | Intel, Apple Silicon, Universal |
| Linux | x64, ARM64 |

> [!NOTE]
> Global keyboard shortcuts on Linux currently require X11. Wayland is not supported.

## Getting started

1. Download the archive for your operating system and architecture.
2. Extract its contents.
3. Run the executable.
4. Press the screenshot hotkey.

| Platform | Keyboard shortcut |
| --- | --- |
| Windows | <kbd>Ctrl</kbd> + <kbd>Print Screen</kbd> |
| Linux | <kbd>Ctrl</kbd> + <kbd>Print Screen</kbd> |
| macOS | <kbd>⌘</kbd> + <kbd>Shift</kbd> + <kbd>S</kbd> |

Keep the application running for as long as you need it.

On macOS, you may need to grant Screen Recording permission before capturing screenshots.

## Where are my screenshots saved?

By default, Kruk Screenshots automatically creates a `screens` directory in the current working directory.

For example, if you have two monitors, a single keypress might produce the following files:

```text
screens/
├── 1767225600-123-0-DISPLAY1.png
└── 1767225600-123-1-DISPLAY2.png
```

Each filename includes a timestamp, monitor index, and monitor name.

If a filename already exists, an additional numeric suffix is appended automatically.

### Choosing a custom directory

Pass an absolute or relative directory path as the first command-line argument.

**Windows (PowerShell)**

```powershell
.\kruk_screenshots.exe "D:\Screenshots"
```

**macOS and Linux**

```bash
./kruk_screenshots ~/Pictures/Screenshots
```

The directory is created automatically if it doesn't exist.

## Frequently asked questions

### Can I capture multiple monitors?

Yes. Kruk Screenshots captures every detected monitor and saves each image separately.

### Does it upload my screenshots anywhere?

No. Screenshots are saved locally. The application doesn't require an internet connection or communicate with a remote service.

### Does it take screenshots automatically?

No. Screenshots are only taken when you press the configured keyboard shortcut.

### What happens if I press the hotkey repeatedly?

The application processes one capture at a time and keeps up to one additional request queued. Further requests are ignored while the queue is full.

### How do I stop the application?

Press `Ctrl+C` in the terminal where you started it, or terminate the process using your operating system's task manager.

### Can I use it to capture fullscreen games?

Support depends on the operating system, game, and rendering mode.

For Windows, you might also want to try [Kruk Shot](https://github.com/bodrovis-learning/kruk-shot), a dedicated screenshot utility written in Go that uses the DXGI Desktop Duplication API.

## Building from source

Install [Rust and Cargo](https://rustup.rs/), then clone the repository.

```bash
git clone https://github.com/bodrovis-learning/kruk_screenshots.git
cd kruk_screenshots
cargo build --release --locked
```

The compiled executable will be available in `target/release/`.

Depending on your operating system, you may need additional system libraries required by [xcap](https://github.com/nashaofu/xcap).

### Running tests

```bash
cargo test --locked
```

### Code quality

```bash
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
```

### Dependencies

- [global-hotkey](https://github.com/tauri-apps/global-hotkey) — global keyboard shortcuts.
- [xcap](https://github.com/nashaofu/xcap) — cross-platform screen capture.
- [windows-sys](https://crates.io/crates/windows-sys) — native Windows APIs.

## How it was made

Curious about how to build a screenshot utility in Rust?

[Watch the original tutorial on YouTube](https://youtu.be/gva5UYcHVWM) (in Russian).

## Contributing

Bug reports, feature requests, and pull requests are welcome.

If you encounter a problem, please [open an issue](https://github.com/bodrovis-learning/kruk_screenshots/issues) and include your operating system, architecture, application version, and any relevant error messages.

## License

Copyright © [Ilya Krukowski](https://bodrovis.tech/).

Released under the [Beerware License](https://fedoraproject.org/wiki/Licensing/Beerware).