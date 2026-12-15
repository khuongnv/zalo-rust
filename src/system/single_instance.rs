//! Cơ chế chống mở trùng ứng dụng (single-instance guard) thuần Rust đa nền tảng:
//! - **Linux / macOS:** Unix domain socket cục bộ (`<runtime_or_data_dir>/zalux-r.sock`).
//!   Instance thứ 2 gửi lệnh `SHOW` rồi thoát êm; instance chính nhận lệnh và nổi cửa sổ chính lên trước.
//! - **Windows:** Win32 Named Mutex (`Local\ZaluxSingleInstanceMutex`) + auto-reset Named Event
//!   (`Local\ZaluxShowMainEvent`). Instance thứ 2 báo hiệu Event rồi thoát êm; luồng nền nhẹ ở
//!   instance chính gọi `tray::request_show_main()`.
//!
//! Có thể tắt khi test/debug nhiều bản song song bằng `ZALUX_ALLOW_MULTI_INSTANCE=1`.

use tracing::{debug, info};

/// Giữ tài nguyên khoá single-instance sống xuyên suốt vòng đời tiến trình chính.
pub struct InstanceGuard {
    #[cfg(unix)]
    socket_path: Option<std::path::PathBuf>,
    #[cfg(target_os = "windows")]
    _mutex_handle: usize,
    #[cfg(target_os = "windows")]
    _event_handle: usize,
}

#[cfg(unix)]
impl Drop for InstanceGuard {
    fn drop(&mut self) {
        if let Some(p) = self.socket_path.take() {
            let _ = std::fs::remove_file(p);
        }
    }
}

#[cfg(target_os = "windows")]
impl Drop for InstanceGuard {
    fn drop(&mut self) {
        use windows_sys::Win32::Foundation::CloseHandle;
        unsafe {
            if self._event_handle != 0 {
                let _ = CloseHandle(self._event_handle as _);
            }
            if self._mutex_handle != 0 {
                let _ = CloseHandle(self._mutex_handle as _);
            }
        }
    }
}

static ACTIVE_GUARD: std::sync::OnceLock<std::sync::Mutex<Option<InstanceGuard>>> =
    std::sync::OnceLock::new();

pub fn store_current_guard(guard: InstanceGuard) {
    let lock = ACTIVE_GUARD.get_or_init(|| std::sync::Mutex::new(None));
    if let Ok(mut g) = lock.lock() {
        *g = Some(guard);
    }
}

/// Lệnh điều khiển gửi tới tiến trình Zalo Rust của một hồ sơ qua kênh single-instance.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InstanceCommand {
    Show,
    Hide,
    Relog,
    Quit,
}

impl InstanceCommand {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Show => "SHOW",
            Self::Hide => "HIDE",
            Self::Relog => "RELOG",
            Self::Quit => "QUIT",
        }
    }
}

pub fn parse_instance_command(raw: &str) -> Option<InstanceCommand> {
    match raw.trim().to_ascii_uppercase().as_str() {
        "" | "SHOW" => Some(InstanceCommand::Show),
        "HIDE" => Some(InstanceCommand::Hide),
        "RELOG" => Some(InstanceCommand::Relog),
        "QUIT" => Some(InstanceCommand::Quit),
        _ => None,
    }
}

fn dispatch_instance_command(cmd: InstanceCommand) {
    match cmd {
        InstanceCommand::Show => super::tray::request_show_main(),
        InstanceCommand::Hide => super::tray::request_hide_main(),
        InstanceCommand::Relog => super::tray::request_relog_profile(),
        InstanceCommand::Quit => super::tray::request_quit_app(),
    }
}

#[cfg(target_os = "windows")]
fn windows_cmd_path_for(profile_id: &str) -> Option<std::path::PathBuf> {
    let base = zalo_app::base_data_dir().ok()?;
    Some(zalo_app::profiles::profile_data_dir(&base, profile_id).join(".profile-cmd"))
}

/// Chủ động nhả khoá single-instance (Mutex/Event hoặc Unix socket) trước khi thoát
/// hoặc khi chuẩn bị bàn giao cho tiến trình mới sau cập nhật.
pub fn release_current_guard() {
    #[cfg(target_os = "windows")]
    if let Some(p) = windows_cmd_path_for(zalo_app::profiles::active_profile_id()) {
        let _ = std::fs::remove_file(p);
    }
    if let Some(lock) = ACTIVE_GUARD.get() {
        if let Ok(mut g) = lock.lock() {
            let _ = g.take();
        }
    }
}

/// Đọc `--wait-pid <pid>` hoặc `--wait-pid=<pid>` từ đối số dòng lệnh.
pub fn parse_wait_pid_from_args<I, S>(args: I) -> Option<u32>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut it = args.into_iter().skip(1);
    while let Some(arg) = it.next() {
        let a = arg.as_ref().trim();
        if let Some(val) = a.strip_prefix("--wait-pid=") {
            if let Ok(pid) = val.trim().parse::<u32>() {
                if pid > 0 {
                    return Some(pid);
                }
            }
        } else if a == "--wait-pid" {
            if let Some(next) = it.next() {
                if let Ok(pid) = next.as_ref().trim().parse::<u32>() {
                    if pid > 0 {
                        return Some(pid);
                    }
                }
            }
        }
    }
    None
}

/// Chờ tiến trình cũ (`--wait-pid`) kết thúc hẳn trước khi chiếm quyền single-instance,
/// triệt tiêu race-condition khi tự khởi động lại sau cập nhật.
pub fn wait_for_old_process_if_requested() {
    let Some(old_pid) = parse_wait_pid_from_args(std::env::args()) else {
        return;
    };
    if old_pid == std::process::id() {
        return;
    }

    #[cfg(target_os = "windows")]
    {
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::Threading::{OpenProcess, WaitForSingleObject};
        const SYNCHRONIZE_ACCESS: u32 = 0x0010_0000;
        let h = unsafe { OpenProcess(SYNCHRONIZE_ACCESS, 0, old_pid) };
        if !h.is_null() {
            unsafe {
                let _ = WaitForSingleObject(h, 8000);
                let _ = CloseHandle(h);
            }
        }
    }

    #[cfg(unix)]
    {
        let start = std::time::Instant::now();
        let timeout = std::time::Duration::from_secs(8);
        while start.elapsed() < timeout {
            let alive = unsafe { libc::kill(old_pid as libc::pid_t, 0) } == 0
                || std::io::Error::last_os_error().raw_os_error() != Some(libc::ESRCH);
            if !alive {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    }
}

/// Thử chiếm quyền instance duy nhất:
/// - `Some(guard)`: đây là instance chính — giữ `guard` sống đến khi app thoát.
/// - `None`: đã có một instance Zalux khác đang chạy và đã được yêu cầu nổi cửa sổ lên;
///   caller nên thoát tiến trình hiện tại với mã 0.
pub fn acquire_or_activate() -> Option<InstanceGuard> {
    if std::env::var("ZALUX_ALLOW_MULTI_INSTANCE").ok().as_deref() == Some("1")
        || crate::selftest::is_headless_self_test()
    {
        return Some(InstanceGuard {
            #[cfg(unix)]
            socket_path: None,
            #[cfg(target_os = "windows")]
            _mutex_handle: 0,
            #[cfg(target_os = "windows")]
            _event_handle: 0,
        });
    }

    #[cfg(unix)]
    {
        acquire_unix()
    }
    #[cfg(target_os = "windows")]
    {
        acquire_windows()
    }
    #[cfg(not(any(unix, target_os = "windows")))]
    {
        Some(InstanceGuard {})
    }
}

#[cfg(unix)]
fn unix_socket_path_for(profile_id: &str) -> std::path::PathBuf {
    let fname = if profile_id == zalo_app::profiles::DEFAULT_PROFILE_ID {
        "zalo-rust.sock".to_string()
    } else {
        format!("zalo-rust-{profile_id}.sock")
    };
    if let Some(dir) = std::env::var_os("XDG_RUNTIME_DIR") {
        let p = std::path::PathBuf::from(dir);
        if p.is_dir() {
            return p.join(fname);
        }
    }
    let dir = super::window_state::shell_data_dir();
    let _ = std::fs::create_dir_all(&dir);
    dir.join(fname)
}

#[cfg(unix)]
fn unix_socket_path() -> std::path::PathBuf {
    unix_socket_path_for(zalo_app::profiles::active_profile_id())
}

#[cfg(target_os = "windows")]
fn windows_names_for(profile_id: &str) -> (String, String) {
    if profile_id == zalo_app::profiles::DEFAULT_PROFILE_ID {
        (
            "Local\\ZaloRustSingleInstanceMutex_v1".to_string(),
            "Local\\ZaloRustShowMainEvent_v1".to_string(),
        )
    } else {
        (
            format!("Local\\ZaloRustSingleInstanceMutex_v1_{profile_id}"),
            format!("Local\\ZaloRustShowMainEvent_v1_{profile_id}"),
        )
    }
}

/// Gửi lệnh điều khiển tới tiến trình hồ sơ đang chạy (`Ok(true)` nếu đã gửi thành công, `Ok(false)` nếu hồ sơ chưa chạy).
pub fn send_profile_command(profile_id: &str, cmd: InstanceCommand) -> Result<bool, String> {
    let clean = zalo_app::profiles::sanitize_profile_id(profile_id)
        .unwrap_or_else(|| zalo_app::profiles::DEFAULT_PROFILE_ID.to_string());
    if clean == zalo_app::profiles::active_profile_id() {
        dispatch_instance_command(cmd);
        return Ok(true);
    }
    #[cfg(unix)]
    {
        use std::io::Write as _;
        use std::os::unix::net::UnixStream;
        use std::time::Duration;
        let sock_path = unix_socket_path_for(&clean);
        let Ok(mut stream) = UnixStream::connect(&sock_path) else {
            return Ok(false);
        };
        let _ = stream.set_write_timeout(Some(Duration::from_millis(400)));
        stream
            .write_all(format!("{}\n", cmd.as_str()).as_bytes())
            .map_err(|e| format!("gửi lệnh tới hồ sơ {clean}: {e}"))?;
        let _ = stream.flush();
        Ok(true)
    }
    #[cfg(target_os = "windows")]
    {
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::Threading::{EVENT_MODIFY_STATE, OpenEventW, SetEvent};
        let (_, event_s) = windows_names_for(&clean);
        let event_w: Vec<u16> = event_s.encode_utf16().chain(std::iter::once(0)).collect();
        let ev = unsafe { OpenEventW(EVENT_MODIFY_STATE, 0, event_w.as_ptr()) };
        if ev.is_null() {
            return Ok(false);
        }
        if let Some(cmd_path) = windows_cmd_path_for(&clean) {
            if let Some(parent) = cmd_path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            if cmd == InstanceCommand::Show {
                let _ = std::fs::remove_file(&cmd_path);
            } else {
                let _ = std::fs::write(&cmd_path, cmd.as_str());
            }
        }
        unsafe {
            let _ = SetEvent(ev);
            let _ = CloseHandle(ev);
        }
        Ok(true)
    }
    #[cfg(not(any(unix, target_os = "windows")))]
    {
        let _ = (clean, cmd);
        Ok(false)
    }
}

/// Kiểm tra một hồ sơ có đang chạy trong tiến trình khác hay không (không đánh thức cửa sổ đó).
pub fn is_profile_running(profile_id: &str) -> bool {
    let clean = zalo_app::profiles::sanitize_profile_id(profile_id)
        .unwrap_or_else(|| zalo_app::profiles::DEFAULT_PROFILE_ID.to_string());
    if clean == zalo_app::profiles::active_profile_id() {
        return true;
    }
    #[cfg(target_os = "windows")]
    {
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::Threading::{EVENT_MODIFY_STATE, OpenEventW};
        let (_, event_s) = windows_names_for(&clean);
        let event_w: Vec<u16> = event_s.encode_utf16().chain(std::iter::once(0)).collect();
        let ev = unsafe { OpenEventW(EVENT_MODIFY_STATE, 0, event_w.as_ptr()) };
        if !ev.is_null() {
            unsafe {
                let _ = CloseHandle(ev);
            }
            return true;
        }
        false
    }
    #[cfg(unix)]
    {
        use std::io::Write as _;
        use std::os::unix::net::UnixStream;
        use std::time::Duration;
        let sock_path = unix_socket_path_for(&clean);
        if let Ok(mut stream) = UnixStream::connect(&sock_path) {
            let _ = stream.set_write_timeout(Some(Duration::from_millis(250)));
            let _ = stream.write_all(b"PING\n");
            let _ = stream.flush();
            return true;
        }
        false
    }
    #[cfg(not(any(unix, target_os = "windows")))]
    {
        false
    }
}

#[cfg(unix)]
fn acquire_unix() -> Option<InstanceGuard> {
    use std::io::{Read as _, Write as _};
    use std::os::unix::fs::PermissionsExt as _;
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::time::Duration;

    let sock_path = unix_socket_path();

    // 1) Nếu đã có instance đang lắng nghe -> gửi lệnh SHOW và thoát gọn.
    if let Ok(mut stream) = UnixStream::connect(&sock_path) {
        let _ = stream.set_write_timeout(Some(Duration::from_millis(500)));
        let _ = stream.write_all(b"SHOW\n");
        let _ = stream.flush();
        info!("[single-instance] Đã gửi tín hiệu kích hoạt tới tiến trình Zalo Rust đang chạy");
        return None;
    }

    // 2) Không kết nối được (socket cũ mồ côi sau crash) -> dọn và bind mới.
    if sock_path.exists() {
        let _ = std::fs::remove_file(&sock_path);
    }
    let listener = match UnixListener::bind(&sock_path) {
        Ok(l) => l,
        Err(e) => {
            debug!("[single-instance] Không bind được socket {:?}: {e} — bỏ qua guard", sock_path);
            return Some(InstanceGuard { socket_path: None });
        }
    };
    let _ = std::fs::set_permissions(&sock_path, std::fs::Permissions::from_mode(0o600));

    std::thread::Builder::new()
        .name("zalo-rust-single-instance".into())
        .spawn(move || {
            for incoming in listener.incoming() {
                let Ok(mut stream) = incoming else {
                    continue;
                };
                let _ = stream.set_read_timeout(Some(Duration::from_millis(400)));
                let mut buf = [0u8; 32];
                let n = stream.read(&mut buf).unwrap_or(0);
                let cmd = std::str::from_utf8(&buf[..n]).unwrap_or("").trim();
                if cmd.eq_ignore_ascii_case("PING") {
                    continue;
                }
                if let Some(parsed) = parse_instance_command(cmd) {
                    dispatch_instance_command(parsed);
                }
            }
        })
        .ok();

    Some(InstanceGuard {
        socket_path: Some(sock_path),
    })
}

#[cfg(target_os = "windows")]
fn acquire_windows() -> Option<InstanceGuard> {
    use std::ptr;
    use windows_sys::Win32::Foundation::{
        CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, WAIT_OBJECT_0,
    };
    use windows_sys::Win32::System::Threading::{
        CreateEventW, CreateMutexW, EVENT_MODIFY_STATE, INFINITE, OpenEventW, SetEvent,
        WaitForSingleObject,
    };

    fn to_wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    let (mutex_s, event_s) = windows_names_for(zalo_app::profiles::active_profile_id());
    let mutex_name = to_wide(&mutex_s);
    let event_name = to_wide(&event_s);

    let mutex = unsafe { CreateMutexW(ptr::null(), 1, mutex_name.as_ptr()) };
    if mutex.is_null() {
        debug!("[single-instance] CreateMutexW thất bại — bỏ qua guard");
        return Some(InstanceGuard {
            _mutex_handle: 0,
            _event_handle: 0,
        });
    }

    let already_exists = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
    if already_exists {
        let ev = unsafe { OpenEventW(EVENT_MODIFY_STATE, 0, event_name.as_ptr()) };
        if !ev.is_null() {
            unsafe {
                let _ = SetEvent(ev);
                let _ = CloseHandle(ev);
            }
        }
        unsafe {
            let _ = CloseHandle(mutex);
        }
        info!("[single-instance] Đã kích hoạt cửa sổ Zalo Rust đang chạy sẵn");
        return None;
    }

    let event = unsafe { CreateEventW(ptr::null(), 0, 0, event_name.as_ptr()) };
    if !event.is_null() {
        let ev_raw = event as usize;
        let cmd_path_opt = windows_cmd_path_for(zalo_app::profiles::active_profile_id());
        if let Some(ref p) = cmd_path_opt {
            let _ = std::fs::remove_file(p);
        }
        let _ = std::thread::Builder::new()
            .name("zalo-rust-single-instance".into())
            .spawn(move || loop {
                let r = unsafe { WaitForSingleObject(ev_raw as _, INFINITE) };
                if r == WAIT_OBJECT_0 {
                    let cmd = cmd_path_opt
                        .as_ref()
                        .and_then(|p| {
                            let s = std::fs::read_to_string(p).ok();
                            let _ = std::fs::remove_file(p);
                            s
                        })
                        .and_then(|raw| parse_instance_command(&raw))
                        .unwrap_or(InstanceCommand::Show);
                    dispatch_instance_command(cmd);
                } else {
                    break;
                }
            });
    }

    Some(InstanceGuard {
        _mutex_handle: mutex as usize,
        _event_handle: event as usize,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_instance_identifiers_are_isolated_per_profile() {
        #[cfg(target_os = "windows")]
        {
            assert_eq!(
                windows_names_for("default"),
                (
                    "Local\\ZaloRustSingleInstanceMutex_v1".to_string(),
                    "Local\\ZaloRustShowMainEvent_v1".to_string()
                )
            );
            assert_ne!(windows_names_for("default"), windows_names_for("work"));
            assert_ne!(windows_names_for("work"), windows_names_for("acc2"));
        }
        #[cfg(unix)]
        {
            assert_ne!(unix_socket_path_for("default"), unix_socket_path_for("work"));
        }
    }

    #[test]
    fn parse_instance_command_recognizes_show_hide_relog_quit() {
        assert_eq!(parse_instance_command(""), Some(InstanceCommand::Show));
        assert_eq!(parse_instance_command("SHOW"), Some(InstanceCommand::Show));
        assert_eq!(parse_instance_command("hide\n"), Some(InstanceCommand::Hide));
        assert_eq!(parse_instance_command("relog"), Some(InstanceCommand::Relog));
        assert_eq!(parse_instance_command("QUIT"), Some(InstanceCommand::Quit));
        assert_eq!(parse_instance_command("PING"), None);
    }

    #[test]
    fn parse_wait_pid_accepts_valid_flags_and_rejects_zero_or_invalid() {
        assert_eq!(
            parse_wait_pid_from_args(["zalo-rust", "--wait-pid", "4321"]),
            Some(4321)
        );
        assert_eq!(
            parse_wait_pid_from_args(["zalo-rust", "--profile", "work", "--wait-pid=9876"]),
            Some(9876)
        );
        assert_eq!(
            parse_wait_pid_from_args(["zalo-rust", "--wait-pid", "0"]),
            None
        );
        assert_eq!(
            parse_wait_pid_from_args(["zalo-rust", "--wait-pid", "abc"]),
            None
        );
    }
}
