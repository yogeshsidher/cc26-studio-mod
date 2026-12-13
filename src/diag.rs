//! Lightweight diagnostic & crash logger for troubleshooting user PCs.
//! Writes to `cc26_logs/diag_trace.log` and `cc26_logs/last_crash.txt`.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

static LOG_LOCK: Mutex<()> = Mutex::new(());

fn ts() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn log_line(msg: &str) {
    let _g = LOG_LOCK.lock().ok();
    let dir = std::path::Path::new("cc26_logs");
    let _ = fs::create_dir_all(dir);
    if let Ok(mut f) = OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("diag_trace.log"))
    {
        let _ = writeln!(f, "[{}] {}", ts(), msg);
    }
}

pub fn reset_session_log() {
    let _g = LOG_LOCK.lock().ok();
    let dir = std::path::Path::new("cc26_logs");
    let _ = fs::create_dir_all(dir);
    if let Ok(mut f) = OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .open(dir.join("diag_trace.log"))
    {
        let _ = writeln!(f, "[{}] === CC26 Studio Diagnostic Session Start ===", ts());
    }
}
