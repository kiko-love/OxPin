//! Accept compositor bindings such as `oxpin --capture` without grabbing
//! keyboard events or opening another settings window. Only the user's own
//! private runtime directory is used. No paths, pixels or text are accepted.
use oxpin_ui::UiEvent;
use std::{
    fs::File,
    os::unix::{fs::MetadataExt, net::UnixDatagram},
    time::Instant,
};

fn action(code: u8) -> UiEvent {
    match code {
        1 => UiEvent::Capture(Instant::now()),
        2 => UiEvent::CaptureText(Instant::now()),
        3 => UiEvent::PinClipboard,
        _ => UiEvent::OpenSettings,
    }
}
pub fn attach(events: async_channel::Sender<UiEvent>) -> anyhow::Result<bool> {
    let code = std::env::args()
        .find_map(|a| match a.as_str() {
            "--capture" => Some(1),
            "--ocr" => Some(2),
            "--pin" => Some(3),
            "--background" => Some(4),
            _ => None,
        })
        .unwrap_or(0);
    let wayland = oxpin_capture::is_wayland();
    let base = dirs::runtime_dir().filter(|p| {
        p.is_absolute()
            && p.metadata()
                .is_ok_and(|m| m.is_dir() && m.mode() & 0o077 == 0)
    });
    let Some(base) = base else {
        // X11 can still start and register its native hotkeys without IPC.
        anyhow::ensure!(!wayland, "请检查 Wayland 会话的 XDG_RUNTIME_DIR 及目录权限");
        if code != 4 {
            let _ = events.try_send(action(code));
        }
        return Ok(true);
    };
    let prefix = if wayland {
        "oxpin-wayland"
    } else {
        "oxpin-x11"
    };
    let path = base.join(format!("{prefix}.sock"));
    let lock = File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(base.join(format!("{prefix}.lock")))?;
    match lock.try_lock() {
        Ok(()) => {}
        Err(std::fs::TryLockError::WouldBlock) => {
            if code != 4 {
                let client = UnixDatagram::unbound()?;
                client.set_nonblocking(true)?;
                client.send_to(&[code], path)?;
            }
            return Ok(false);
        }
        Err(std::fs::TryLockError::Error(e)) => return Err(e.into()),
    }
    use std::os::unix::fs::FileTypeExt;
    if path
        .symlink_metadata()
        .is_ok_and(|m| m.file_type().is_socket())
    {
        std::fs::remove_file(&path)?;
    }
    let socket = UnixDatagram::bind(&path)?;
    if code != 4 {
        let _ = events.try_send(action(code));
    }
    std::thread::spawn(move || {
        let _owner = lock;
        let mut buf = [0; 2];
        while let Ok(n) = socket.recv(&mut buf) {
            if n == 1 && buf[0] <= 3 && events.try_send(action(buf[0])).is_err() {
                break;
            }
        }
    });
    Ok(true)
}
