//! Sao lưu mã hoá độc lập (Argon2id + AES-256-GCM streaming) & trình đọc Offline cho Zalo Rust.
//!
//! - Tách hoàn toàn khỏi `master_key_v1` trong OS Keyring để gói backup có thể mở lại
//!   độc lập trên máy khác / sau khi cài lại hệ điều hành bằng mật khẩu người dùng đặt.
//! - Hỗ trợ cả sao lưu thủ công (`Manual`) lẫn đặt lịch hằng ngày (`Daily`) kèm xoay vòng
//!   chỉ riêng các gói `*_daily` (bảo toàn 100% gói `*_manual`).

use std::fs::{self, File};
use std::io::{BufRead, BufReader, BufWriter, Read, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};
use base64::Engine as _;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::core::AppCore;
use crate::db::{
    open_readonly_sqlite, query_backup_conversations, query_backup_messages, BackupConvRow,
    BackupMsgRow,
};
use crate::media::{
    media_file_key, media_from_rows_with_meta, sanitize_download_name, sanitize_thread_dir,
};
use crate::vault;

const MAGIC_HEADER: &[u8; 8] = b"ZRENC001";
const CHUNK_SIZE: usize = 64 * 1024;
const VIEWER_TEMP_PREFIX: &str = "zalo-rust-viewer-";

static VIEWER_TEMP_SEQ: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BackupMode {
    Manual,
    Daily,
}

impl BackupMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Manual => "manual",
            Self::Daily => "daily",
        }
    }
}

#[derive(Debug, Clone)]
pub struct BackupOptions {
    /// `None` = sao lưu toàn bộ hội thoại của tài khoản; `Some(vec)` = lọc theo `thread_id`.
    pub thread_ids: Option<Vec<String>>,
    pub include_media: bool,
    pub prefetch_missing_media: bool,
    pub include_files: bool,
    pub mode: BackupMode,
    /// Số bản `_daily` tối đa giữ lại (0 = không xoá).
    pub keep_last: u16,
}

impl Default for BackupOptions {
    fn default() -> Self {
        Self {
            thread_ids: None,
            include_media: true,
            prefetch_missing_media: false,
            include_files: true,
            mode: BackupMode::Manual,
            keep_last: 7,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct BackupProgress {
    pub phase: String,
    pub done_items: usize,
    pub total_items: usize,
    pub done_bytes: u64,
    pub skipped_urls: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupManifest {
    pub version: u32,
    pub uid: String,
    pub account_name: String,
    pub created_at: String,
    pub mode: BackupMode,
    pub msg_count: u64,
    pub conv_count: u64,
    pub media_count: u64,
    pub media_bytes: u64,
    pub skipped_urls: usize,
    pub kdf: String,
    pub salt_b64: String,
    pub cipher: String,
    pub sha256_db: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaIndexEntry {
    pub file_key: String,
    pub thread_id: String,
    pub msg_id: String,
    pub kind: String,
    pub file_name: String,
    pub rel_path: String,
    pub size_bytes: u64,
    pub sha256: String,
}

#[derive(Debug, Clone)]
pub struct BackupReport {
    pub backup_dir: PathBuf,
    pub manifest: BackupManifest,
}

pub fn now_utc_iso_and_stamp() -> (String, String) {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let days = secs.div_euclid(86_400);
    let sod = secs.rem_euclid(86_400);
    let hour = sod / 3600;
    let min = (sod % 3600) / 60;
    let sec = sod % 60;
    let (year, month, day) = civil_from_days(days);
    (
        format!("{year:04}-{month:02}-{day:02}T{hour:02}:{min:02}:{sec:02}Z"),
        format!("{year:04}{month:02}{day:02}_{hour:02}{min:02}{sec:02}"),
    )
}

/// Thuật toán Howard Hinnant đổi số ngày từ 1970-01-01 sang (year, month, day) UTC.
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + if m <= 2 { 1 } else { 0 };
    (year, m as u32, d as u32)
}

pub fn sha256_file_hex(path: &Path) -> Result<String, String> {
    let f =
        File::open(path).map_err(|e| format!("mở tệp tính SHA-256 {}: {e}", path.display()))?;
    let mut reader = BufReader::new(f);
    let mut hasher = Sha256::new();
    let mut buf = [0u8; CHUNK_SIZE];
    loop {
        let n = reader.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(vault::encode_hex(&hasher.finalize()))
}

fn make_chunk_nonce(base_nonce: &[u8; 8], chunk_idx: u32) -> [u8; 12] {
    let mut nonce = [0u8; 12];
    nonce[..8].copy_from_slice(base_nonce);
    nonce[8..12].copy_from_slice(&chunk_idx.to_le_bytes());
    nonce
}

fn chunk_aad(tag: &str, chunk_idx: u32, is_last: bool) -> Vec<u8> {
    format!("{tag}:{chunk_idx}:{}", u8::from(is_last)).into_bytes()
}

fn read_full_or_eof<R: Read>(reader: &mut R, dst: &mut [u8]) -> std::io::Result<usize> {
    let mut total = 0;
    while total < dst.len() {
        let n = reader.read(&mut dst[total..])?;
        if n == 0 {
            break;
        }
        total += n;
    }
    Ok(total)
}

pub fn encrypt_reader_to_file<R: Read>(
    reader: &mut R,
    out_path: &Path,
    key: &[u8; 32],
    tag: &str,
) -> Result<(), String> {
    if let Some(parent) = out_path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let cipher =
        Aes256Gcm::new_from_slice(key).map_err(|e| format!("khởi tạo AES-256-GCM: {e}"))?;
    let base_nonce = vault::random_bytes::<8>()?;
    let file = File::create(out_path)
        .map_err(|e| format!("tạo tệp mã hoá {}: {e}", out_path.display()))?;
    let mut writer = BufWriter::new(file);
    writer.write_all(MAGIC_HEADER).map_err(|e| e.to_string())?;
    writer.write_all(&base_nonce).map_err(|e| e.to_string())?;

    let mut chunk_idx: u32 = 0;
    let mut buf = vec![0u8; CHUNK_SIZE];
    let mut next_buf = vec![0u8; CHUNK_SIZE];

    let mut cur_len = read_full_or_eof(reader, &mut buf).map_err(|e| e.to_string())?;
    loop {
        let next_len = if cur_len == CHUNK_SIZE {
            read_full_or_eof(reader, &mut next_buf).map_err(|e| e.to_string())?
        } else {
            0
        };
        let is_last = next_len == 0;
        let nonce_bytes = make_chunk_nonce(&base_nonce, chunk_idx);
        let aad = chunk_aad(tag, chunk_idx, is_last);
        let ct = cipher
            .encrypt(
                Nonce::from_slice(&nonce_bytes),
                Payload {
                    msg: &buf[..cur_len],
                    aad: &aad,
                },
            )
            .map_err(|e| format!("lỗi mã hoá block {chunk_idx}: {e}"))?;

        let ct_len =
            u32::try_from(ct.len()).map_err(|_| "block mã hoá vượt quá u32".to_string())?;
        writer
            .write_all(&ct_len.to_le_bytes())
            .map_err(|e| e.to_string())?;
        writer.write_all(&ct).map_err(|e| e.to_string())?;

        if is_last {
            break;
        }
        chunk_idx = chunk_idx
            .checked_add(1)
            .ok_or_else(|| "tệp quá lớn vượt quá giới hạn chunk".to_string())?;
        std::mem::swap(&mut buf, &mut next_buf);
        cur_len = next_len;
    }
    writer.flush().map_err(|e| e.to_string())?;
    vault::set_file_mode_0600(out_path);
    Ok(())
}

pub fn decrypt_file_to_writer<W: Write>(
    enc_path: &Path,
    writer: &mut W,
    key: &[u8; 32],
    tag: &str,
) -> Result<(), String> {
    let file = File::open(enc_path)
        .map_err(|e| format!("mở tệp mã hoá {}: {e}", enc_path.display()))?;
    let mut reader = BufReader::new(file);

    let mut magic = [0u8; 8];
    reader
        .read_exact(&mut magic)
        .map_err(|_| "Tệp backup hỏng hoặc sai định dạng header".to_string())?;
    if &magic != MAGIC_HEADER {
        return Err("Định dạng tệp mã hoá không hợp lệ".to_string());
    }
    let mut base_nonce = [0u8; 8];
    reader
        .read_exact(&mut base_nonce)
        .map_err(|_| "Tệp backup thiếu nonce".to_string())?;

    let cipher =
        Aes256Gcm::new_from_slice(key).map_err(|e| format!("khởi tạo AES-256-GCM: {e}"))?;
    let mut chunk_idx: u32 = 0;
    let max_ct_len = CHUNK_SIZE + 16;

    loop {
        let mut len_buf = [0u8; 4];
        reader
            .read_exact(&mut len_buf)
            .map_err(|_| "Tệp backup bị cắt cụt giữa chừng".to_string())?;
        let ct_len = u32::from_le_bytes(len_buf) as usize;
        if ct_len < 16 || ct_len > max_ct_len {
            return Err("Kích thước block mã hoá không hợp lệ".to_string());
        }
        let mut ct = vec![0u8; ct_len];
        reader
            .read_exact(&mut ct)
            .map_err(|_| "Tệp backup bị thiếu dữ liệu block".to_string())?;

        let is_last = reader
            .fill_buf()
            .map_err(|e| format!("Lỗi đọc luồng mã hoá: {e}"))?
            .is_empty();
        let nonce_bytes = make_chunk_nonce(&base_nonce, chunk_idx);
        let aad = chunk_aad(tag, chunk_idx, is_last);
        let plain = cipher
            .decrypt(
                Nonce::from_slice(&nonce_bytes),
                Payload { msg: &ct, aad: &aad },
            )
            .map_err(|_| {
                "Sai mật khẩu backup hoặc tệp dữ liệu đã bị sửa đổi/hỏng".to_string()
            })?;

        writer.write_all(&plain).map_err(|e| e.to_string())?;
        if is_last {
            break;
        }
        chunk_idx = chunk_idx
            .checked_add(1)
            .ok_or_else(|| "Số lượng chunk vượt quá giới hạn".to_string())?;
    }
    writer.flush().map_err(|e| e.to_string())?;
    Ok(())
}

fn validate_safe_rel_path(rel: &str) -> Result<PathBuf, String> {
    let trimmed = rel.trim();
    if trimmed.is_empty() {
        return Err("đường dẫn media rỗng".into());
    }
    let p = Path::new(trimmed);
    for comp in p.components() {
        match comp {
            Component::Normal(_) => {}
            _ => return Err(format!("đường dẫn media không an toàn: {trimmed}")),
        }
    }
    Ok(p.to_path_buf())
}

fn sanitize_backup_uid(raw: &str) -> Result<String, String> {
    let uid = raw.trim();
    if uid.is_empty()
        || uid.len() > 64
        || !uid
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    {
        return Err("UID tài khoản không hợp lệ để sao lưu".into());
    }
    Ok(uid.to_string())
}

/// Xoay vòng các thư mục backup tự động (`ZaloRust_Backup_<uid>_*_daily`), giữ tối đa `keep_last`.
/// Tuyệt đối không xoá các bản sao lưu thủ công (`*_manual`).
pub fn rotate_daily_backups(backup_root: &Path, uid: &str, keep_last: u16) -> usize {
    if keep_last == 0 {
        return 0;
    }
    let Ok(uid) = sanitize_backup_uid(uid) else {
        return 0;
    };
    let prefix = format!("ZaloRust_Backup_{uid}_");
    let suffix = "_daily";
    let Ok(rd) = fs::read_dir(backup_root) else {
        return 0;
    };
    let mut daily_dirs: Vec<(String, PathBuf)> = rd
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            if !p.is_dir() {
                return None;
            }
            let name = p.file_name()?.to_str()?.to_string();
            if name.starts_with(&prefix) && name.ends_with(suffix) {
                Some((name, p))
            } else {
                None
            }
        })
        .collect();

    if daily_dirs.len() <= keep_last as usize {
        return 0;
    }
    // Tên chứa YYYYMMDD_HHMMSS nên sắp xếp từ mới → cũ theo thứ tự từ điển đảo.
    daily_dirs.sort_by(|a, b| b.0.cmp(&a.0));
    let mut removed = 0usize;
    for (_, old_path) in daily_dirs.into_iter().skip(keep_last as usize) {
        if fs::remove_dir_all(&old_path).is_ok() {
            removed += 1;
        }
    }
    removed
}

/// Dọn tệp DB tạm còn sót từ các phiên xem lại backup trước nếu quá 1 giờ.
pub fn cleanup_stale_viewer_temps() {
    let dir = std::env::temp_dir();
    let Ok(rd) = fs::read_dir(&dir) else {
        return;
    };
    let cutoff = SystemTime::now()
        .checked_sub(Duration::from_secs(3600))
        .unwrap_or(UNIX_EPOCH);
    for entry in rd.flatten() {
        let p = entry.path();
        let Some(name) = p.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if !name.starts_with(VIEWER_TEMP_PREFIX) {
            continue;
        }
        let stale = entry
            .metadata()
            .and_then(|m| m.modified())
            .map(|t| t < cutoff)
            .unwrap_or(false);
        if stale {
            let _ = fs::remove_file(&p);
        }
    }
}

impl AppCore {
    /// Đếm nhanh số ảnh/video/tệp tiềm năng chưa tải về máy cho UI ước tính.
    pub fn count_missing_media_candidates(
        &self,
        thread_ids: Option<&[String]>,
        include_files: bool,
    ) -> usize {
        let rows = self
            .db
            .list_media_rows_for_prefetch(thread_ids, include_files, 3000);
        let mut by_thread: std::collections::HashMap<
            String,
            Vec<(String, String, String, i64, String, String)>,
        > = std::collections::HashMap::new();
        for (tid, mt, text, content, ts, msg_id, cli_id) in rows {
            by_thread
                .entry(tid)
                .or_default()
                .push((mt, text, content, ts, msg_id, cli_id));
        }

        let mut missing = 0usize;
        let mut seen = std::collections::HashSet::new();
        for (_, t_rows) in by_thread {
            let val = media_from_rows_with_meta(t_rows, Some(&self.data_dir));
            for key in ["photos", "files"] {
                if key == "files" && !include_files {
                    continue;
                }
                if let Some(arr) = val.get(key).and_then(|x| x.as_array()) {
                    for item in arr {
                        let url = item
                            .get("href")
                            .or_else(|| item.get("url"))
                            .and_then(|x| x.as_str())
                            .unwrap_or("")
                            .trim();
                        if url.is_empty() || !seen.insert(url.to_string()) {
                            continue;
                        }
                        let fk = media_file_key(url);
                        let on_disk = self
                            .db
                            .lookup_local_file(&fk)
                            .is_some_and(|lf| Path::new(&lf.local_path).is_file());
                        if !on_disk {
                            missing += 1;
                        }
                    }
                }
            }
        }
        missing
    }

    async fn prefetch_missing_media<F>(
        &self,
        opts: &BackupOptions,
        on_progress: &F,
        cancel: &AtomicBool,
    ) -> Result<usize, String>
    where
        F: Fn(BackupProgress) + Send + Sync,
    {
        let db = self.db.clone();
        let data_dir = self.data_dir.clone();
        let tids = opts.thread_ids.clone();
        let include_files = opts.include_files;

        let jobs: Vec<(String, String, String, String, String)> =
            tokio::task::spawn_blocking(move || {
                let rows = db.list_media_rows_for_prefetch(tids.as_deref(), include_files, 3000);
                let mut by_thread: std::collections::HashMap<
                    String,
                    Vec<(String, String, String, i64, String, String)>,
                > = std::collections::HashMap::new();
                for (tid, mt, text, content, ts, msg_id, cli_id) in rows {
                    by_thread
                        .entry(tid)
                        .or_default()
                        .push((mt, text, content, ts, msg_id, cli_id));
                }

                let mut out = Vec::new();
                let mut seen = std::collections::HashSet::new();
                for (tid, t_rows) in by_thread {
                    let val = media_from_rows_with_meta(t_rows, Some(&data_dir));
                    if let Some(arr) = val.get("photos").and_then(|x| x.as_array()) {
                        for item in arr {
                            let url = item
                                .get("href")
                                .or_else(|| item.get("url"))
                                .and_then(|x| x.as_str())
                                .unwrap_or("")
                                .trim();
                            if url.is_empty() || !seen.insert(url.to_string()) {
                                continue;
                            }
                            let fk = media_file_key(url);
                            let on_disk = db
                                .lookup_local_file(&fk)
                                .is_some_and(|lf| Path::new(&lf.local_path).is_file());
                            if !on_disk {
                                let msg_id = item
                                    .get("msg_id")
                                    .and_then(|x| x.as_str())
                                    .unwrap_or("")
                                    .to_string();
                                let mt = item
                                    .get("type")
                                    .and_then(|x| x.as_str())
                                    .unwrap_or("");
                                let kind = if mt.contains("video") { "video" } else { "photo" };
                                let fname = sanitize_download_name("", url);
                                out.push((
                                    tid.clone(),
                                    msg_id,
                                    kind.to_string(),
                                    url.to_string(),
                                    fname,
                                ));
                            }
                        }
                    }
                    if include_files {
                        if let Some(arr) = val.get("files").and_then(|x| x.as_array()) {
                            for item in arr {
                                let url = item
                                    .get("href")
                                    .and_then(|x| x.as_str())
                                    .unwrap_or("")
                                    .trim();
                                if url.is_empty() || !seen.insert(url.to_string()) {
                                    continue;
                                }
                                let fk = media_file_key(url);
                                let on_disk = db
                                    .lookup_local_file(&fk)
                                    .is_some_and(|lf| Path::new(&lf.local_path).is_file());
                                if !on_disk {
                                    let title = item
                                        .get("title")
                                        .and_then(|x| x.as_str())
                                        .unwrap_or("");
                                    let msg_id = item
                                        .get("msg_id")
                                        .and_then(|x| x.as_str())
                                        .unwrap_or("")
                                        .to_string();
                                    let fname = sanitize_download_name(title, url);
                                    out.push((
                                        tid.clone(),
                                        msg_id,
                                        "file".to_string(),
                                        url.to_string(),
                                        fname,
                                    ));
                                }
                            }
                        }
                    }
                }
                out
            })
            .await
            .map_err(|e| e.to_string())?;

        let total = jobs.len();
        let mut skipped = 0usize;
        for (idx, (tid, msg_id, kind, url, fname)) in jobs.into_iter().enumerate() {
            if cancel.load(Ordering::Relaxed) {
                return Err("Đã huỷ sao lưu theo yêu cầu người dùng".into());
            }
            on_progress(BackupProgress {
                phase: "prefetch".into(),
                done_items: idx,
                total_items: total,
                done_bytes: 0,
                skipped_urls: skipped,
            });
            if self
                .save_for_thread(&tid, &msg_id, &kind, &url, &fname)
                .await
                .is_err()
            {
                skipped += 1;
            }
            tokio::time::sleep(Duration::from_millis(60)).await;
        }
        Ok(skipped)
    }

    /// Tạo Gói Backup Mã hoá Độc lập (Argon2id + AES-256-GCM streaming) tại `dest_root`.
    pub async fn create_encrypted_backup<F>(
        &self,
        account_name: String,
        dest_root: PathBuf,
        passphrase: String,
        opts: BackupOptions,
        on_progress: F,
        cancel: Arc<AtomicBool>,
    ) -> Result<BackupReport, String>
    where
        F: Fn(BackupProgress) + Send + Sync + 'static,
    {
        if passphrase.chars().count() < 8 {
            return Err("Mật khẩu bảo vệ gói backup cần tối thiểu 8 ký tự".into());
        }
        let uid = self
            .current_uid()
            .or_else(|| self.db.current_owner_uid())
            .ok_or_else(|| "Chưa có tài khoản đang đăng nhập để sao lưu".to_string())?;
        let uid = sanitize_backup_uid(&uid)?;

        let skipped_urls = if opts.include_media && opts.prefetch_missing_media {
            self.prefetch_missing_media(&opts, &on_progress, &cancel)
                .await?
        } else {
            0
        };

        if cancel.load(Ordering::Relaxed) {
            return Err("Đã huỷ sao lưu theo yêu cầu người dùng".into());
        }

        let db = self.db.clone();
        let core_guard = self.session_guard();
        let core_clone = self.clone();

        tokio::task::spawn_blocking(move || -> Result<BackupReport, String> {
            fs::create_dir_all(&dest_root)
                .map_err(|e| format!("không tạo được thư mục đích {}: {e}", dest_root.display()))?;
            vault::set_dir_mode_0700(&dest_root);

            let (created_at, stamp) = now_utc_iso_and_stamp();
            let final_name = format!("ZaloRust_Backup_{uid}_{stamp}_{}", opts.mode.as_str());
            let stage_dir = dest_root.join(format!(".{final_name}.tmp-{}", std::process::id()));
            let _ = fs::remove_dir_all(&stage_dir);
            fs::create_dir_all(stage_dir.join("media"))
                .map_err(|e| format!("tạo thư mục tạm backup: {e}"))?;
            vault::set_dir_mode_0700(&stage_dir);

            let cleanup_stage = |dir: &Path| {
                let _ = fs::remove_dir_all(dir);
            };

            // Bước 1: Snapshot SQLite nhất quán từ WAL read_conn rồi mã hoá sang messages.sqlite.enc.
            on_progress(BackupProgress {
                phase: "snapshot".into(),
                done_items: 0,
                total_items: 1,
                done_bytes: 0,
                skipped_urls,
            });
            let plain_db_tmp = stage_dir.join("messages.sqlite.plain.tmp");
            let (msg_count, conv_count) =
                match db.snapshot_to_plaintext_file(&plain_db_tmp, opts.thread_ids.as_deref()) {
                    Ok(counts) => counts,
                    Err(e) => {
                        cleanup_stage(&stage_dir);
                        return Err(e);
                    }
                };
            let sha256_db = match sha256_file_hex(&plain_db_tmp) {
                Ok(h) => h,
                Err(e) => {
                    cleanup_stage(&stage_dir);
                    return Err(e);
                }
            };

            let salt = vault::random_bytes::<16>()?;
            let key = vault::derive_key_argon2id(&passphrase, &salt)?;
            let enc_db_path = stage_dir.join("messages.sqlite.enc");
            let mut db_reader = match File::open(&plain_db_tmp) {
                Ok(f) => BufReader::new(f),
                Err(e) => {
                    cleanup_stage(&stage_dir);
                    return Err(e.to_string());
                }
            };
            if let Err(e) =
                encrypt_reader_to_file(&mut db_reader, &enc_db_path, &key, &format!("db:{uid}"))
            {
                drop(db_reader);
                cleanup_stage(&stage_dir);
                return Err(e);
            }
            drop(db_reader);
            let _ = fs::remove_file(&plain_db_tmp);

            if !core_clone.check_session_guard(&core_guard) {
                cleanup_stage(&stage_dir);
                return Err("Phiên tài khoản đã thay đổi trong lúc sao lưu — đã huỷ an toàn".into());
            }

            // Bước 2: Mã hoá toàn bộ ảnh & tệp đính kèm theo stream 64 KiB.
            let mut media_entries: Vec<MediaIndexEntry> = Vec::new();
            let mut media_bytes: u64 = 0;

            if opts.include_media {
                let candidates: Vec<_> = db
                    .list_local_files_for_backup(opts.thread_ids.as_deref())
                    .into_iter()
                    .filter(|row| {
                        let keep_kind = opts.include_files
                            || matches!(row.kind.as_str(), "photo" | "video" | "image");
                        keep_kind && Path::new(&row.local_path).is_file()
                    })
                    .collect();
                let total_media = candidates.len();

                for (idx, row) in candidates.into_iter().enumerate() {
                    if cancel.load(Ordering::Relaxed) {
                        cleanup_stage(&stage_dir);
                        return Err("Đã huỷ sao lưu theo yêu cầu người dùng".into());
                    }
                    if !core_clone.check_session_guard(&core_guard) {
                        cleanup_stage(&stage_dir);
                        return Err(
                            "Phiên tài khoản đã thay đổi trong lúc sao lưu — đã huỷ an toàn".into(),
                        );
                    }

                    let src_path = PathBuf::from(&row.local_path);
                    let thread_seg = sanitize_thread_dir(&row.thread_id);
                    let safe_name = sanitize_download_name(&row.file_name, &row.local_path);
                    let rel_path = format!("{thread_seg}/{idx:05}_{safe_name}.enc");
                    let out_path = stage_dir.join("media").join(&thread_seg).join(format!(
                        "{idx:05}_{safe_name}.enc"
                    ));

                    let file_sha = sha256_file_hex(&src_path)?;
                    let actual_size = fs::metadata(&src_path).map(|m| m.len()).unwrap_or(row.size_bytes);
                    let mut src_reader = BufReader::new(
                        File::open(&src_path).map_err(|e| format!("mở media nguồn: {e}"))?,
                    );
                    if let Err(e) = encrypt_reader_to_file(
                        &mut src_reader,
                        &out_path,
                        &key,
                        &format!("media:{rel_path}"),
                    ) {
                        cleanup_stage(&stage_dir);
                        return Err(e);
                    }

                    media_bytes = media_bytes.saturating_add(actual_size);
                    media_entries.push(MediaIndexEntry {
                        file_key: row.file_key,
                        thread_id: row.thread_id,
                        msg_id: row.msg_id,
                        kind: row.kind,
                        file_name: safe_name,
                        rel_path,
                        size_bytes: actual_size,
                        sha256: file_sha,
                    });

                    on_progress(BackupProgress {
                        phase: "media".into(),
                        done_items: idx + 1,
                        total_items: total_media,
                        done_bytes: media_bytes,
                        skipped_urls,
                    });
                }
            }

            let idx_json = serde_json::to_vec(&media_entries).map_err(|e| e.to_string())?;
            let mut idx_cursor = std::io::Cursor::new(idx_json);
            if let Err(e) = encrypt_reader_to_file(
                &mut idx_cursor,
                &stage_dir.join("media").join("index.json.enc"),
                &key,
                &format!("index:{uid}"),
            ) {
                cleanup_stage(&stage_dir);
                return Err(e);
            }

            let manifest = BackupManifest {
                version: 1,
                uid: uid.clone(),
                account_name: account_name.trim().to_string(),
                created_at,
                mode: opts.mode,
                msg_count,
                conv_count,
                media_count: media_entries.len() as u64,
                media_bytes,
                skipped_urls,
                kdf: "argon2id".to_string(),
                salt_b64: base64::engine::general_purpose::STANDARD.encode(salt),
                cipher: "aes-256-gcm".to_string(),
                sha256_db,
            };
            let manifest_json =
                serde_json::to_string_pretty(&manifest).map_err(|e| e.to_string())?;
            fs::write(stage_dir.join("manifest.json"), manifest_json).map_err(|e| {
                cleanup_stage(&stage_dir);
                format!("ghi manifest.json: {e}")
            })?;
            vault::set_file_mode_0600(&stage_dir.join("manifest.json"));

            let final_dir = dest_root.join(&final_name);
            if final_dir.exists() {
                let _ = fs::remove_dir_all(&final_dir);
            }
            fs::rename(&stage_dir, &final_dir).map_err(|e| {
                cleanup_stage(&stage_dir);
                format!("hoàn tất thư mục backup {}: {e}", final_dir.display())
            })?;

            if opts.mode == BackupMode::Daily && opts.keep_last > 0 {
                let _ = rotate_daily_backups(&dest_root, &uid, opts.keep_last);
            }

            Ok(BackupReport {
                backup_dir: final_dir,
                manifest,
            })
        })
        .await
        .map_err(|e| format!("tác vụ sao lưu bị gián đoạn: {e}"))?
    }
}

struct TempDbGuard(PathBuf);

impl Drop for TempDbGuard {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
        for suffix in ["-wal", "-shm", "-journal"] {
            let side = PathBuf::from(format!("{}{suffix}", self.0.display()));
            let _ = fs::remove_file(side);
        }
    }
}

/// Phiên đọc gói backup mã hoá độc lập (chỉ đọc, tự xoá khoá khỏi RAM và dọn file SQLite tạm khi `Drop`).
pub struct BackupArchive {
    backup_dir: PathBuf,
    manifest: BackupManifest,
    key: [u8; 32],
    temp_db_path: PathBuf,
    conn: rusqlite::Connection,
    media_entries: Vec<MediaIndexEntry>,
    // Khai báo sau `conn` để Rust đóng `rusqlite::Connection` trước khi xoá tệp tạm trên Windows.
    _temp_db_guard: TempDbGuard,
}

impl Drop for BackupArchive {
    fn drop(&mut self) {
        self.key.fill(0);
    }
}

impl BackupArchive {
    pub fn read_manifest(backup_dir: &Path) -> Result<BackupManifest, String> {
        let raw = fs::read_to_string(backup_dir.join("manifest.json"))
            .map_err(|e| format!("Không đọc được manifest.json trong gói backup: {e}"))?;
        let manifest: BackupManifest =
            serde_json::from_str(&raw).map_err(|e| format!("manifest.json không hợp lệ: {e}"))?;
        if manifest.version != 1 || manifest.kdf != "argon2id" || manifest.cipher != "aes-256-gcm" {
            return Err("Phiên bản hoặc thuật toán của gói backup không được hỗ trợ".into());
        }
        sanitize_backup_uid(&manifest.uid)?;
        Ok(manifest)
    }

    pub fn open(backup_dir: &Path, passphrase: &str) -> Result<Self, String> {
        let manifest = Self::read_manifest(backup_dir)?;
        let salt_vec = base64::engine::general_purpose::STANDARD
            .decode(manifest.salt_b64.trim())
            .map_err(|_| "Salt trong manifest không hợp lệ".to_string())?;
        let salt: [u8; 16] = salt_vec
            .try_into()
            .map_err(|_| "Salt trong manifest phải dài đúng 16 byte".to_string())?;
        let key = vault::derive_key_argon2id(passphrase, &salt)?;

        let seq = VIEWER_TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let temp_db_path = std::env::temp_dir().join(format!(
            "{VIEWER_TEMP_PREFIX}{}-{seq}.sqlite",
            std::process::id()
        ));
        let _ = fs::remove_file(&temp_db_path);

        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            fs::OpenOptions::new()
                .write(true)
                .create(true)
                .truncate(true)
                .mode(0o600)
                .open(&temp_db_path)
                .map_err(|e| format!("tạo DB tạm 0600: {e}"))?;
        }

        let decrypt_res = (|| -> Result<(), String> {
            let db_file = File::create(&temp_db_path)
                .map_err(|e| format!("tạo tệp DB giải mã tạm: {e}"))?;
            let mut writer = BufWriter::new(db_file);
            decrypt_file_to_writer(
                &backup_dir.join("messages.sqlite.enc"),
                &mut writer,
                &key,
                &format!("db:{}", manifest.uid),
            )?;
            drop(writer);
            vault::set_file_mode_0600(&temp_db_path);
            let actual_sha = sha256_file_hex(&temp_db_path)?;
            if !actual_sha.eq_ignore_ascii_case(&manifest.sha256_db) {
                return Err("SHA-256 của DB backup không khớp manifest".into());
            }
            Ok(())
        })();
        if let Err(e) = decrypt_res {
            let _ = fs::remove_file(&temp_db_path);
            return Err(e);
        }

        let mut idx_buf = Vec::new();
        if let Err(e) = decrypt_file_to_writer(
            &backup_dir.join("media").join("index.json.enc"),
            &mut idx_buf,
            &key,
            &format!("index:{}", manifest.uid),
        ) {
            let _ = fs::remove_file(&temp_db_path);
            return Err(e);
        }
        let media_entries: Vec<MediaIndexEntry> = serde_json::from_slice(&idx_buf).map_err(|e| {
            let _ = fs::remove_file(&temp_db_path);
            format!("Lỗi đọc media/index.json.enc: {e}")
        })?;

        let conn = match open_readonly_sqlite(&temp_db_path) {
            Ok(c) => c,
            Err(e) => {
                let _ = fs::remove_file(&temp_db_path);
                return Err(e);
            }
        };

        Ok(Self {
            backup_dir: backup_dir.to_path_buf(),
            manifest,
            key,
            temp_db_path: temp_db_path.clone(),
            conn,
            media_entries,
            _temp_db_guard: TempDbGuard(temp_db_path),
        })
    }

    pub fn manifest(&self) -> &BackupManifest {
        &self.manifest
    }

    pub fn temp_db_path(&self) -> &Path {
        &self.temp_db_path
    }

    pub fn media_entries(&self) -> &[MediaIndexEntry] {
        &self.media_entries
    }

    pub fn conversations(&self) -> Vec<BackupConvRow> {
        query_backup_conversations(&self.conn)
    }

    pub fn messages(
        &self,
        thread_id: &str,
        search: Option<&str>,
        limit: usize,
        offset: usize,
    ) -> Vec<BackupMsgRow> {
        query_backup_messages(&self.conn, thread_id, search, limit, offset)
    }

    pub fn media_for_thread(&self, thread_id: &str) -> Vec<&MediaIndexEntry> {
        let tid = thread_id.trim();
        self.media_entries
            .iter()
            .filter(|e| e.thread_id == tid)
            .collect()
    }

    pub fn find_media_entry(&self, thread_id: &str, msg_id: &str) -> Option<&MediaIndexEntry> {
        let tid = thread_id.trim();
        let mid = msg_id.trim();
        if !mid.is_empty() {
            if let Some(found) = self
                .media_entries
                .iter()
                .find(|e| e.thread_id == tid && e.msg_id == mid)
            {
                return Some(found);
            }
        }
        None
    }

    pub fn read_media_bytes(&self, rel_path: &str) -> Result<Vec<u8>, String> {
        let safe = validate_safe_rel_path(rel_path)?;
        let enc_path = self.backup_dir.join("media").join(safe);
        let mut out = Vec::new();
        decrypt_file_to_writer(&enc_path, &mut out, &self.key, &format!("media:{rel_path}"))?;
        Ok(out)
    }

    pub fn export_media_file(&self, rel_path: &str, dest: &Path) -> Result<(), String> {
        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let safe = validate_safe_rel_path(rel_path)?;
        let enc_path = self.backup_dir.join("media").join(safe);
        let mut writer =
            BufWriter::new(File::create(dest).map_err(|e| format!("tạo tệp xuất: {e}"))?);
        decrypt_file_to_writer(&enc_path, &mut writer, &self.key, &format!("media:{rel_path}"))
    }

    pub fn decrypt_sqlite_to(&self, dest: &Path) -> Result<(), String> {
        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let mut writer =
            BufWriter::new(File::create(dest).map_err(|e| format!("tạo tệp DB xuất: {e}"))?);
        decrypt_file_to_writer(
            &self.backup_dir.join("messages.sqlite.enc"),
            &mut writer,
            &self.key,
            &format!("db:{}", self.manifest.uid),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::LocalFileRow;
    use tokio::sync::mpsc::unbounded_channel;

    struct TempDirGuard(PathBuf);
    impl Drop for TempDirGuard {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn make_temp_dir(tag: &str) -> TempDirGuard {
        let dir = std::env::temp_dir().join(format!(
            "zalo-rust-backup-test-{tag}-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();
        TempDirGuard(dir)
    }

    #[test]
    fn streaming_aead_roundtrip_handles_empty_multi_chunk_and_tamper() {
        let tmp = make_temp_dir("stream");
        let key = [0x37u8; 32];

        // 1) Empty payload
        let empty_enc = tmp.0.join("empty.enc");
        let mut r0 = std::io::Cursor::new(Vec::<u8>::new());
        encrypt_reader_to_file(&mut r0, &empty_enc, &key, "t0").unwrap();
        let mut out0 = Vec::new();
        decrypt_file_to_writer(&empty_enc, &mut out0, &key, "t0").unwrap();
        assert!(out0.is_empty());

        // 2) Multi-chunk (> 2.5 * CHUNK_SIZE)
        let big: Vec<u8> = (0..(CHUNK_SIZE * 2 + 12345))
            .map(|i| (i % 251) as u8)
            .collect();
        let big_enc = tmp.0.join("big.enc");
        let mut r1 = std::io::Cursor::new(big.clone());
        encrypt_reader_to_file(&mut r1, &big_enc, &key, "t1").unwrap();
        let mut out1 = Vec::new();
        decrypt_file_to_writer(&big_enc, &mut out1, &key, "t1").unwrap();
        assert_eq!(out1, big);

        // Wrong tag or wrong key must fail closed.
        let mut bad = Vec::new();
        assert!(decrypt_file_to_writer(&big_enc, &mut bad, &key, "wrong-tag").is_err());
        let bad_key = [0x99u8; 32];
        assert!(decrypt_file_to_writer(&big_enc, &mut bad, &bad_key, "t1").is_err());
    }

    #[test]
    fn encrypted_backup_and_viewer_archive_roundtrip_and_rotation() {
        let data = make_temp_dir("core");
        let dest = make_temp_dir("dest");
        let (tx, _rx) = unbounded_channel();
        let core = AppCore::new(data.0.clone(), tx).unwrap();

        let uid = "1234567890";
        core.db.switch_account(&data.0, uid).unwrap();
        {
            let mut guard = core.ctx.lock().unwrap();
            guard.uid = Some(uid.to_string());
        }

        // Seed conversation, message, and local photo file.
        {
            let conn = core.db.conn.lock().unwrap();
            conn.execute(
                "INSERT INTO conversations (id, name, conv_type, last_ts, last_text) VALUES (?1, ?2, 'user', 1700000100000, 'Ảnh đẹp')",
                rusqlite::params!["t_alice", "Alice Nguyễn"],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO messages (thread_id, direction, sender, text, msg_type, content, msg_id, ts)
                 VALUES (?1, 'in', 'Alice Nguyễn', 'Ảnh du lịch Đà Lạt', 'chat.photo', '{}', 'm101', 1700000100000)",
                rusqlite::params!["t_alice"],
            )
            .unwrap();
            let _ = conn.execute(
                "INSERT INTO messages_fts(messages_fts) VALUES('rebuild')",
                [],
            );
        }

        let photo_src = core.account_files_dir().join("t_alice").join("pic.jpg");
        fs::create_dir_all(photo_src.parent().unwrap()).unwrap();
        let photo_bytes = b"\xff\xd8\xff\xe0fake-jpeg-payload".to_vec();
        fs::write(&photo_src, &photo_bytes).unwrap();
        core.db.upsert_local_file(&LocalFileRow {
            file_key: "fk_pic".into(),
            thread_id: "t_alice".into(),
            msg_id: "m101".into(),
            kind: "photo".into(),
            file_name: "pic.jpg".into(),
            local_path: photo_src.to_string_lossy().to_string(),
            size_bytes: photo_bytes.len() as u64,
            downloaded_at: 1700000100000,
            last_accessed_at: 1700000100000,
            sha256: String::new(),
        });

        let rt = tokio::runtime::Runtime::new().unwrap();
        let cancel = Arc::new(AtomicBool::new(false));
        let report = rt
            .block_on(core.create_encrypted_backup(
                "Khuong NV".into(),
                dest.0.clone(),
                "MatKhauBackup123".into(),
                BackupOptions {
                    mode: BackupMode::Manual,
                    ..Default::default()
                },
                |_| {},
                cancel,
            ))
            .unwrap();

        assert_eq!(report.manifest.msg_count, 1);
        assert_eq!(report.manifest.media_count, 1);
        assert_eq!(report.manifest.mode, BackupMode::Manual);

        // Wrong password must fail closed.
        assert!(BackupArchive::open(&report.backup_dir, "WrongPass123").is_err());

        // Right password decrypts & reads messages + search + media.
        let temp_path = {
            let arc = BackupArchive::open(&report.backup_dir, "MatKhauBackup123").unwrap();
            let convs = arc.conversations();
            assert_eq!(convs.len(), 1);
            assert_eq!(convs[0].name, "Alice Nguyễn");

            let msgs = arc.messages("t_alice", Some("Da Lat"), 50, 0);
            assert_eq!(msgs.len(), 1);
            assert_eq!(msgs[0].msg_id, "m101");

            let entry = arc.find_media_entry("t_alice", "m101").unwrap();
            assert_eq!(arc.read_media_bytes(&entry.rel_path).unwrap(), photo_bytes);
            arc.temp_db_path.clone()
        };
        assert!(!temp_path.exists());

        // Rotation only deletes oldest `_daily`, never `_manual`.
        let d1 = dest.0.join(format!("ZaloRust_Backup_{uid}_20261201_020000_daily"));
        let d2 = dest.0.join(format!("ZaloRust_Backup_{uid}_20261202_020000_daily"));
        let d3 = dest.0.join(format!("ZaloRust_Backup_{uid}_20261203_020000_daily"));
        for d in [&d1, &d2, &d3] {
            fs::create_dir_all(d).unwrap();
        }
        let deleted = rotate_daily_backups(&dest.0, uid, 2);
        assert_eq!(deleted, 1);
        assert!(!d1.exists());
        assert!(d2.exists());
        assert!(d3.exists());
        assert!(report.backup_dir.exists());
    }

    #[test]
    fn scheduled_passphrase_wraps_with_master_and_zeroes_on_clear() {
        let tmp = make_temp_dir("sched-pass");
        let master = [0x55u8; 32];
        let uid = "88889999";
        vault::store_scheduled_backup_passphrase_with_master(
            &master,
            &tmp.0,
            uid,
            "SecretPass99",
        )
        .unwrap();
        let disk_raw =
            fs::read_to_string(tmp.0.join("accounts").join(uid).join("backup-key.enc")).unwrap();
        assert!(!disk_raw.contains("SecretPass99"));

        let loaded =
            vault::load_scheduled_backup_passphrase_with_master(&master, &tmp.0, uid).unwrap();
        assert_eq!(loaded.as_deref(), Some("SecretPass99"));

        let wrong_master = [0x11u8; 32];
        assert!(vault::load_scheduled_backup_passphrase_with_master(&wrong_master, &tmp.0, uid).is_err());

        vault::clear_scheduled_backup_passphrase(&tmp.0, uid);
        assert!(!vault::has_scheduled_backup_passphrase(&tmp.0, uid));
    }
}
