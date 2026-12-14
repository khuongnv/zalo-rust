//! Standalone CLI recovery & inspection tool for encrypted Zalo Rust backups.

use std::env;
use std::io::{self, Write};
use std::path::PathBuf;
use std::process;

use zalo_app::backup::BackupArchive;

fn print_usage() {
    eprintln!(
        "Zalo Rust Backup Tool (offline encrypted archive reader)\n\
         Usage:\n  \
           zalo-rust-backup-tool verify <backup_dir> [--passphrase-env VAR]\n  \
           zalo-rust-backup-tool list-threads <backup_dir> [--passphrase-env VAR]\n  \
           zalo-rust-backup-tool search <backup_dir> --thread <id> [--query <text>] [--limit N] [--passphrase-env VAR]\n  \
           zalo-rust-backup-tool export-media <backup_dir> --out <dir> [--thread <id>] [--passphrase-env VAR]\n  \
           zalo-rust-backup-tool decrypt-db <backup_dir> --out <file.sqlite> [--passphrase-env VAR]"
    );
}

fn read_passphrase(env_name: Option<&str>) -> Result<String, String> {
    if let Some(var) = env_name {
        return env::var(var)
            .map_err(|_| format!("Không tìm thấy biến môi trường {var}"));
    }
    if let Ok(p) = env::var("ZALO_BACKUP_PASSPHRASE") {
        if !p.is_empty() {
            return Ok(p);
        }
    }
    eprint!("Nhập mật khẩu gói backup: ");
    let _ = io::stderr().flush();
    let mut line = String::new();
    io::stdin()
        .read_line(&mut line)
        .map_err(|e| format!("Không đọc được mật khẩu: {e}"))?;
    Ok(line.trim_end_matches(['\r', '\n']).to_string())
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.len() < 2 {
        print_usage();
        process::exit(2);
    }

    let cmd = args[0].as_str();
    let backup_dir = PathBuf::from(&args[1]);
    let mut pass_env: Option<String> = None;
    let mut out_path: Option<PathBuf> = None;
    let mut thread_id: Option<String> = None;
    let mut query: Option<String> = None;
    let mut limit: usize = 100;

    let mut i = 2;
    while i < args.len() {
        match args[i].as_str() {
            "--passphrase-env" if i + 1 < args.len() => {
                pass_env = Some(args[i + 1].clone());
                i += 2;
            }
            "--out" if i + 1 < args.len() => {
                out_path = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--thread" if i + 1 < args.len() => {
                thread_id = Some(args[i + 1].clone());
                i += 2;
            }
            "--query" if i + 1 < args.len() => {
                query = Some(args[i + 1].clone());
                i += 2;
            }
            "--limit" if i + 1 < args.len() => {
                limit = args[i + 1].parse::<usize>().unwrap_or(100);
                i += 2;
            }
            other => {
                eprintln!("Tham số không hợp lệ: {other}");
                print_usage();
                process::exit(2);
            }
        }
    }

    let pass = match read_passphrase(pass_env.as_deref()) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("Lỗi: {e}");
            process::exit(1);
        }
    };

    let archive = match BackupArchive::open(&backup_dir, &pass) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("Không mở được gói backup: {e}");
            process::exit(1);
        }
    };

    match cmd {
        "verify" => {
            let m = archive.manifest();
            println!(
                "OK · Zalo Rust Backup v{} | uid={} ({}) | mode={:?} | created={} | convs={} | msgs={} | media={} ({} bytes)",
                m.version,
                m.uid,
                m.account_name,
                m.mode,
                m.created_at,
                m.conv_count,
                m.msg_count,
                m.media_count,
                m.media_bytes
            );
        }
        "list-threads" => {
            for c in archive.conversations() {
                println!("{}\t[{}]\t{} msgs\t{}", c.id, c.conv_type, c.msg_count, c.name);
            }
        }
        "search" => {
            let Some(tid) = thread_id.as_deref() else {
                eprintln!("Thiếu --thread <id>");
                process::exit(2);
            };
            for m in archive.messages(tid, query.as_deref(), limit, 0) {
                let who = if m.direction == "out" { "Bạn" } else { m.sender.as_str() };
                println!("[{}] {}: {}", m.ts, who, m.text);
            }
        }
        "export-media" => {
            let Some(out_dir) = out_path else {
                eprintln!("Thiếu --out <dir>");
                process::exit(2);
            };
            let mut exported = 0usize;
            for entry in archive.media_entries() {
                if let Some(ref tid) = thread_id {
                    if &entry.thread_id != tid {
                        continue;
                    }
                }
                let dst = out_dir.join(&entry.thread_id).join(&entry.file_name);
                if let Err(e) = archive.export_media_file(&entry.rel_path, &dst) {
                    eprintln!("Lỗi xuất {}: {e}", entry.rel_path);
                    process::exit(1);
                }
                exported += 1;
            }
            println!("Đã giải mã & xuất {exported} tệp media tới {}", out_dir.display());
        }
        "decrypt-db" => {
            let Some(out_file) = out_path else {
                eprintln!("Thiếu --out <file.sqlite>");
                process::exit(2);
            };
            if let Err(e) = archive.decrypt_sqlite_to(&out_file) {
                eprintln!("Lỗi giải mã DB: {e}");
                process::exit(1);
            }
            println!("Đã giải mã SQLite tới {}", out_file.display());
        }
        _ => {
            eprintln!("Lệnh không hỗ trợ: {cmd}");
            print_usage();
            process::exit(2);
        }
    }
}
