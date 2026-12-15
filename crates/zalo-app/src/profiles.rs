//! Quản lý Đa hồ sơ (Multi-Profile) cho Zalo Rust.
//!
//! - Hồ sơ `"default"` sử dụng trực tiếp `<base_data_dir>` để tương thích ngược 100%
//!   với toàn bộ dữ liệu cũ (`session.json`, `accounts/<uid>/zalo-lite.db`, `files/`, `thumbs/`).
//! - Các hồ sơ phụ (`--profile <id>` / `ZALO_PROFILE=<id>`) được cô lập tại
//!   `<base_data_dir>/profiles/<id>/`.
//! - Tệp `<base_data_dir>/profiles.json` chỉ lưu metadata hiển thị công khai (tên hồ sơ,
//!   `uid`, tên tài khoản, avatar), tuyệt đối không chứa cookie/secret/khoá mã hoá.

use std::collections::HashMap;
use std::fs::{self, OpenOptions};
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

pub const DEFAULT_PROFILE_ID: &str = "default";
const PROFILES_FILE: &str = "profiles.json";
const PROFILE_BADGES_DIR: &str = "profile-badges";
const MAX_PROFILE_ID_LEN: usize = 32;

static ACTIVE_PROFILE: OnceLock<String> = OnceLock::new();

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfileEntry {
    pub id: String,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub uid: String,
    #[serde(default)]
    pub display_name: String,
    #[serde(default)]
    pub avatar_url: String,
    #[serde(default)]
    pub last_used_ts: i64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct ProfilesFile {
    #[serde(default)]
    version: u32,
    #[serde(default)]
    profiles: Vec<ProfileEntry>,
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// Chuẩn hoá và kiểm tra tính hợp lệ của `profile_id` (chỉ `[a-z0-9_-]`, bắt đầu bằng chữ/số).
pub fn sanitize_profile_id(raw: &str) -> Option<String> {
    let clean = raw.trim().to_ascii_lowercase();
    if clean.is_empty() || clean.len() > MAX_PROFILE_ID_LEN {
        return None;
    }
    let first = clean.as_bytes()[0];
    if !first.is_ascii_alphanumeric() {
        return None;
    }
    if !clean
        .bytes()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
    {
        return None;
    }
    if matches!(clean.as_str(), "profiles" | "accounts" | "updates" | "thumbs" | "files") {
        return None;
    }
    Some(clean)
}

/// Phân tích `profile_id` từ CLI args (`--profile <id>` / `--profile=<id>`) và biến môi trường.
pub fn parse_profile_id_from_args<I, S>(args: I, env_val: Option<&str>) -> String
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut it = args.into_iter().skip(1);
    while let Some(arg) = it.next() {
        let a = arg.as_ref().trim();
        if let Some(val) = a.strip_prefix("--profile=") {
            if let Some(id) = sanitize_profile_id(val) {
                return id;
            }
        } else if a == "--profile" {
            if let Some(next) = it.next() {
                if let Some(id) = sanitize_profile_id(next.as_ref()) {
                    return id;
                }
            }
        }
    }
    if let Some(ev) = env_val.and_then(sanitize_profile_id) {
        return ev;
    }
    DEFAULT_PROFILE_ID.to_string()
}

/// ID hồ sơ đang hoạt động cho tiến trình hiện tại (ổn định suốt vòng đời tiến trình).
pub fn active_profile_id() -> &'static str {
    ACTIVE_PROFILE
        .get_or_init(|| {
            let env_val = std::env::var("ZALO_PROFILE").ok();
            parse_profile_id_from_args(std::env::args(), env_val.as_deref())
        })
        .as_str()
}

/// Thư mục dữ liệu tách biệt theo `profile_id`:
/// - `"default"` → `<base_dir>` (giữ nguyên dữ liệu cũ)
/// - hồ sơ khác → `<base_dir>/profiles/<profile_id>`
pub fn profile_data_dir(base_dir: &Path, profile_id: &str) -> PathBuf {
    let clean = sanitize_profile_id(profile_id).unwrap_or_else(|| DEFAULT_PROFILE_ID.to_string());
    if clean == DEFAULT_PROFILE_ID {
        base_dir.to_path_buf()
    } else {
        base_dir.join("profiles").join(clean)
    }
}

pub fn profiles_index_path(base_dir: &Path) -> PathBuf {
    base_dir.join(PROFILES_FILE)
}

fn read_profiles_raw(base_dir: &Path) -> Vec<ProfileEntry> {
    let path = profiles_index_path(base_dir);
    let Ok(bytes) = fs::read(&path) else {
        return Vec::new();
    };
    serde_json::from_slice::<ProfilesFile>(&bytes)
        .map(|f| f.profiles)
        .unwrap_or_default()
}

fn write_profiles_raw(base_dir: &Path, profiles: &[ProfileEntry]) -> Result<(), String> {
    fs::create_dir_all(base_dir).map_err(|e| format!("tạo thư mục {}: {e}", base_dir.display()))?;
    crate::vault::set_dir_mode_0700(base_dir);

    let payload = ProfilesFile {
        version: 1,
        profiles: profiles.to_vec(),
    };
    let raw = serde_json::to_vec_pretty(&payload).map_err(|e| e.to_string())?;
    let path = profiles_index_path(base_dir);
    let tmp = base_dir.join(format!(
        "{PROFILES_FILE}.tmp.{}.{}",
        std::process::id(),
        now_ms()
    ));

    let mut opts = OpenOptions::new();
    opts.create(true).write(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt as _;
        opts.mode(0o600);
    }
    let mut f = opts
        .open(&tmp)
        .map_err(|e| format!("ghi {}: {e}", tmp.display()))?;
    f.write_all(&raw).map_err(|e| e.to_string())?;
    let _ = f.sync_all();
    drop(f);
    fs::rename(&tmp, &path).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        format!("cập nhật {}: {e}", path.display())
    })?;
    crate::vault::set_file_mode_0600(&path);
    Ok(())
}

fn default_label_for(id: &str) -> String {
    if id == DEFAULT_PROFILE_ID {
        "Mặc định".to_string()
    } else {
        id.to_string()
    }
}

/// Liệt kê toàn bộ hồ sơ hiện có (luôn có `"default"` đứng đầu và tự nhận diện thư mục dưới `profiles/`).
pub fn list_profiles(base_dir: &Path) -> Vec<ProfileEntry> {
    let mut list = read_profiles_raw(base_dir);

    // Đảm bảo luôn có hồ sơ "default".
    if !list.iter().any(|p| p.id == DEFAULT_PROFILE_ID) {
        list.insert(
            0,
            ProfileEntry {
                id: DEFAULT_PROFILE_ID.to_string(),
                label: default_label_for(DEFAULT_PROFILE_ID),
                ..Default::default()
            },
        );
    }

    // Tự bổ sung các thư mục hồ sơ phụ tồn tại trên đĩa nhưng chưa có trong profiles.json.
    let profiles_dir = base_dir.join("profiles");
    if let Ok(rd) = fs::read_dir(&profiles_dir) {
        for ent in rd.flatten() {
            if !ent.path().is_dir() {
                continue;
            }
            let raw_name = ent.file_name().to_string_lossy().to_string();
            if let Some(id) = sanitize_profile_id(&raw_name) {
                if id != DEFAULT_PROFILE_ID && !list.iter().any(|p| p.id == id) {
                    list.push(ProfileEntry {
                        id: id.clone(),
                        label: id,
                        ..Default::default()
                    });
                }
            }
        }
    }

    // Bổ sung `uid` từ `session.json` nếu profile chưa đồng bộ metadata.
    for p in list.iter_mut() {
        if p.label.trim().is_empty() {
            p.label = default_label_for(&p.id);
        }
        let dir = profile_data_dir(base_dir, &p.id);
        if p.uid.trim().is_empty() {
            if let Some(uid) = crate::session::peek_session_uid(&dir) {
                p.uid = uid;
            }
        }
    }

    // Sắp xếp: "default" luôn lên đầu, các hồ sơ khác theo `last_used_ts` giảm dần rồi `id`.
    list.sort_by(|a, b| {
        let a_def = a.id == DEFAULT_PROFILE_ID;
        let b_def = b.id == DEFAULT_PROFILE_ID;
        b_def
            .cmp(&a_def)
            .then_with(|| b.last_used_ts.cmp(&a.last_used_ts))
            .then_with(|| a.id.cmp(&b.id))
    });
    list
}

fn slugify_label(label: &str) -> String {
    let mut out = String::new();
    let mut prev_dash = false;
    for ch in label.chars() {
        let mapped = match ch {
            'á' | 'à' | 'ả' | 'ã' | 'ạ' | 'ă' | 'ắ' | 'ằ' | 'ẳ' | 'ẵ' | 'ặ' | 'â' | 'ấ' | 'ầ'
            | 'ẩ' | 'ẫ' | 'ậ' | 'Á' | 'À' | 'Ả' | 'Ã' | 'Ạ' | 'Ă' | 'Ắ' | 'Ằ' | 'Ẳ' | 'Ẵ'
            | 'Ặ' | 'Â' | 'Ấ' | 'Ầ' | 'Ẩ' | 'Ẫ' | 'Ậ' => Some('a'),
            'đ' | 'Đ' => Some('d'),
            'é' | 'è' | 'ẻ' | 'ẽ' | 'ẹ' | 'ê' | 'ế' | 'ề' | 'ể' | 'ễ' | 'ệ' | 'É' | 'È' | 'Ẻ'
            | 'Ẽ' | 'Ẹ' | 'Ê' | 'Ế' | 'Ề' | 'Ể' | 'Ễ' | 'Ệ' => Some('e'),
            'í' | 'ì' | 'ỉ' | 'ĩ' | 'ị' | 'Í' | 'Ì' | 'Ỉ' | 'Ĩ' | 'Ị' => Some('i'),
            'ó' | 'ò' | 'ỏ' | 'õ' | 'ọ' | 'ô' | 'ố' | 'ồ' | 'ổ' | 'ỗ' | 'ộ' | 'ơ' | 'ớ' | 'ờ'
            | 'ở' | 'ỡ' | 'ợ' | 'Ó' | 'Ò' | 'Ỏ' | 'Õ' | 'Ọ' | 'Ô' | 'Ố' | 'Ồ' | 'Ổ' | 'Ỗ'
            | 'Ộ' | 'Ơ' | 'Ớ' | 'Ờ' | 'Ở' | 'Ỡ' | 'Ợ' => Some('o'),
            'ú' | 'ù' | 'ủ' | 'ũ' | 'ụ' | 'ư' | 'ứ' | 'ừ' | 'ử' | 'ữ' | 'ự' | 'Ú' | 'Ù' | 'Ủ'
            | 'Ũ' | 'Ụ' | 'Ư' | 'Ứ' | 'Ừ' | 'Ử' | 'Ữ' | 'Ự' => Some('u'),
            'ý' | 'ỳ' | 'ỷ' | 'ỹ' | 'ỵ' | 'Ý' | 'Ỳ' | 'Ỷ' | 'Ỹ' | 'Ỵ' => Some('y'),
            c if c.is_ascii_alphanumeric() => Some(c.to_ascii_lowercase()),
            _ => None,
        };
        if let Some(c) = mapped {
            out.push(c);
            prev_dash = false;
        } else if !out.is_empty() && !prev_dash {
            out.push('-');
            prev_dash = true;
        }
        if out.len() >= 22 {
            break;
        }
    }
    let trimmed = out.trim_matches(['-', '_']).to_string();
    sanitize_profile_id(&trimmed).unwrap_or_else(|| "acc".to_string())
}

/// Tạo một hồ sơ mới với nhãn người dùng chọn, trả về `ProfileEntry` đã lưu.
pub fn create_profile(base_dir: &Path, label: &str) -> Result<ProfileEntry, String> {
    let clean_label: String = label.trim().chars().take(48).collect();
    if clean_label.is_empty() {
        return Err("Tên hồ sơ không được để trống".into());
    }

    let mut list = list_profiles(base_dir);
    let base_slug = slugify_label(&clean_label);
    let mut candidate = if base_slug == DEFAULT_PROFILE_ID {
        "acc-2".to_string()
    } else {
        base_slug.clone()
    };
    let mut suffix = 2usize;
    while list.iter().any(|p| p.id == candidate) || profile_data_dir(base_dir, &candidate).exists() {
        candidate = format!("{base_slug}-{suffix}");
        candidate = sanitize_profile_id(&candidate).unwrap_or_else(|| format!("acc-{suffix}"));
        suffix += 1;
    }

    let pdir = profile_data_dir(base_dir, &candidate);
    fs::create_dir_all(&pdir).map_err(|e| format!("tạo thư mục hồ sơ {}: {e}", pdir.display()))?;
    crate::vault::set_dir_mode_0700(&pdir);

    let entry = ProfileEntry {
        id: candidate,
        label: clean_label,
        uid: String::new(),
        display_name: String::new(),
        avatar_url: String::new(),
        last_used_ts: now_ms(),
    };
    list.push(entry.clone());
    write_profiles_raw(base_dir, &list)?;
    Ok(entry)
}

/// Đổi nhãn hiển thị của một hồ sơ.
pub fn rename_profile(base_dir: &Path, id: &str, new_label: &str) -> Result<ProfileEntry, String> {
    let clean_id = sanitize_profile_id(id).ok_or_else(|| "ID hồ sơ không hợp lệ".to_string())?;
    let clean_label: String = new_label.trim().chars().take(48).collect();
    if clean_label.is_empty() {
        return Err("Tên hồ sơ không được để trống".into());
    }
    let mut list = list_profiles(base_dir);
    let item = list
        .iter_mut()
        .find(|p| p.id == clean_id)
        .ok_or_else(|| format!("Không tìm thấy hồ sơ '{clean_id}'"))?;
    item.label = clean_label;
    let updated = item.clone();
    write_profiles_raw(base_dir, &list)?;
    Ok(updated)
}

/// Đồng bộ thông tin tài khoản (`uid`, `display_name`, `avatar_url`) của hồ sơ hiện tại vào `profiles.json`.
pub fn sync_profile_metadata(
    base_dir: &Path,
    profile_id: &str,
    uid: &str,
    display_name: &str,
    avatar_url: &str,
) {
    let Some(clean_id) = sanitize_profile_id(profile_id) else {
        return;
    };
    let mut list = list_profiles(base_dir);
    let now = now_ms();
    if let Some(item) = list.iter_mut().find(|p| p.id == clean_id) {
        if !uid.trim().is_empty() {
            item.uid = uid.trim().to_string();
        }
        if !display_name.trim().is_empty() {
            item.display_name = display_name.trim().to_string();
        }
        if !avatar_url.trim().is_empty() {
            item.avatar_url = avatar_url.trim().to_string();
        }
        item.last_used_ts = now;
    } else {
        list.push(ProfileEntry {
            id: clean_id.clone(),
            label: default_label_for(&clean_id),
            uid: uid.trim().to_string(),
            display_name: display_name.trim().to_string(),
            avatar_url: avatar_url.trim().to_string(),
            last_used_ts: now,
        });
    }
    let _ = write_profiles_raw(base_dir, &list);
}

/// Xoá metadata phiên của hồ sơ khỏi `profiles.json` sau khi đăng xuất.
pub fn clear_profile_session_meta(base_dir: &Path, profile_id: &str) {
    let Some(clean_id) = sanitize_profile_id(profile_id) else {
        return;
    };
    let mut list = list_profiles(base_dir);
    if let Some(item) = list.iter_mut().find(|p| p.id == clean_id) {
        item.uid.clear();
        item.display_name.clear();
        item.avatar_url.clear();
        let _ = write_profiles_raw(base_dir, &list);
    }
}

/// Xoá phiên (`session.json`) + metadata tài khoản của hồ sơ mà vẫn giữ nguyên nhãn và lịch sử DB.
pub fn clear_profile_session_only(base_dir: &Path, id: &str) -> Result<(), String> {
    let clean_id = sanitize_profile_id(id).ok_or_else(|| "ID hồ sơ không hợp lệ".to_string())?;
    let dir = profile_data_dir(base_dir, &clean_id);
    let sess = dir.join("session.json");
    match fs::remove_file(&sess) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(format!("Không xoá được session.json: {e}")),
    }
    clear_profile_session_meta(base_dir, &clean_id);
    remove_profile_runtime_badge(base_dir, &clean_id);
    Ok(())
}

/// Trạng thái đếm tin chưa đọc / thông báo & ẩn hiện cửa sổ dùng chung giữa các tiến trình hồ sơ
/// (chỉ chứa số đếm không nhạy cảm, tuyệt đối không lưu nội dung tin hay khoá bí mật).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfileRuntimeBadge {
    #[serde(default)]
    pub unread_count: u64,
    #[serde(default)]
    pub notif_count: u64,
    #[serde(default)]
    pub window_visible: bool,
    #[serde(default)]
    pub updated_ts: i64,
}

pub fn profile_badges_dir(base_dir: &Path) -> PathBuf {
    base_dir.join(PROFILE_BADGES_DIR)
}

fn profile_badge_path(base_dir: &Path, profile_id: &str) -> Option<PathBuf> {
    let clean_id = sanitize_profile_id(profile_id)?;
    Some(profile_badges_dir(base_dir).join(format!("{clean_id}.json")))
}

/// Ghi nguyên tử trạng thái badge của riêng hồ sơ đang chạy vào `profile-badges/<id>.json`.
pub fn write_profile_runtime_badge(
    base_dir: &Path,
    profile_id: &str,
    unread_count: u64,
    notif_count: u64,
    window_visible: bool,
) -> Result<(), String> {
    let Some(clean_id) = sanitize_profile_id(profile_id) else {
        return Err("ID hồ sơ không hợp lệ".into());
    };
    let dir = profile_badges_dir(base_dir);
    fs::create_dir_all(&dir).map_err(|e| format!("tạo thư mục {}: {e}", dir.display()))?;
    crate::vault::set_dir_mode_0700(&dir);

    let payload = ProfileRuntimeBadge {
        unread_count,
        notif_count,
        window_visible,
        updated_ts: now_ms(),
    };
    let raw = serde_json::to_vec(&payload).map_err(|e| e.to_string())?;
    let path = dir.join(format!("{clean_id}.json"));
    let tmp = dir.join(format!(
        "{clean_id}.json.tmp.{}.{}",
        std::process::id(),
        now_ms()
    ));

    let mut opts = OpenOptions::new();
    opts.create(true).write(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt as _;
        opts.mode(0o600);
    }
    let mut f = opts
        .open(&tmp)
        .map_err(|e| format!("ghi {}: {e}", tmp.display()))?;
    f.write_all(&raw).map_err(|e| e.to_string())?;
    drop(f);
    fs::rename(&tmp, &path).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        format!("cập nhật {}: {e}", path.display())
    })?;
    crate::vault::set_file_mode_0600(&path);
    Ok(())
}

pub fn remove_profile_runtime_badge(base_dir: &Path, profile_id: &str) {
    if let Some(path) = profile_badge_path(base_dir, profile_id) {
        let _ = fs::remove_file(path);
    }
}

pub fn list_profile_runtime_badges(base_dir: &Path) -> HashMap<String, ProfileRuntimeBadge> {
    let mut out = HashMap::new();
    let dir = profile_badges_dir(base_dir);
    let Ok(rd) = fs::read_dir(&dir) else {
        return out;
    };
    for ent in rd.flatten() {
        let path = ent.path();
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        let Some(id) = sanitize_profile_id(stem) else {
            continue;
        };
        if let Ok(bytes) = fs::read(&path) {
            if let Ok(badge) = serde_json::from_slice::<ProfileRuntimeBadge>(&bytes) {
                out.insert(id, badge);
            }
        }
    }
    out
}

/// Xoá một hồ sơ phụ và toàn bộ dữ liệu cục bộ của riêng hồ sơ đó (từ chối xoá `"default"`).
pub fn delete_profile(base_dir: &Path, id: &str) -> Result<(), String> {
    let clean_id = sanitize_profile_id(id).ok_or_else(|| "ID hồ sơ không hợp lệ".to_string())?;
    if clean_id == DEFAULT_PROFILE_ID {
        return Err("Không thể xoá hồ sơ mặc định".into());
    }
    let mut list = list_profiles(base_dir);
    list.retain(|p| p.id != clean_id);
    write_profiles_raw(base_dir, &list)?;
    remove_profile_runtime_badge(base_dir, &clean_id);

    let dir = profile_data_dir(base_dir, &clean_id);
    if dir.exists() && dir.starts_with(base_dir.join("profiles")) {
        fs::remove_dir_all(&dir)
            .map_err(|e| format!("xoá thư mục hồ sơ {}: {e}", dir.display()))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_base(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!("zalux-profiles-{label}-{nanos}"));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn parse_profile_id_validates_args_env_and_rejects_traversal() {
        assert_eq!(
            parse_profile_id_from_args(["zalo-rust", "--profile", "Work_01"], None),
            "work_01"
        );
        assert_eq!(
            parse_profile_id_from_args(["zalo-rust", "--profile=cong-viec"], None),
            "cong-viec"
        );
        assert_eq!(
            parse_profile_id_from_args(["zalo-rust", "--profile", "../evil"], Some("acc2")),
            "acc2"
        );
        assert_eq!(
            parse_profile_id_from_args(["zalo-rust", "--profile", "profiles"], None),
            "default"
        );
    }

    #[test]
    fn profile_data_dir_preserves_default_and_isolates_secondary() {
        let base = PathBuf::from("/tmp/zalo-base");
        assert_eq!(profile_data_dir(&base, "default"), base);
        assert_eq!(
            profile_data_dir(&base, "work"),
            base.join("profiles").join("work")
        );
    }

    #[test]
    fn profile_crud_and_sync_metadata_work_cleanly() {
        let base = temp_base("crud");
        let init = list_profiles(&base);
        assert_eq!(init.len(), 1);
        assert_eq!(init[0].id, "default");

        let p1 = create_profile(&base, "Công việc").expect("create p1");
        assert_eq!(p1.id, "cong-viec");
        assert!(profile_data_dir(&base, &p1.id).is_dir());

        let p2 = create_profile(&base, "Công việc").expect("create duplicate label");
        assert_eq!(p2.id, "cong-viec-2");

        sync_profile_metadata(&base, &p1.id, "100200300", "Nguyễn Văn A", "https://ava/1.jpg");
        let after_sync = list_profiles(&base);
        let found = after_sync.iter().find(|p| p.id == p1.id).unwrap();
        assert_eq!(found.uid, "100200300");
        assert_eq!(found.display_name, "Nguyễn Văn A");

        let renamed = rename_profile(&base, &p1.id, "Zalo CSKH").expect("rename");
        assert_eq!(renamed.label, "Zalo CSKH");

        assert!(delete_profile(&base, "default").is_err());
        delete_profile(&base, &p1.id).expect("delete secondary");
        assert!(!profile_data_dir(&base, &p1.id).exists());

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn profile_runtime_badge_and_clear_session_only_work() {
        let base = temp_base("badges");
        let p = create_profile(&base, "Khuong 2").expect("create");
        let pdir = profile_data_dir(&base, &p.id);
        fs::write(pdir.join("session.json"), br#"{"uid":"999"}"#).unwrap();
        fs::write(pdir.join("keep.db"), b"db").unwrap();
        sync_profile_metadata(&base, &p.id, "999", "Nick 999", "https://a/b.png");

        write_profile_runtime_badge(&base, &p.id, 4, 2, false).expect("write badge");
        let badges = list_profile_runtime_badges(&base);
        let b = badges.get(&p.id).expect("badge exists");
        assert_eq!(b.unread_count, 4);
        assert_eq!(b.notif_count, 2);
        assert!(!b.window_visible);

        clear_profile_session_only(&base, &p.id).expect("clear session");
        assert!(!pdir.join("session.json").exists());
        assert!(pdir.join("keep.db").is_file());
        let list = list_profiles(&base);
        let entry = list.iter().find(|x| x.id == p.id).unwrap();
        assert_eq!(entry.label, "Khuong 2");
        assert!(entry.uid.is_empty());
        assert!(list_profile_runtime_badges(&base).get(&p.id).is_none());

        delete_profile(&base, &p.id).expect("delete");
        let _ = fs::remove_dir_all(&base);
    }
}
