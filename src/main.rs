#![warn(clippy::all, clippy::pedantic)]
#![allow(clippy::missing_errors_doc, clippy::missing_panics_doc)]

use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use std::env;
use std::fs::{self, OpenOptions};
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, SyncSender, TrySendError};
use std::thread;
use std::time::{SystemTime, UNIX_EPOCH};
use xcap::image::{ImageFormat, RgbaImage};
use xcap::Monitor;

#[cfg(target_os = "windows")]
use std::ptr::null_mut;
#[cfg(target_os = "windows")]
use windows_sys::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GetMessageW, TranslateMessage, MSG,
};

#[cfg(target_os = "macos")]
#[link(name = "Carbon", kind = "framework")]
unsafe extern "C" {
    fn RunCurrentEventLoop(timeout: f64) -> i32;
}

const TARGET_DIR: &str = "screens";

fn main() -> io::Result<()> {
    let screens_dir = resolve_screens_dir()?;
    ensure_dir_exists(&screens_dir)?;

    let hotkey = screenshot_hotkey();

    let manager = GlobalHotKeyManager::new()
        .map_err(|e| io::Error::other(format!("Failed to create hotkey manager: {e}")))?;

    manager
        .register(hotkey)
        .map_err(|e| io::Error::other(format!("Failed to register hotkey: {e}")))?;

    // The hotkey manager stays on this thread until the scope ends.
    thread::scope(|scope| {
        let (sender, receiver) = mpsc::sync_channel::<()>(1);

        thread::Builder::new()
            .name("screenshot-worker".into())
            .spawn_scoped(scope, move || {
                for () in receiver {
                    if let Err(err) = capture_all_monitors(&screens_dir) {
                        eprintln!("Screenshot failed: {err}");
                    }
                }
            })?;

        let result = run_event_loop(&sender, hotkey);
        // Close the queue before the scope joins the worker, even on error.
        drop(sender);
        result
    })
}

// Windows requires a native message loop on the thread
// where GlobalHotKeyManager was created.
#[cfg(target_os = "windows")]
fn run_event_loop(sender: &SyncSender<()>, hotkey: HotKey) -> io::Result<()> {
    let receiver = GlobalHotKeyEvent::receiver();

    // SAFETY: MSG is a plain Win32 structure that can be zero-initialized.
    let mut msg: MSG = unsafe { std::mem::zeroed() };

    loop {
        // SAFETY: msg is a valid, writable MSG structure.
        let ret = unsafe { GetMessageW(&raw mut msg, null_mut(), 0, 0) };

        match ret {
            -1 => return Err(io::Error::last_os_error()),
            0 => break,
            _ => {}
        }

        // SAFETY: GetMessageW successfully initialized msg.
        unsafe {
            TranslateMessage(&raw const msg);
            DispatchMessageW(&raw const msg);
        }

        while let Ok(event) = receiver.try_recv() {
            handle_hotkey_event(event, hotkey, sender)?;
        }
    }

    Ok(())
}

// Linux X11 receives hotkey events through a channel.
#[cfg(target_os = "linux")]
fn run_event_loop(sender: &SyncSender<()>, hotkey: HotKey) -> io::Result<()> {
    let receiver = GlobalHotKeyEvent::receiver();

    loop {
        let event = receiver
            .recv()
            .map_err(|e| io::Error::other(format!("Failed to receive hotkey event: {e}")))?;

        handle_hotkey_event(event, hotkey, sender)?;
    }
}

// Carbon hotkey events require a native event loop on the main thread.
#[cfg(target_os = "macos")]
fn run_event_loop(sender: &SyncSender<()>, hotkey: HotKey) -> io::Result<()> {
    const NO_ERR: i32 = 0;
    const EVENT_LOOP_TIMED_OUT_ERR: i32 = -9875;
    const EVENT_LOOP_QUIT_ERR: i32 = -9876;
    const EVENT_LOOP_TIMEOUT: f64 = 0.1;

    let receiver = GlobalHotKeyEvent::receiver();

    loop {
        // SAFETY: RunCurrentEventLoop is invoked on the main thread,
        // where GlobalHotKeyManager was initialized.
        let status = unsafe { RunCurrentEventLoop(EVENT_LOOP_TIMEOUT) };

        match status {
            NO_ERR | EVENT_LOOP_TIMED_OUT_ERR => {}
            EVENT_LOOP_QUIT_ERR => break,
            _ => {
                return Err(io::Error::other(format!(
                    "RunCurrentEventLoop failed: OSStatus {status}"
                )));
            }
        }

        while let Ok(event) = receiver.try_recv() {
            handle_hotkey_event(event, hotkey, sender)?;
        }
    }

    Ok(())
}

fn handle_hotkey_event(
    event: GlobalHotKeyEvent,
    hotkey: HotKey,
    sender: &SyncSender<()>,
) -> io::Result<()> {
    if is_matching_press(event, hotkey) {
        request_capture(sender)?;
    }
    Ok(())
}

fn request_capture(sender: &SyncSender<()>) -> io::Result<()> {
    match sender.try_send(()) {
        // Keep at most one pending request while the worker is busy.
        Ok(()) | Err(TrySendError::Full(())) => Ok(()),
        Err(TrySendError::Disconnected(())) => Err(io::Error::new(
            io::ErrorKind::BrokenPipe,
            "Screenshot worker disconnected",
        )),
    }
}

fn is_matching_press(event: GlobalHotKeyEvent, hotkey: HotKey) -> bool {
    event.id == hotkey.id() && event.state == HotKeyState::Pressed
}

#[cfg(not(target_os = "macos"))]
fn screenshot_hotkey() -> HotKey {
    HotKey::new(Some(Modifiers::CONTROL), Code::PrintScreen)
}

// Standard Mac keyboards do not have a Print Screen key.
#[cfg(target_os = "macos")]
fn screenshot_hotkey() -> HotKey {
    HotKey::new(Some(Modifiers::META | Modifiers::SHIFT), Code::KeyS)
}

/// Resolves the screenshots directory relative to the working directory,
/// unless an absolute path is supplied as the first CLI argument.
fn resolve_screens_dir() -> io::Result<PathBuf> {
    let dir = env::args_os()
        .nth(1)
        .map_or_else(|| PathBuf::from(TARGET_DIR), PathBuf::from);

    if dir.is_absolute() {
        Ok(dir)
    } else {
        Ok(env::current_dir()?.join(dir))
    }
}

fn ensure_dir_exists(dir: &Path) -> io::Result<()> {
    fs::create_dir_all(dir).map_err(|e| {
        io::Error::new(
            e.kind(),
            format!("Failed to create directory '{}': {e}", dir.display()),
        )
    })
}

/// Captures every available monitor, continuing if an individual
/// monitor fails. Returns combined errors after processing all monitors.
fn capture_all_monitors(screens_dir: &Path) -> io::Result<()> {
    ensure_dir_exists(screens_dir)?;

    let monitors = Monitor::all()
        .map_err(|e| io::Error::other(format!("Failed to enumerate monitors: {e}")))?;

    if monitors.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "No monitors detected for capture",
        ));
    }

    let timestamp = filename_timestamp()?;
    let mut errors = Vec::new();

    for (idx, monitor) in monitors.into_iter().enumerate() {
        let monitor_name = monitor.name().unwrap_or_default();

        let safe_name = {
            let name = normalized(&monitor_name);

            if name.is_empty() {
                format!("monitor{idx}")
            } else {
                name
            }
        };

        let image = match monitor.capture_image() {
            Ok(image) => image,
            Err(err) => {
                errors.push(format!("Monitor #{idx} ({safe_name}): {err}"));
                continue;
            }
        };

        let filename_stem = format!("{timestamp}-{idx}-{safe_name}");

        if let Err(err) = save_png_unique(&image, screens_dir, &filename_stem) {
            errors.push(format!("Monitor #{idx} ({safe_name}): {err}"));
        }
    }

    if errors.is_empty() {
        Ok(())
    } else {
        Err(io::Error::other(errors.join("; ")))
    }
}

/// Saves a PNG without ever overwriting an existing screenshot.
///
/// If the filename already exists, appends an increasing numeric suffix.
/// Removes partially written files when encoding or writing fails.
fn save_png_unique(
    image: &RgbaImage,
    screens_dir: &Path,
    filename_stem: &str,
) -> io::Result<PathBuf> {
    let mut suffix = 0_u64;

    loop {
        let filename = if suffix == 0 {
            format!("{filename_stem}.png")
        } else {
            format!("{filename_stem}-{suffix}.png")
        };

        let full_path = screens_dir.join(filename);

        let file = match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&full_path)
        {
            Ok(file) => file,
            Err(err) if err.kind() == io::ErrorKind::AlreadyExists => {
                suffix = suffix
                    .checked_add(1)
                    .ok_or_else(|| io::Error::other("Screenshot filename counter overflow"))?;
                continue;
            }
            Err(err) => {
                return Err(io::Error::new(
                    err.kind(),
                    format!("Failed to create '{}': {err}", full_path.display()),
                ));
            }
        };

        let result = (|| -> io::Result<()> {
            let mut writer = BufWriter::new(file);

            image
                .write_to(&mut writer, ImageFormat::Png)
                .map_err(io::Error::other)?;

            writer.flush()
        })();

        if let Err(err) = result {
            // Best-effort cleanup of an incomplete PNG.
            let _ = fs::remove_file(&full_path);

            return Err(io::Error::new(
                err.kind(),
                format!("Failed to save '{}': {err}", full_path.display()),
            ));
        }

        return Ok(full_path);
    }
}

/// Returns a timestamp formatted as Unix seconds and milliseconds.
/// Uniqueness is guaranteed by `save_png_unique`, not by the timestamp.
fn filename_timestamp() -> io::Result<String> {
    let duration = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| io::Error::other(format!("System clock error: {e}")))?;

    Ok(format!(
        "{}-{:03}",
        duration.as_secs(),
        duration.subsec_millis()
    ))
}

/// Converts a monitor name to a filesystem-friendly string.
fn normalized(s: &str) -> String {
    let mut out = String::with_capacity(s.len());

    for c in s.chars() {
        if c.is_ascii_alphanumeric() || c == '-' {
            out.push(c);
        } else if !out.is_empty() && !out.ends_with('_') {
            out.push('_');
        }
    }

    if out.ends_with('_') {
        out.pop();
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::TryRecvError;

    #[test]
    fn only_one_request_can_wait() {
        let (sender, receiver) = mpsc::sync_channel(1);
        request_capture(&sender).unwrap();
        request_capture(&sender).unwrap();
        assert_eq!(receiver.try_recv(), Ok(()));
        assert_eq!(receiver.try_recv(), Err(TryRecvError::Empty));

        request_capture(&sender).unwrap();
        drop(sender);
        assert_eq!(receiver.try_recv(), Ok(()));
        assert_eq!(receiver.try_recv(), Err(TryRecvError::Disconnected));
    }

    #[test]
    fn worker_disconnect_is_reported() {
        let (sender, receiver) = mpsc::sync_channel(1);
        drop(receiver);
        assert_eq!(
            request_capture(&sender).unwrap_err().kind(),
            io::ErrorKind::BrokenPipe
        );
    }

    #[test]
    fn monitor_names_are_filename_safe() {
        assert_eq!(normalized(r"\\.\DISPLAY1"), "DISPLAY1");
        assert_eq!(normalized("  LG___Ultra Gear-2  "), "LG_Ultra_Gear-2");
        assert_eq!(normalized("Монитор"), "");
    }
}
