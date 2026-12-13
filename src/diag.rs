//! Lightweight runtime & crash diagnostic logger (`cc26_logs/diag_trace.log` & `last_crash.txt`).
//! Helps diagnose startup, OpenGL, hook, or simulation crashes on any user's PC.

use std::ffi::c_void;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;

static DIAG_LOCK: Mutex<()> = Mutex::new(());
static VEH_INSTALLED: AtomicBool = AtomicBool::new(false);
static LINE_COUNT: AtomicU64 = AtomicU64::new(0);

#[repr(C)]
struct ExceptionRecord {
    exception_code: u32,
    exception_flags: u32,
    exception_record: *mut ExceptionRecord,
    exception_address: *mut c_void,
    number_parameters: u32,
    exception_information: [usize; 15],
}

#[repr(C)]
struct ExceptionPointers {
    exception_record: *mut ExceptionRecord,
    context_record: *mut c_void,
}

#[link(name = "kernel32")]
extern "system" {
    fn AddVectoredExceptionHandler(
        first: u32,
        handler: unsafe extern "system" fn(*mut ExceptionPointers) -> i32,
    ) -> *mut c_void;
    fn GetCurrentThreadId() -> u32;
}

pub fn log_line(msg: &str) {
    let _g = DIAG_LOCK.lock();
    let dir = Path::new("cc26_logs");
    let _ = fs::create_dir_all(dir);
    let path = dir.join("diag_trace.log");
    let n = LINE_COUNT.fetch_add(1, Ordering::Relaxed);
    if n % 200 == 0 {
        if let Ok(meta) = fs::metadata(&path) {
            if meta.len() > 512 * 1024 {
                let _ = fs::rename(&path, dir.join("diag_trace.prev.log"));
            }
        }
    }
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&path) {
        let tid = unsafe { GetCurrentThreadId() };
        let _ = writeln!(f, "[#{} tid={}] {}", n, tid, msg);
        let _ = f.flush();
    }
}

unsafe extern "system" fn global_crash_veh(info: *mut ExceptionPointers) -> i32 {
    if info.is_null() {
        return 0;
    }
    let rec = (*info).exception_record;
    if rec.is_null() {
        return 0;
    }
    let code = (*rec).exception_code;
    if code == 0xC000_0005 || code == 0xC000_0094 || code == 0xC000_001D || code == 0xC000_00FD {
        let addr = (*rec).exception_address as usize;
        let base = crate::exe_base();
        let exe_rva = if base != 0 && addr >= base && addr < base + 0x0400_0000 {
            addr - base
        } else {
            0
        };
        let access_info = if code == 0xC000_0005 && (*rec).number_parameters >= 2 {
            format!(
                "op={} target=0x{:X}",
                (*rec).exception_information[0],
                (*rec).exception_information[1]
            )
        } else {
            String::new()
        };
        let snap = crate::sim::get_crash_context();
        let msg = format!(
            "CRASH code=0x{:08X} rip=0x{:X} exe_rva=0x{:X} {} {}",
            code, addr, exe_rva, access_info, snap
        );
        let dir = Path::new("cc26_logs");
        let _ = fs::create_dir_all(dir);
        let _ = fs::write(dir.join("last_crash.txt"), format!("{}\n", msg));
        log_line(&msg);
    }
    0 // EXCEPTION_CONTINUE_SEARCH
}

pub unsafe fn install_crash_handler() {
    if !VEH_INSTALLED.swap(true, Ordering::SeqCst) {
        let _ = AddVectoredExceptionHandler(1, global_crash_veh);
        log_line("Global crash VEH installed");
    }
}
