//! Quét và nhập kho ảnh/video/tệp rõ từ Zalo PC chính thống (`Zalo Received Files`
//! hoặc thư mục người dùng chọn) vào kho cục bộ `accounts/<uid>/files/` + `local_files`.
//!
//! Nguyên tắc an toàn:
//! - Chỉ đọc/nhập tệp phương tiện dạng rõ; tuyệt đối không mở hoặc giải mã DB SQLCipher /
//!   cache blob nội bộ của ứng dụng Zalo PC chính thống.
//! - Chạy trên blocking pool (`spawn_bg` + `spawn_blocking`), không chặn UI GPUI.
//! - Bảo vệ chuyển tài khoản bằng `SessionGuard` (`session_gen` + `owner_uid`) và hỗ trợ
//!   huỷ giữa chừng qua `AtomicBool`.

use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::backup::sha256_file_hex;
use crate::core::AppCore;
use crate::db::LocalFileRow;
use crate::media::{
    cache_key, hex_prefix, infer_media_kind, is_native_image_bytes, media_file_key, nonce,
    sanitize_download_name, sanitize_thread_dir, short_key_hash,
};

/// Hội thoại ảo chứa các ảnh/tệp nhập từ Zalo PC chưa khớp trực tiếp với tin nhắn nào trong DB.
pub const IMPORTED_ZALOPC_THREAD_ID: &str = "_imported_zalopc";

const MAX_SCAN_DEPTH: usize = 16;
const MAX_THUMB_PREFILL_BYTES: u64 = 32 * 1024 * 1024;
const DB_BATCH_SIZE: usize = 50;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ZaloPcDetectInfo {
    pub suggested_dirs: Vec<PathBuf>,
    pub has_encrypted_zalopc_store: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ZaloPcScanSummary {
    pub source_dir: PathBuf,
    pub total_files: usize,
    pub total_bytes: u64,
    pub image_count: usize,
    pub video_count: usize,
    pub other_file_count: usize,
    pub matched_count: usize,
    pub unmatched_count: usize,
    pub duplicate_count: usize,
    pub sample_names: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct ImportZaloPcOptions {
    pub source_dir: PathBuf,
    pub include_images: bool,
    pub include_videos: bool,
    pub include_files: bool,
    pub import_unmatched: bool,
    pub move_files: bool,
    pub populate_thumb_cache: bool,
}

impl Default for ImportZaloPcOptions {
    fn default() -> Self {
        Self {
            source_dir: PathBuf::new(),
            include_images: true,
            include_videos: true,
            include_files: false,
            import_unmatched: true,
            move_files: false,
            populate_thumb_cache: true,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct ImportProgress {
    pub phase: String,
    pub done_items: usize,
    pub total_items: usize,
    pub done_bytes: u64,
}

#[derive(Debug, Clone, Default)]
pub struct ImportReport {
    pub imported_matched: usize,
    pub imported_unmatched: usize,
    pub skipped_duplicates: usize,
    pub skipped_filtered: usize,
    pub failed_items: usize,
    pub imported_bytes: u64,
    pub cancelled: bool,
}

#[derive(Debug, Clone)]
struct MatchedTarget {
    file_key: String,
    url: String,
    thread_id: String,
    msg_id: String,
    ts: i64,
}

#[derive(Debug, Clone)]
struct ScanItem {
    src_path: PathBuf,
    file_name: String,
    kind: String,
    size_bytes: u64,
    sha256: String,
    matched: Option<MatchedTarget>,
    already_imported: bool,
}

/// Dò các thư mục chứa ảnh/tệp tải về dạng rõ của Zalo PC chính thống trên máy.
pub fn detect_zalopc_sources() -> ZaloPcDetectInfo {
    let mut suggested_dirs = Vec::new();
    let mut seen = HashSet::new();
    let mut push_if_dir = |p: PathBuf| {
        if p.is_dir() && seen.insert(p.clone()) {
            suggested_dirs.push(p);
        }
    };

    #[cfg(target_os = "windows")]
    let has_encrypted_zalopc_store = {
        if let Some(appdata) = std::env::var_os("APPDATA").map(PathBuf::from) {
            push_if_dir(appdata.join("ZaloPC").join("Zalo Received Files"));
            push_if_dir(appdata.join("ZaloData").join("Zalo Received Files"));
        }
        if let Some(profile) = std::env::var_os("USERPROFILE").map(PathBuf::from) {
            push_if_dir(profile.join("Documents").join("Zalo Received Files"));
            push_if_dir(profile.join("Downloads").join("Zalo Received Files"));
            push_if_dir(profile.join("Desktop").join("Zalo Received Files"));
        }
        let appdata_db = std::env::var_os("APPDATA")
            .map(|p| PathBuf::from(p).join("ZaloData").join("Database").is_dir())
            .unwrap_or(false);
        let local_zpc = std::env::var_os("LOCALAPPDATA")
            .map(|p| PathBuf::from(p).join("ZaloPC").is_dir())
            .unwrap_or(false);
        appdata_db || local_zpc
    };

    #[cfg(not(target_os = "windows"))]
    let has_encrypted_zalopc_store = {
        if let Some(home) = std::env::var_os("HOME").map(PathBuf::from) {
            push_if_dir(home.join("Documents").join("Zalo Received Files"));
            push_if_dir(home.join("Downloads").join("Zalo Received Files"));
        }
        false
    };

    ZaloPcDetectInfo {
        suggested_dirs,
        has_encrypted_zalopc_store,
    }
}

fn is_ignored_name(lower_name: &str) -> bool {
    lower_name.is_empty()
        || lower_name.starts_with('.')
        || matches!(lower_name, "desktop.ini" | "thumbs.db" | "icon\r")
        || lower_name.ends_with(".tmp")
        || lower_name.ends_with(".part")
        || lower_name.ends_with(".crdownload")
}

fn is_blocked_executable_ext(ext: &str) -> bool {
    matches!(
        ext,
        "exe"
            | "dll"
            | "sys"
            | "bat"
            | "cmd"
            | "ps1"
            | "vbs"
            | "msi"
            | "lnk"
            | "sh"
            | "appimage"
            | "db"
            | "db-wal"
            | "db-shm"
            | "sqlite"
            | "ldb"
            | "log"
    )
}

fn classify_file_kind(path: &Path, name: &str) -> Option<&'static str> {
    let ext = Path::new(name)
        .extension()
        .and_then(|s| s.to_str())
        .map(|s| s.trim().to_ascii_lowercase())
        .unwrap_or_default();
    if is_blocked_executable_ext(&ext) {
        return None;
    }

    if !ext.is_empty() {
        let inferred = infer_media_kind(name, "");
        if matches!(inferred, "image" | "video") {
            return Some(inferred);
        }
        return Some("file");
    }

    // File không có đuôi: chỉ nhận nếu magic bytes là ảnh chuẩn.
    let mut f = File::open(path).ok()?;
    let mut head = [0u8; 16];
    let n = f.read(&mut head).ok()?;
    if is_native_image_bytes(&head[..n]) {
        return Some("image");
    }
    None
}

fn url_basename(raw_url: &str) -> Option<String> {
    let parsed = url::Url::parse(raw_url.trim()).ok()?;
    let seg = parsed.path().rsplit('/').next()?.trim();
    if seg.is_empty() || seg == "default" {
        return None;
    }
    Some(seg.to_string())
}

fn normalize_match_key(name: &str) -> String {
    name.trim().to_ascii_lowercase()
}

fn extract_match_keys_from_message(
    thread_id: &str,
    msg_id: &str,
    msg_type: &str,
    content: &str,
    ts: i64,
    out: &mut HashMap<String, MatchedTarget>,
) {
    let c = serde_json::from_str::<Value>(content).unwrap_or(Value::Null);
    let params_val = match c.get("params") {
        Some(Value::String(s)) => serde_json::from_str::<Value>(s).ok(),
        Some(v @ Value::Object(_)) => Some(v.clone()),
        _ => None,
    };

    let pick_str = |v: Option<&Value>, k: &str| -> Option<String> {
        v.and_then(|o| o.get(k))
            .and_then(|x| x.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
    };

    let is_photo = matches!(msg_type, "chat.photo" | "chat.doodle");
    let primary_url = if is_photo {
        pick_str(Some(&c), "hdUrl")
            .or_else(|| pick_str(params_val.as_ref(), "hd"))
            .or_else(|| pick_str(params_val.as_ref(), "hdUrl"))
            .or_else(|| pick_str(Some(&c), "oriUrl"))
            .or_else(|| pick_str(params_val.as_ref(), "oriUrl"))
            .or_else(|| pick_str(Some(&c), "rawUrl"))
            .or_else(|| pick_str(params_val.as_ref(), "rawUrl"))
            .or_else(|| pick_str(Some(&c), "href"))
            .or_else(|| pick_str(Some(&c), "thumb"))
    } else {
        pick_str(Some(&c), "href")
            .or_else(|| pick_str(params_val.as_ref(), "fileUrl"))
            .or_else(|| pick_str(params_val.as_ref(), "videoUrl"))
            .or_else(|| pick_str(Some(&c), "hdUrl"))
            .or_else(|| pick_str(params_val.as_ref(), "href"))
            .or_else(|| pick_str(params_val.as_ref(), "url"))
    };

    let Some(url) = primary_url.filter(|u| u.starts_with("https://") || u.starts_with("http://"))
    else {
        return;
    };
    let fk = media_file_key(&url);
    if fk.is_empty() {
        return;
    }

    let mut keys: Vec<String> = Vec::new();
    for cand_url in [
        Some(url.clone()),
        pick_str(Some(&c), "href"),
        pick_str(Some(&c), "thumb"),
        pick_str(params_val.as_ref(), "thumb"),
    ]
    .into_iter()
    .flatten()
    {
        if let Some(base) = url_basename(&cand_url) {
            keys.push(normalize_match_key(&base));
        }
    }
    for name_field in [
        pick_str(Some(&c), "title"),
        pick_str(params_val.as_ref(), "fileName"),
        pick_str(params_val.as_ref(), "name"),
    ]
    .into_iter()
    .flatten()
    {
        keys.push(normalize_match_key(&name_field));
        let clean = sanitize_download_name(&name_field, &url);
        if !clean.is_empty() {
            keys.push(normalize_match_key(&clean));
        }
    }

    let target = MatchedTarget {
        file_key: fk,
        url,
        thread_id: thread_id.to_string(),
        msg_id: msg_id.to_string(),
        ts,
    };

    for k in keys {
        if k.is_empty() {
            continue;
        }
        match out.get(&k) {
            Some(prev) if prev.ts >= target.ts => {}
            _ => {
                out.insert(k, target.clone());
            }
        }
    }
}

fn collect_candidate_files(root: &Path) -> Result<Vec<(PathBuf, String, &'static str, u64)>, String> {
    if !root.is_dir() {
        return Err(format!("Thư mục không tồn tại: {}", root.display()));
    }
    let meta_root = fs::symlink_metadata(root)
        .map_err(|e| format!("Không truy cập được {}: {e}", root.display()))?;
    if meta_root.file_type().is_symlink() {
        return Err("Từ chối quét thư mục symlink/junction để đảm bảo an toàn".into());
    }

    let mut out = Vec::new();
    let mut stack: Vec<(PathBuf, usize)> = vec![(root.to_path_buf(), 0)];
    while let Some((dir, depth)) = stack.pop() {
        if depth > MAX_SCAN_DEPTH {
            continue;
        }
        let Ok(rd) = fs::read_dir(&dir) else {
            continue;
        };
        for ent in rd.flatten() {
            let p = ent.path();
            let Ok(md) = fs::symlink_metadata(&p) else {
                continue;
            };
            // Bỏ qua symlink / junction để tránh vòng lặp hoặc rò rỉ khỏi cây thư mục nguồn.
            if md.file_type().is_symlink() {
                continue;
            }
            if md.is_dir() {
                stack.push((p, depth + 1));
                continue;
            }
            if !md.is_file() || md.len() == 0 {
                continue;
            }
            let name = ent.file_name().to_string_lossy().to_string();
            let lower = name.to_ascii_lowercase();
            if is_ignored_name(&lower) {
                continue;
            }
            let Some(kind) = classify_file_kind(&p, &name) else {
                continue;
            };
            out.push((p, name, kind, md.len()));
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(out)
}

fn copy_file_atomic(src: &Path, dst: &Path) -> Result<u64, String> {
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Tạo thư mục {}: {e}", parent.display()))?;
    }
    let tmp = dst.with_extension(format!("part.{}", nonce()));
    let res = fs::copy(src, &tmp);
    match res {
        Ok(bytes) => {
            if let Err(e) = fs::rename(&tmp, dst) {
                let _ = fs::remove_file(&tmp);
                return Err(format!("Đổi tên tệp đích {}: {e}", dst.display()));
            }
            Ok(bytes)
        }
        Err(e) => {
            let _ = fs::remove_file(&tmp);
            Err(format!("Sao chép {} -> {}: {e}", src.display(), dst.display()))
        }
    }
}

fn ensure_image_extension(file_name: &str, path: &Path) -> String {
    if Path::new(file_name).extension().is_some() {
        return sanitize_download_name(file_name, "");
    }
    if let Ok(mut f) = File::open(path) {
        let mut head = [0u8; 16];
        if let Ok(n) = f.read(&mut head) {
            let b = &head[..n];
            let ext = if b.len() >= 3 && b[0] == 0xFF && b[1] == 0xD8 && b[2] == 0xFF {
                "jpg"
            } else if b.len() >= 8 && &b[..8] == b"\x89PNG\r\n\x1a\n" {
                "png"
            } else if b.len() >= 12 && &b[..4] == b"RIFF" && &b[8..12] == b"WEBP" {
                "webp"
            } else if b.len() >= 6 && (&b[..6] == b"GIF89a" || &b[..6] == b"GIF87a") {
                "gif"
            } else if b.len() >= 2 && &b[..2] == b"BM" {
                "bmp"
            } else {
                ""
            };
            if !ext.is_empty() {
                return sanitize_download_name(&format!("{file_name}.{ext}"), "");
            }
        }
    }
    sanitize_download_name(file_name, "")
}

impl AppCore {
    fn build_media_match_index(&self) -> HashMap<String, MatchedTarget> {
        let mut map = HashMap::new();
        for (tid, mid, mt, content, ts) in self.db.list_media_match_rows() {
            extract_match_keys_from_message(&tid, &mid, &mt, &content, ts, &mut map);
        }
        map
    }

    fn scan_zalopc_items(&self, source_dir: &Path) -> Result<Vec<ScanItem>, String> {
        let raw_files = collect_candidate_files(source_dir)?;
        let match_index = self.build_media_match_index();
        let mut items = Vec::with_capacity(raw_files.len());
        let mut seen_hashes = HashSet::new();

        for (src_path, file_name, kind, size_bytes) in raw_files {
            let Ok(sha256) = sha256_file_hex(&src_path) else {
                continue;
            };
            let key = normalize_match_key(&file_name);
            let matched = match_index.get(&key).cloned();
            let dup_in_batch = !seen_hashes.insert(sha256.clone());
            let dup_in_db = self.db.lookup_local_file_by_sha256(&sha256).is_some()
                || matched
                    .as_ref()
                    .is_some_and(|m| self.db.lookup_local_file(&m.file_key).is_some());

            items.push(ScanItem {
                src_path,
                file_name,
                kind: kind.to_string(),
                size_bytes,
                sha256,
                matched,
                already_imported: dup_in_batch || dup_in_db,
            });
        }
        Ok(items)
    }

    /// Quét thư mục ảnh/tệp Zalo PC trước khi nhập (không sửa đổi dữ liệu).
    pub fn scan_zalopc_folder(&self, source_dir: &Path) -> Result<ZaloPcScanSummary, String> {
        let items = self.scan_zalopc_items(source_dir)?;
        let mut sum = ZaloPcScanSummary {
            source_dir: source_dir.to_path_buf(),
            ..Default::default()
        };
        let mut samples: Vec<(u64, String)> = Vec::new();
        for it in items {
            sum.total_files += 1;
            sum.total_bytes = sum.total_bytes.saturating_add(it.size_bytes);
            match it.kind.as_str() {
                "image" => sum.image_count += 1,
                "video" => sum.video_count += 1,
                _ => sum.other_file_count += 1,
            }
            if it.already_imported {
                sum.duplicate_count += 1;
            } else if it.matched.is_some() {
                sum.matched_count += 1;
            } else {
                sum.unmatched_count += 1;
            }
            samples.push((it.size_bytes, it.file_name));
        }
        samples.sort_by_key(|item| std::cmp::Reverse(item.0));
        sum.sample_names = samples.into_iter().take(5).map(|(_, n)| n).collect();
        Ok(sum)
    }

    /// Nhập ảnh/video/tệp từ thư mục Zalo PC vào kho tài khoản hiện tại (`accounts/<uid>/files/`).
    pub fn import_zalopc_folder<F>(
        &self,
        opts: ImportZaloPcOptions,
        cancel: Arc<AtomicBool>,
        mut on_progress: F,
    ) -> Result<ImportReport, String>
    where
        F: FnMut(ImportProgress),
    {
        let guard = self.session_guard();
        if guard.uid.is_empty() {
            return Err("Chưa đăng nhập tài khoản để nhập dữ liệu".into());
        }

        on_progress(ImportProgress {
            phase: "Đang quét thư mục Zalo PC…".into(),
            done_items: 0,
            total_items: 0,
            done_bytes: 0,
        });

        let items = self.scan_zalopc_items(&opts.source_dir)?;
        let total_items = items.len();
        let files_root = self.account_files_dir();
        let thumbs_root = self.account_thumbs_dir();
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0);

        let mut report = ImportReport::default();
        let mut batch: Vec<LocalFileRow> = Vec::with_capacity(DB_BATCH_SIZE);

        for (idx, it) in items.into_iter().enumerate() {
            if cancel.load(Ordering::Relaxed) || !self.check_session_guard(&guard) {
                report.cancelled = true;
                break;
            }

            on_progress(ImportProgress {
                phase: format!("Đang nhập {}", it.file_name),
                done_items: idx,
                total_items,
                done_bytes: report.imported_bytes,
            });

            let kind_allowed = match it.kind.as_str() {
                "image" => opts.include_images,
                "video" => opts.include_videos,
                _ => opts.include_files,
            };
            if !kind_allowed {
                report.skipped_filtered += 1;
                continue;
            }
            if it.already_imported {
                report.skipped_duplicates += 1;
                continue;
            }
            if it.matched.is_none() && !opts.import_unmatched {
                report.skipped_filtered += 1;
                continue;
            }

            let safe_name = if it.kind == "image" {
                ensure_image_extension(&it.file_name, &it.src_path)
            } else {
                sanitize_download_name(&it.file_name, "")
            };
            if safe_name.is_empty() {
                report.failed_items += 1;
                continue;
            }

            let (fk, tid, mid, url_opt, dest_dir) = if let Some(ref m) = it.matched {
                let thread_seg = sanitize_thread_dir(&m.thread_id);
                let key_seg = short_key_hash(&m.file_key);
                (
                    m.file_key.clone(),
                    m.thread_id.clone(),
                    m.msg_id.clone(),
                    Some(m.url.clone()),
                    files_root.join(thread_seg).join(key_seg),
                )
            } else {
                let fk = format!("import://zalopc/{}", it.sha256);
                let short_sha = it
                    .sha256
                    .get(..12)
                    .map(str::to_string)
                    .unwrap_or_else(|| hex_prefix(it.sha256.as_bytes()));
                (
                    fk,
                    IMPORTED_ZALOPC_THREAD_ID.to_string(),
                    String::new(),
                    None,
                    files_root.join(IMPORTED_ZALOPC_THREAD_ID).join(short_sha),
                )
            };

            let dest_path = dest_dir.join(&safe_name);
            let copied_ok = if dest_path.is_file()
                && fs::metadata(&dest_path).map(|m| m.len()).unwrap_or(0) > 0
            {
                true
            } else {
                copy_file_atomic(&it.src_path, &dest_path).is_ok()
            };

            if !copied_ok {
                report.failed_items += 1;
                continue;
            }

            if opts.move_files {
                if let Ok(dest_sha) = sha256_file_hex(&dest_path) {
                    if dest_sha == it.sha256 {
                        let _ = fs::remove_file(&it.src_path);
                    }
                }
            }

            // Pre-populate cache đĩa cho ảnh khớp tin nhắn để hiển thị ngay 0ms.
            if opts.populate_thumb_cache && it.kind == "image" && it.size_bytes <= MAX_THUMB_PREFILL_BYTES {
                if let Some(ref url) = url_opt {
                    if let Ok(bytes) = fs::read(&dest_path) {
                        if is_native_image_bytes(&bytes) {
                            let ck = cache_key(url, 0);
                            let cache_path = thumbs_root.join(format!("{ck}-orig.bin"));
                            if !cache_path.is_file() {
                                let _ = fs::create_dir_all(&thumbs_root);
                                let tmp_cache = thumbs_root.join(format!("{ck}-{}.bin.tmp", nonce()));
                                if fs::write(&tmp_cache, &bytes).is_ok()
                                    && fs::rename(&tmp_cache, &cache_path).is_err()
                                {
                                    let _ = fs::remove_file(&tmp_cache);
                                }
                            }
                        }
                    }
                }
            }

            let actual_size = fs::metadata(&dest_path).map(|m| m.len()).unwrap_or(it.size_bytes);
            batch.push(LocalFileRow {
                file_key: fk,
                thread_id: tid,
                msg_id: mid,
                kind: it.kind.clone(),
                file_name: safe_name,
                local_path: dest_path.to_string_lossy().to_string(),
                size_bytes: actual_size,
                downloaded_at: now_ms,
                last_accessed_at: now_ms,
                sha256: it.sha256,
            });
            if batch.len() >= DB_BATCH_SIZE {
                self.db.upsert_local_files_batch(&batch);
                batch.clear();
            }

            report.imported_bytes = report.imported_bytes.saturating_add(actual_size);
            if it.matched.is_some() {
                report.imported_matched += 1;
            } else {
                report.imported_unmatched += 1;
            }
        }

        if !batch.is_empty() && self.check_session_guard(&guard) {
            self.db.upsert_local_files_batch(&batch);
        }

        on_progress(ImportProgress {
            phase: if report.cancelled {
                "Đã huỷ nhập dữ liệu".into()
            } else {
                "Hoàn tất nhập dữ liệu".into()
            },
            done_items: total_items,
            total_items,
            done_bytes: report.imported_bytes,
        });

        Ok(report)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backup::{BackupMode, BackupOptions};

    fn test_core(label: &str) -> (AppCore, PathBuf) {
        let dir = std::env::temp_dir().join(format!("zalux-import-{label}-{}", nonce()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        let core = AppCore::new(dir.clone(), tx).expect("AppCore::new");
        core.ctx.lock().unwrap().uid = Some("u_imp".into());
        (core, dir)
    }

    #[tokio::test]
    async fn scan_and_import_zalopc_matches_messages_dedups_and_feeds_photo_raw() {
        let (core, dir) = test_core("match-dedup");
        let src_dir = dir.join("Zalo Received Files");
        fs::create_dir_all(src_dir.join("sub")).unwrap();

        let matched_bytes = b"\xff\xd8\xff\xe0matched-photo-payload".to_vec();
        let unmatched_bytes = b"\x89PNG\r\n\x1a\nunmatched-photo-payload".to_vec();
        fs::write(src_dir.join("holiday.jpg"), &matched_bytes).unwrap();
        fs::write(src_dir.join("sub").join("old_scan.png"), &unmatched_bytes).unwrap();
        // Rác hệ thống phải bị bỏ qua.
        fs::write(src_dir.join("Thumbs.db"), b"junk").unwrap();

        let url = "https://b-f11-zpc.zdn.vn/1/holiday.jpg?key=expired123";
        core.db.cache_message(
            "t_alice",
            "in",
            "Alice",
            "[Ảnh]",
            1_700_000_000_000,
            Some("m_99"),
            Some("c_99"),
            "chat.photo",
            &serde_json::json!({
                "href": url,
                "thumb": "https://t-f11-zpc.zdn.vn/1/thumb.jpg"
            })
            .to_string(),
        );

        let scan1 = core.scan_zalopc_folder(&src_dir).expect("scan1");
        assert_eq!(scan1.total_files, 2);
        assert_eq!(scan1.image_count, 2);
        assert_eq!(scan1.matched_count, 1);
        assert_eq!(scan1.unmatched_count, 1);
        assert_eq!(scan1.duplicate_count, 0);

        let cancel = Arc::new(AtomicBool::new(false));
        let rep1 = core
            .import_zalopc_folder(
                ImportZaloPcOptions {
                    source_dir: src_dir.clone(),
                    ..Default::default()
                },
                cancel.clone(),
                |_| {},
            )
            .expect("import1");
        assert_eq!(rep1.imported_matched, 1);
        assert_eq!(rep1.imported_unmatched, 1);
        assert_eq!(rep1.skipped_duplicates, 0);

        // Chạy lại lần 2 → phải bỏ qua trùng lặp 100%.
        let rep2 = core
            .import_zalopc_folder(
                ImportZaloPcOptions {
                    source_dir: src_dir.clone(),
                    ..Default::default()
                },
                cancel.clone(),
                |_| {},
            )
            .expect("import2");
        assert_eq!(rep2.imported_matched, 0);
        assert_eq!(rep2.imported_unmatched, 0);
        assert_eq!(rep2.skipped_duplicates, 2);

        // Xoá cache thumb để kiểm chứng nhánh fallback đọc từ `local_files` trong `photo_raw` (0 mạng).
        let _ = fs::remove_dir_all(core.account_thumbs_dir());
        let got = core
            .photo_raw("https://b-f11-zpc.zdn.vn/1/holiday.jpg?key=new_expired_token")
            .await
            .expect("photo_raw fallback local_files");
        assert_eq!(got, matched_bytes);

        // Kiểm chứng gói backup mã hoá bao gồm luôn cả ảnh chưa khớp trong `_imported_zalopc`.
        let backup_dest = dir.join("backups");
        let backup_rep = core
            .create_encrypted_backup(
                "Tester".into(),
                backup_dest,
                "BackupPass123".into(),
                BackupOptions {
                    mode: BackupMode::Manual,
                    ..Default::default()
                },
                |_| {},
                cancel,
            )
            .await
            .expect("backup includes imported media");
        assert_eq!(backup_rep.manifest.media_count, 2);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn import_zalopc_respects_cancel_flag() {
        let (core, dir) = test_core("cancel");
        let src_dir = dir.join("src");
        fs::create_dir_all(&src_dir).unwrap();
        fs::write(src_dir.join("a.jpg"), b"\xff\xd8\xff\xe0aaa").unwrap();
        fs::write(src_dir.join("b.jpg"), b"\xff\xd8\xff\xe0bbb").unwrap();

        let cancel = Arc::new(AtomicBool::new(true));
        let rep = core
            .import_zalopc_folder(
                ImportZaloPcOptions {
                    source_dir: src_dir,
                    ..Default::default()
                },
                cancel,
                |_| {},
            )
            .expect("import cancel");
        assert!(rep.cancelled);
        assert_eq!(rep.imported_matched + rep.imported_unmatched, 0);

        let _ = fs::remove_dir_all(&dir);
    }
}
