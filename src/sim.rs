//! Multi-Year Future AI Simulation Engine ("Holiday / AI Sim Mode").
//!
//! Temporarily hands full control of the player's International and Domestic/IPL
//! teams to Cricket Captain's own native AI (contracts, auctions, squad & XI
//! selection, match simulation, coaching/physio, and season rollovers), then
//! restores player captaincy when the target year arrives or simulation stops.

use crate::logger;
use std::collections::HashMap;
use std::ffi::{c_char, c_void, CString};
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};

const IMAGE_BASE: usize = 0x14000_0000;

const VA_APP_STATE: usize = 0x14070_68B0;
const VA_MAIN_WND: usize = 0x14070_6B30;
const VA_UI_BASE_TAG: usize = 0x14070_67E4;
const VA_SCREEN_MGR_GLOB: usize = 0x1408A_FED8;

const VA_STR_HASH: usize = 0x14038_5F80;
const VA_UI_FIND_CTRL_NAME: usize = 0x1400C_0310;
const VA_UI_FIND_CTRL_HASH: usize = 0x1400C_03B0;
const VA_DISPATCH_ACTION: usize = 0x1403D_0370;

const VA_SHOW_OK_POPUP: usize = 0x1400C_0F40;
const VA_SHOW_YESNO_POPUP: usize = 0x1400C_1690;

// Native AI engine hooks & functions
const VA_AI_CONTRACTS: usize = 0x14026_3670;
const VA_AI_CONTRACTS_ENG: usize = 0x14025_F810;
const VA_AI_BID_ROUND: usize = 0x14025_FAA0;
const VA_IS_HUMAN_TEAM: usize = 0x14024_E080;
const VA_COACH_CHECK: usize = 0x14024_BCB0;
const VA_AI_COACH_TEAM: usize = 0x1402A_11A0;
const VA_AI_SKIP_NEXT_MATCH: usize = 0x14024_9DA0;
const VA_IS_MATCH_TODAY: usize = 0x14023_0CF0;
const VA_TEAM_AI_SELECT_XI: usize = 0x1402B_D110;
const VA_MAKE_XI_MODE: usize = 0x14034_6080;

// Screen advance handlers
const VA_HOME_CONTINUE: usize = 0x14013_DDE0;
const VA_HOME_CLOSE_NEW_SEASON: usize = 0x14013_DC60;
const VA_TEAM_SEL_SKIP_MATCH: usize = 0x1401A_8300;
const VA_MATCH_CONTINUE: usize = 0x14015_82A0;
const VA_MATCH_SUMMARY_CONTINUE: usize = 0x14016_5100;
const VA_TEST_SEL_AI_DONE: usize = 0x14017_E0D0;
const VA_TEST_SEL_CONTINUE: usize = 0x14017_D8D0;
const VA_TRANSFERS_FINISH_RENEW: usize = 0x1401B_1E20;
const VA_TRANSFERS_ADVANCE: usize = 0x1401B_40D0;
const VA_COACH_PHYSIO_CONTINUE: usize = 0x1400E_7050;
const VA_SEASON_END_CONTINUE: usize = 0x1401A_24D0;

type StrHashFn = unsafe extern "C" fn(*const c_char) -> u32;
type FindCtrlNameFn = unsafe extern "C" fn(usize, *const c_char) -> usize;
type FindCtrlHashFn = unsafe extern "C" fn(usize, u32) -> usize;
type DispatchActionFn = unsafe extern "C" fn(usize, *const u32, usize, usize);
type SdlGetTicksFn = unsafe extern "C" fn() -> u32;

type ShowOkPopupFn = unsafe extern "C" fn(usize, usize, usize, *const c_char, usize, usize, u8) -> usize;
type ShowYesNoPopupFn = unsafe extern "C" fn(usize, usize, usize, *const c_char, usize, i32, *const c_char, usize, u8) -> usize;

type AiContractsFn = unsafe extern "C" fn(usize, i32, usize, i32);
type AiContractsEngFn = unsafe extern "C" fn(usize, i32, i32, usize, usize, i32);
type AiBidRoundFn = unsafe extern "C" fn(usize, i32, usize, i32, u32);
type IsHumanTeamFn = unsafe extern "C" fn(usize, usize) -> u8;
type CoachCheckFn = unsafe extern "C" fn(usize) -> u8;
type AiCoachTeamFn = unsafe extern "C" fn(usize, usize);
type IsMatchTodayFn = unsafe extern "C" fn(usize, usize) -> i32;
type AiSelectXiFn = unsafe extern "C" fn(usize, usize, i32, i32, *mut u32, usize, usize, usize);
type MakeXiModeFn = unsafe extern "C" fn(*mut u32, u32) -> *mut u32;

type VoidWndFn = unsafe extern "C" fn(usize);
type SkipMatchFn = unsafe extern "C" fn(usize, i32);
type TransfersFinishRenewFn = unsafe extern "C" fn(usize, i32);

#[repr(C)]
struct MemoryBasicInfo {
    base_address: *mut c_void,
    allocation_base: *mut c_void,
    allocation_protect: u32,
    partition_id: u16,
    region_size: usize,
    state: u32,
    protect: u32,
    type_: u32,
}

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
    fn VirtualQuery(lpaddress: *const c_void, lpbuffer: *mut MemoryBasicInfo, dwlength: usize) -> usize;
    fn AddVectoredExceptionHandler(first: u32, handler: unsafe extern "system" fn(*mut ExceptionPointers) -> i32) -> *mut c_void;
}

const MEM_COMMIT: u32 = 0x1000;
const PAGE_NOACCESS: u32 = 0x01;
const PAGE_GUARD: u32 = 0x100;

#[inline]
unsafe fn is_readable(addr: usize, len: usize) -> bool {
    if addr < 0x10000 || len == 0 {
        return false;
    }
    let mut mbi = std::mem::zeroed::<MemoryBasicInfo>();
    if VirtualQuery(addr as *const c_void, &mut mbi, std::mem::size_of::<MemoryBasicInfo>()) == 0 {
        return false;
    }
    if mbi.state != MEM_COMMIT || (mbi.protect & (PAGE_NOACCESS | PAGE_GUARD)) != 0 {
        return false;
    }
    let region_end = (mbi.base_address as usize).saturating_add(mbi.region_size);
    addr.saturating_add(len) <= region_end
}

static TRAMP_AI_CONTRACTS: OnceLock<AiContractsFn> = OnceLock::new();
static TRAMP_AI_CONTRACTS_ENG: OnceLock<AiContractsEngFn> = OnceLock::new();
static TRAMP_AI_BID_ROUND: OnceLock<AiBidRoundFn> = OnceLock::new();
static TRAMP_IS_HUMAN_TEAM: OnceLock<IsHumanTeamFn> = OnceLock::new();
static TRAMP_COACH_CHECK: OnceLock<CoachCheckFn> = OnceLock::new();
static TRAMP_SHOW_YESNO_POPUP: OnceLock<ShowYesNoPopupFn> = OnceLock::new();
static TRAMP_SHOW_OK_POPUP: OnceLock<ShowOkPopupFn> = OnceLock::new();
static SDL_GET_TICKS_FN: OnceLock<Option<SdlGetTicksFn>> = OnceLock::new();
static VEH_INSTALLED: AtomicBool = AtomicBool::new(false);

pub static SIM_ACTIVE: AtomicBool = AtomicBool::new(false);
pub static SIM_AI_MY_TEAM: AtomicBool = AtomicBool::new(true);
pub static SIM_AUTO_TRAIN_DURING_SIM: AtomicBool = AtomicBool::new(true);
pub static SIM_HIDE_MENU_ON_START: AtomicBool = AtomicBool::new(true);

pub static SIM_YEARS_REQUESTED: AtomicI32 = AtomicI32::new(1);
pub static SIM_START_YEAR: AtomicI32 = AtomicI32::new(2026);
pub static SIM_TARGET_YEAR: AtomicI32 = AtomicI32::new(2027);
pub static SIM_SPEED_DELAY_FRAMES: AtomicU32 = AtomicU32::new(2);

static SIM_STEPS: AtomicU64 = AtomicU64::new(0);
static SIM_MATCHES_SKIPPED: AtomicU64 = AtomicU64::new(0);
static SIM_AI_XI_PICKED_WND: AtomicU64 = AtomicU64::new(0);
static SAVED_INTL_ACTIVE: AtomicI32 = AtomicI32::new(-1);
static LAST_BREADCRUMB_YEAR: AtomicI32 = AtomicI32::new(2026);
static LAST_BREADCRUMB_DAY: AtomicI32 = AtomicI32::new(0);
static LAST_BREADCRUMB_SCR: AtomicU32 = AtomicU32::new(0);
static LAST_BREADCRUMB_OP: AtomicU32 = AtomicU32::new(0);

#[derive(Clone, Default)]
pub struct SimSnapshot {
    pub active: bool,
    pub target_year: i32,
    pub current_year: i32,
    pub current_day: i32,
    pub date_str: String,
    pub screen_name: String,
    pub matches_skipped: u64,
    pub steps: u64,
    pub status: String,
}

#[derive(Default)]
struct SimRuntime {
    frame_tick: u64,
    next_action_frame: u64,
    last_progress_frame: u64,
    null_career_frames: u32,
    last_day: i32,
    last_year: i32,
    last_screen_hash: u32,
    last_popup_action: String,
    last_error_squad_seen: bool,
    last_season_auto_trained: i32,
    last_coach_day: i32,
    status: String,
    screen_hashes: HashMap<u32, &'static str>,
}

static SIM_RT: Mutex<Option<SimRuntime>> = Mutex::new(None);

unsafe extern "system" fn crash_veh_handler(info: *mut ExceptionPointers) -> i32 {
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
        let rva = if base != 0 && addr >= base && addr < base + 0x0200_0000 {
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
        let log_dir = std::path::Path::new("cc26_logs");
        let _ = std::fs::create_dir_all(log_dir);
        let msg = format!(
            "code=0x{:08X} rip=0x{:X} exe_rva=0x{:X} {} sim_active={} op={} scr=0x{:08X} year={} day={}\n",
            code,
            addr,
            rva,
            access_info,
            SIM_ACTIVE.load(Ordering::Relaxed),
            LAST_BREADCRUMB_OP.load(Ordering::Relaxed),
            LAST_BREADCRUMB_SCR.load(Ordering::Relaxed),
            LAST_BREADCRUMB_YEAR.load(Ordering::Relaxed),
            LAST_BREADCRUMB_DAY.load(Ordering::Relaxed),
        );
        let _ = std::fs::write(log_dir.join("last_crash.txt"), &msg);
        crate::diag::log_line(&format!("CRASH: {}", msg.trim()));
    }
    0
}

fn init_hashes(map: &mut HashMap<u32, &'static str>, base: usize) {
    if !map.is_empty() || base == 0 {
        return;
    }
    let names = [
        "doNewGame",
        "doInternetGame",
        "doMainScreen",
        "doClubInfo",
        "doTransfers",
        "doCoachAndPhysio",
        "doTeamSelection",
        "doMatchSummary",
        "doDomesticComps",
        "doPlayerAverages",
        "doWorldRatings",
        "doFixturesResults",
        "doSeasonEnd",
        "doPlayerProfile",
        "doTossScreen",
        "doMatchScreen",
        "doMatchAnalysis",
        "doInternationalComps",
        "doWorldCup",
    ];
    unsafe {
        let hash_fn: StrHashFn = std::mem::transmute(base + (VA_STR_HASH - IMAGE_BASE));
        for &n in &names {
            if let Ok(cs) = CString::new(n) {
                map.insert(hash_fn(cs.as_ptr()), n);
            }
        }
    }
}

pub unsafe fn install_hooks(
    exe_base: usize,
    install_fn: unsafe fn(usize, *const (), &OnceLock<AiContractsFn>),
    install_eng: unsafe fn(usize, *const (), &OnceLock<AiContractsEngFn>),
    install_bid: unsafe fn(usize, *const (), &OnceLock<AiBidRoundFn>),
    install_human: unsafe fn(usize, *const (), &OnceLock<IsHumanTeamFn>),
    install_coach: unsafe fn(usize, *const (), &OnceLock<CoachCheckFn>),
    install_yn: unsafe fn(usize, *const (), &OnceLock<ShowYesNoPopupFn>),
    install_ok: unsafe fn(usize, *const (), &OnceLock<ShowOkPopupFn>),
) {
    if !VEH_INSTALLED.swap(true, Ordering::SeqCst) {
        let _ = AddVectoredExceptionHandler(1, crash_veh_handler);
    }
    install_fn(exe_base + (VA_AI_CONTRACTS - IMAGE_BASE), hk_ai_contracts as *const (), &TRAMP_AI_CONTRACTS);
    install_eng(exe_base + (VA_AI_CONTRACTS_ENG - IMAGE_BASE), hk_ai_contracts_eng as *const (), &TRAMP_AI_CONTRACTS_ENG);
    install_bid(exe_base + (VA_AI_BID_ROUND - IMAGE_BASE), hk_ai_bid_round as *const (), &TRAMP_AI_BID_ROUND);
    install_human(exe_base + (VA_IS_HUMAN_TEAM - IMAGE_BASE), hk_is_human_team as *const (), &TRAMP_IS_HUMAN_TEAM);
    install_coach(exe_base + (VA_COACH_CHECK - IMAGE_BASE), hk_coach_check as *const (), &TRAMP_COACH_CHECK);
    install_yn(exe_base + (VA_SHOW_YESNO_POPUP - IMAGE_BASE), hk_show_yesno_popup as *const (), &TRAMP_SHOW_YESNO_POPUP);
    install_ok(exe_base + (VA_SHOW_OK_POPUP - IMAGE_BASE), hk_show_ok_popup as *const (), &TRAMP_SHOW_OK_POPUP);
}

#[inline]
pub fn is_ai_taking_over_my_team() -> bool {
    SIM_ACTIVE.load(Ordering::Relaxed) && SIM_AI_MY_TEAM.load(Ordering::Relaxed)
}

unsafe fn sdl_get_ticks() -> u32 {
    let opt = SDL_GET_TICKS_FN.get_or_init(|| {
        let h = windows_sys::Win32::System::LibraryLoader::GetModuleHandleA(
            b"SDL2_orig.dll\0".as_ptr(),
        );
        if h.is_null() {
            return None;
        }
        let p = windows_sys::Win32::System::LibraryLoader::GetProcAddress(
            h,
            b"SDL_GetTicks\0".as_ptr(),
        );
        p.map(|f| std::mem::transmute::<_, SdlGetTicksFn>(f))
    });
    if let Some(f) = opt {
        f()
    } else {
        5000
    }
}

unsafe fn read_fstring_tag(fstr_ptr: usize) -> String {
    if !is_readable(fstr_ptr, 0x50) {
        return String::new();
    }
    let heap = *((fstr_ptr + 0x48) as *const *const c_char);
    let ptr = if (heap as usize) >= 0x10000 {
        heap as usize
    } else {
        fstr_ptr + 0x08
    };
    if !is_readable(ptr, 16) {
        return String::new();
    }
    let mut bytes = Vec::with_capacity(64);
    for i in 0..64 {
        let b = *((ptr + i) as *const u8);
        if b == 0 {
            break;
        }
        bytes.push(b);
    }
    String::from_utf8_lossy(&bytes).to_string()
}

unsafe extern "C" fn hk_ai_contracts(db: usize, mode: i32, mut human_team: usize, comp: i32) {
    if is_ai_taking_over_my_team() {
        human_team = 0;
    }
    if let Some(orig) = TRAMP_AI_CONTRACTS.get() {
        orig(db, mode, human_team, comp);
    }
}

unsafe extern "C" fn hk_ai_contracts_eng(
    db: usize,
    mode: i32,
    p3: i32,
    mut human_team: usize,
    p5: usize,
    p6: i32,
) {
    if is_ai_taking_over_my_team() {
        human_team = 0;
    }
    if let Some(orig) = TRAMP_AI_CONTRACTS_ENG.get() {
        orig(db, mode, p3, human_team, p5, p6);
    }
}

unsafe extern "C" fn hk_ai_bid_round(
    db: usize,
    round: i32,
    mut human_team: usize,
    flag: i32,
    comp: u32,
) {
    if is_ai_taking_over_my_team() {
        human_team = 0;
    }
    if let Some(orig) = TRAMP_AI_BID_ROUND.get() {
        orig(db, round, human_team, flag, comp);
    }
}

unsafe extern "C" fn hk_is_human_team(cgame: usize, team: usize) -> u8 {
    if is_ai_taking_over_my_team() {
        return 0;
    }
    if let Some(orig) = TRAMP_IS_HUMAN_TEAM.get() {
        orig(cgame, team)
    } else {
        0
    }
}

unsafe extern "C" fn hk_coach_check(cgame: usize) -> u8 {
    if is_ai_taking_over_my_team() {
        let base = crate::exe_base();
        if base != 0 && is_readable(cgame, 0x390) {
            let day = if is_readable(*((cgame + 0x378) as *const usize), 0x10) {
                *((*((cgame + 0x378) as *const usize) + 0x08) as *const i32)
            } else {
                -1
            };
            let run_now = SIM_RT
                .lock()
                .ok()
                .and_then(|mut g| {
                    g.as_mut().map(|rt| {
                        if rt.last_coach_day != day {
                            rt.last_coach_day = day;
                            true
                        } else {
                            false
                        }
                    })
                })
                .unwrap_or(false);
            if run_now {
                let team = *((cgame + 0x50) as *const usize);
                if is_readable(team, 0x2F0) {
                    if SIM_AUTO_TRAIN_DURING_SIM.load(Ordering::Relaxed) {
                        let style = crate::MOD_TRAINING_STYLE.load(Ordering::Relaxed);
                        let _ = crate::apply_auto_training(team, style);
                    } else {
                        let app_state = *((base + (VA_APP_STATE - IMAGE_BASE)) as *const usize);
                        let venue = if is_readable(app_state, 0x6A0) {
                            let s2 = *((app_state + 0x698) as *const usize);
                            if is_readable(s2, 0x39D0) {
                                *((s2 + 0x39C8) as *const usize)
                            } else {
                                0
                            }
                        } else {
                            0
                        };
                        let ai_coach: AiCoachTeamFn = std::mem::transmute(base + (VA_AI_COACH_TEAM - IMAGE_BASE));
                        ai_coach(team, venue);
                    }
                }
            }
        }
        return 0;
    }
    if let Some(orig) = TRAMP_COACH_CHECK.get() {
        orig(cgame)
    } else {
        0
    }
}

unsafe extern "C" fn hk_show_yesno_popup(
    wnd: usize,
    title: usize,
    body: usize,
    p4: *const c_char,
    action_fstr: usize,
    p6: i32,
    p7: *const c_char,
    p8: usize,
    p9: u8,
) -> usize {
    if SIM_ACTIVE.load(Ordering::Relaxed) {
        let tag = read_fstring_tag(action_fstr);
        if let Ok(mut g) = SIM_RT.lock() {
            let rt = g.get_or_insert_with(SimRuntime::default);
            rt.last_popup_action = tag;
        }
    }
    if let Some(orig) = TRAMP_SHOW_YESNO_POPUP.get() {
        orig(wnd, title, body, p4, action_fstr, p6, p7, p8, p9)
    } else {
        0
    }
}

unsafe extern "C" fn hk_show_ok_popup(
    wnd: usize,
    title: usize,
    body: usize,
    p4: *const c_char,
    action_fstr: usize,
    p6: usize,
    p7: u8,
) -> usize {
    if SIM_ACTIVE.load(Ordering::Relaxed) {
        let tag = read_fstring_tag(action_fstr);
        if let Ok(mut g) = SIM_RT.lock() {
            let rt = g.get_or_insert_with(SimRuntime::default);
            if tag == "errorSquadSelection" {
                rt.last_error_squad_seen = true;
            }
            rt.last_popup_action = tag;
        }
    }
    if let Some(orig) = TRAMP_SHOW_OK_POPUP.get() {
        orig(wnd, title, body, p4, action_fstr, p6, p7)
    } else {
        0
    }
}

unsafe fn str_hash(base: usize, s: &str) -> u32 {
    if base == 0 {
        return 0;
    }
    let Ok(cs) = CString::new(s) else { return 0; };
    let f: StrHashFn = std::mem::transmute(base + (VA_STR_HASH - IMAGE_BASE));
    f(cs.as_ptr())
}

unsafe fn dispatch_target_action(base: usize, target: usize, action: &str) -> bool {
    if base == 0 || !is_readable(target, 0x10) {
        return false;
    }
    let h = str_hash(base, action);
    if h == 0 {
        return false;
    }
    let act = [h, 0u32];
    let f: DispatchActionFn = std::mem::transmute(base + (VA_DISPATCH_ACTION - IMAGE_BASE));
    f(target, act.as_ptr(), 0, 0);
    true
}

unsafe fn get_cgame_and_sched(base: usize) -> (usize, usize, i32, i32) {
    let slot = base + (VA_APP_STATE - IMAGE_BASE);
    if !is_readable(slot, 8) {
        return (0, 0, 2026, 1);
    }
    let app_state = *(slot as *const usize);
    if !is_readable(app_state, 0x6A0) {
        return (0, 0, 2026, 1);
    }
    let cgame = *((app_state + 0x688) as *const usize);
    if !is_readable(cgame, 0x388) {
        return (0, 0, 2026, 1);
    }
    let sched = *((cgame + 0x378) as *const usize);
    if !is_readable(sched, 0x18) {
        return (cgame, 0, 2026, 1);
    }
    let year = *((sched + 0x0C) as *const i32);
    let day = *((sched + 0x08) as *const i32);
    (cgame, sched, if year > 1900 { year } else { 2026 }, day.max(0))
}

unsafe fn get_top_wnd(base: usize) -> usize {
    let slot = base + (VA_MAIN_WND - IMAGE_BASE);
    if !is_readable(slot, 8) {
        return 0;
    }
    let main_wnd = *(slot as *const usize);
    if !is_readable(main_wnd, 0x388) {
        return 0;
    }
    let count = *((main_wnd + 0x374) as *const i32);
    if count <= 0 || count > 64 {
        return 0;
    }
    let slot_addr = main_wnd + 0x378 + ((count - 1) as usize) * 8;
    if !is_readable(slot_addr, 8) {
        return 0;
    }
    let top = *(slot_addr as *const usize);
    if is_readable(top, 0xB0) {
        top
    } else {
        0
    }
}

unsafe fn find_active_popup_ctrl(base: usize, top_wnd: usize) -> Option<(usize, &'static str)> {
    if base == 0 || !is_readable(top_wnd, 0xB0) {
        return None;
    }
    let tag_slot = base + (VA_UI_BASE_TAG - IMAGE_BASE);
    if !is_readable(tag_slot, 4) {
        return None;
    }
    let ui_base_tag = *(tag_slot as *const u32);
    let find_hash: FindCtrlHashFn = std::mem::transmute(base + (VA_UI_FIND_CTRL_HASH - IMAGE_BASE));
    let base_menu = find_hash(top_wnd, ui_base_tag);
    if !is_readable(base_menu, 0xD70) {
        return None;
    }

    let glob_slot = base + (VA_SCREEN_MGR_GLOB - IMAGE_BASE);
    let glob = if is_readable(glob_slot, 8) {
        *(glob_slot as *const usize)
    } else {
        0
    };

    let mut ctrl: usize = 0;
    if is_readable(glob, 0xD70) {
        let g_cnt = *((glob + 0xD54) as *const i32);
        let g_arr = *((glob + 0xD68) as *const usize);
        let base_tag = *((base_menu + 200) as *const u32);
        if g_cnt > 0 && g_cnt < 128 && is_readable(g_arr, (g_cnt as usize) * 8) {
            for idx in (0..g_cnt).rev() {
                let c = *((g_arr + (idx as usize) * 8) as *const usize);
                if is_readable(c, 0xD0) && *((c + 200) as *const u32) != base_tag {
                    ctrl = c;
                    break;
                }
            }
        }
    }
    if ctrl == 0 {
        let b_cnt = *((base_menu + 0xD54) as *const i32);
        let b_arr = *((base_menu + 0xD68) as *const usize);
        if b_cnt > 0 && b_cnt < 128 && is_readable(b_arr, (b_cnt as usize) * 8) {
            let candidate = *((b_arr + ((b_cnt - 1) as usize) * 8) as *const usize);
            if is_readable(candidate, 0xD0) {
                ctrl = candidate;
            }
        }
    }
    if !is_readable(ctrl, 0xD0) {
        return None;
    }
    let tag = *((ctrl + 200) as *const u32);
    if tag == str_hash(base, "Popup") {
        Some((ctrl, "Popup"))
    } else if tag == str_hash(base, "PleaseWaitPopup") {
        Some((ctrl, "PleaseWaitPopup"))
    } else {
        None
    }
}

pub unsafe fn start_simulation(years: i32) -> Result<String, String> {
    let base = crate::exe_base();
    let (cgame, sched, cur_year, cur_day) = get_cgame_and_sched(base);
    if cgame == 0 || sched == 0 {
        return Err("Load a career save first before starting AI Simulation!".to_string());
    }
    let yrs = years.clamp(1, 50);
    let target = cur_year + yrs;
    SIM_YEARS_REQUESTED.store(yrs, Ordering::Relaxed);
    SIM_START_YEAR.store(cur_year, Ordering::Relaxed);
    SIM_TARGET_YEAR.store(target, Ordering::Relaxed);
    SIM_STEPS.store(0, Ordering::Relaxed);
    SIM_MATCHES_SKIPPED.store(0, Ordering::Relaxed);
    SIM_AI_XI_PICKED_WND.store(0, Ordering::Relaxed);

    if is_readable(cgame, 0x1E0) {
        let cur_intl = *((cgame + 0x114) as *const i32);
        SAVED_INTL_ACTIVE.store(cur_intl, Ordering::Relaxed);
        if SIM_AI_MY_TEAM.load(Ordering::Relaxed) {
            // Temporarily hand International captaincy to the game's AI so squad selection
            // and international tournaments run fully automatically without stopping.
            *((cgame + 0x114) as *mut i32) = 0;
        }
    }

    if let Ok(mut g) = SIM_RT.lock() {
        let mut rt = g.take().unwrap_or_default();
        init_hashes(&mut rt.screen_hashes, base);
        rt.next_action_frame = rt.frame_tick + 3;
        rt.last_progress_frame = rt.frame_tick;
        rt.null_career_frames = 0;
        rt.last_day = cur_day;
        rt.last_year = cur_year;
        rt.last_screen_hash = 0;
        rt.last_popup_action.clear();
        rt.last_error_squad_seen = false;
        rt.last_coach_day = -1;
        rt.status = format!("AI controlling your teams -> target {} (+{} yr)", target, yrs);
        *g = Some(rt);
    }

    SIM_ACTIVE.store(true, Ordering::SeqCst);
    Ok(format!("AI Future Sim started: {} -> {} (+{} yrs)", cur_year, target, yrs))
}

pub fn stop_simulation(reason: &str) {
    SIM_ACTIVE.store(false, Ordering::SeqCst);
    let saved_intl = SAVED_INTL_ACTIVE.swap(-1, Ordering::Relaxed);
    if saved_intl >= 0 {
        unsafe {
            let base = crate::exe_base();
            let (cgame, _, _, _) = get_cgame_and_sched(base);
            if is_readable(cgame, 0x118) {
                *((cgame + 0x114) as *mut i32) = saved_intl;
            }
        }
    }
    if let Ok(mut g) = SIM_RT.lock() {
        let rt = g.get_or_insert_with(SimRuntime::default);
        rt.status = reason.to_string();
    }
}

pub unsafe fn get_snapshot() -> SimSnapshot {
    let base = crate::exe_base();
    let (_cgame, _sched, cur_year, cur_day) = get_cgame_and_sched(base);
    let (cy, cm, cd) = logger::day_to_date_parts(cur_year, cur_day.max(1));
    let date_str = format!("{:04}-{:02}-{:02} (Day {})", cy, cm, cd, cur_day);

    let top_wnd = get_top_wnd(base);
    let s_hash = if top_wnd != 0 {
        *((top_wnd + 0x5C) as *const u32)
    } else {
        0
    };

    let (scr_name, status) = if let Ok(mut g) = SIM_RT.lock() {
        let rt = g.get_or_insert_with(SimRuntime::default);
        init_hashes(&mut rt.screen_hashes, base);
        let nm = if top_wnd == 0 {
            "None".to_string()
        } else if let Some(&s) = rt.screen_hashes.get(&s_hash) {
            s.to_string()
        } else {
            format!("0x{:08X}", s_hash)
        };
        let st = if rt.status.is_empty() {
            if _cgame != 0 {
                format!("Ready on Season {} ({})", cur_year, nm)
            } else {
                "Waiting for a career save to load...".to_string()
            }
        } else {
            rt.status.clone()
        };
        (nm, st)
    } else {
        ("Unknown".to_string(), String::new())
    };

    SimSnapshot {
        active: SIM_ACTIVE.load(Ordering::Relaxed),
        target_year: SIM_TARGET_YEAR.load(Ordering::Relaxed),
        current_year: cur_year,
        current_day: cur_day,
        date_str,
        screen_name: scr_name,
        matches_skipped: SIM_MATCHES_SKIPPED.load(Ordering::Relaxed),
        steps: SIM_STEPS.load(Ordering::Relaxed),
        status,
    }
}

unsafe fn auto_train_all_my_teams_once(cgame: usize, cur_year: i32) {
    if !SIM_AUTO_TRAIN_DURING_SIM.load(Ordering::Relaxed) || !is_readable(cgame, 0x68) {
        return;
    }
    let already_done = SIM_RT
        .lock()
        .ok()
        .and_then(|g| g.as_ref().map(|rt| rt.last_season_auto_trained == cur_year))
        .unwrap_or(false);
    if already_done {
        return;
    }
    let style = crate::MOD_TRAINING_STYLE.load(Ordering::Relaxed);
    for off in [0x58usize, 0x60usize] {
        let team = *((cgame + off) as *const usize);
        if is_readable(team, 0x40) {
            let _ = crate::apply_auto_training(team, style);
        }
    }
    if let Ok(mut g) = SIM_RT.lock() {
        if let Some(rt) = g.as_mut() {
            rt.last_season_auto_trained = cur_year;
        }
    }
}

pub unsafe fn tick_ai_sim() {
    if !SIM_ACTIVE.load(Ordering::Relaxed) {
        return;
    }
    let base = crate::exe_base();
    if base == 0 {
        return;
    }
    let (cgame, sched, cur_year, cur_day) = get_cgame_and_sched(base);
    if cgame == 0 || sched == 0 {
        let stop_now = if let Ok(mut g) = SIM_RT.lock() {
            let rt = g.get_or_insert_with(SimRuntime::default);
            rt.null_career_frames = rt.null_career_frames.saturating_add(1);
            rt.null_career_frames > 180
        } else {
            false
        };
        if stop_now {
            stop_simulation("Paused: Career was closed");
        }
        return;
    }

    // Keep human Intl takeover flag off while AI controls all teams
    if SIM_AI_MY_TEAM.load(Ordering::Relaxed) && is_readable(cgame, 0x1E0) {
        *((cgame + 0x114) as *mut i32) = 0;
        *((cgame + 0x1D8) as *mut i32) = 0;
    }

    let top_wnd = get_top_wnd(base);
    if top_wnd == 0 {
        return;
    }
    let scr_hash = *((top_wnd + 0x5C) as *const u32);
    let action_target = *((top_wnd + 0x90) as *const usize);
    let inline_popup = *((top_wnd + 0xA8) as *const usize);

    LAST_BREADCRUMB_YEAR.store(cur_year, Ordering::Relaxed);
    LAST_BREADCRUMB_DAY.store(cur_day, Ordering::Relaxed);
    LAST_BREADCRUMB_SCR.store(scr_hash, Ordering::Relaxed);

    let (tick_now, due, popup_action_tag, _err_sq, scr_label) = {
        let mut g = SIM_RT.lock().unwrap();
        let rt = g.get_or_insert_with(SimRuntime::default);
        rt.null_career_frames = 0;
        init_hashes(&mut rt.screen_hashes, base);
        rt.frame_tick = rt.frame_tick.wrapping_add(1);

        if cur_day != rt.last_day || cur_year != rt.last_year || scr_hash != rt.last_screen_hash {
            rt.last_day = cur_day;
            rt.last_year = cur_year;
            rt.last_screen_hash = scr_hash;
            rt.last_progress_frame = rt.frame_tick;
            if scr_hash != str_hash(base, "doPlayerAverages") {
                rt.last_error_squad_seen = false;
            }
        }

        let lbl = rt
            .screen_hashes
            .get(&scr_hash)
            .copied()
            .unwrap_or("UnknownScreen")
            .to_string();

        let stalled = rt.frame_tick.saturating_sub(rt.last_progress_frame);
        if stalled > 2400 {
            let msg = format!(
                "Paused by watchdog on {} ({} Day {}, popup='{}')",
                lbl, cur_year, cur_day, rt.last_popup_action
            );
            drop(g);
            stop_simulation(&msg);
            return;
        }

        let due = rt.frame_tick >= rt.next_action_frame;
        (rt.frame_tick, due, rt.last_popup_action.clone(), rt.last_error_squad_seen, lbl)
    };

    // Always yield if inline doPleaseWait modal is running
    if is_readable(inline_popup, 0x60) {
        let pop_hash = *((inline_popup + 0x5C) as *const u32);
        if pop_hash == str_hash(base, "doPleaseWait") {
            if let Ok(mut g) = SIM_RT.lock() {
                if let Some(rt) = g.as_mut() {
                    rt.last_progress_frame = tick_now;
                    rt.status = format!("Simulating {} Day {} ({})", cur_year, cur_day, scr_label);
                }
            }
            return;
        }
    }

    if !due {
        return;
    }

    let delay = SIM_SPEED_DELAY_FRAMES.load(Ordering::Relaxed).clamp(1, 20) as u64;

    // 1. Handle active Popup / PleaseWaitPopup cleanly
    if let Some((pop_ctrl, pop_kind)) = find_active_popup_ctrl(base, top_wnd) {
        if pop_kind == "PleaseWaitPopup" {
            if let Ok(mut g) = SIM_RT.lock() {
                if let Some(rt) = g.as_mut() {
                    rt.last_progress_frame = tick_now;
                    rt.next_action_frame = tick_now + 2;
                    rt.status = format!("Processing {} Day {}...", cur_year, cur_day);
                }
            }
            return;
        }
        LAST_BREADCRUMB_OP.store(1, Ordering::Relaxed);
        let decline_left = popup_action_tag == "changeTestTeam"
            || popup_action_tag == "resignPopup"
            || popup_action_tag == "confirmResignCurrentTeam"
            || popup_action_tag == "offSeasonCoaching";
        let btn_action = if decline_left {
            "actionSelectLeft"
        } else {
            "actionSelectRight"
        };
        let _ = dispatch_target_action(base, pop_ctrl, btn_action);
        if let Ok(mut g) = SIM_RT.lock() {
            if let Some(rt) = g.as_mut() {
                rt.last_progress_frame = tick_now;
                rt.last_popup_action.clear();
                rt.next_action_frame = tick_now + delay + 4;
                rt.status = format!(
                    "Handled popup ({}) on {} Day {}",
                    if popup_action_tag.is_empty() { "Dialog" } else { &popup_action_tag },
                    cur_year,
                    cur_day
                );
            }
        }
        SIM_STEPS.fetch_add(1, Ordering::Relaxed);
        return;
    }

    // 2. Stop check on doMainScreen when target season reached
    let h_main = str_hash(base, "doMainScreen");
    let target_year = SIM_TARGET_YEAR.load(Ordering::Relaxed);
    if scr_hash == h_main && cur_year >= target_year && is_readable(top_wnd, 0xE8) && *((top_wnd + 0xE4) as *const i32) == 0 {
        if crate::MOD_LOGGER_ENABLED.load(Ordering::Relaxed) {
            let _ = logger::scan_and_log_all(crate::MOD_LOGGER_MY_ONLY.load(Ordering::Relaxed));
        }
        stop_simulation(&format!("Completed! Reached Season {} (Day {})", cur_year, cur_day));
        return;
    }

    // 3. Native Game-AI Engine Step
    let step_wait = if scr_hash == h_main {
        if is_readable(top_wnd, 0xE8) && *((top_wnd + 0xE4) as *const i32) != 0 {
            LAST_BREADCRUMB_OP.store(2, Ordering::Relaxed);
            let close_ns: VoidWndFn = std::mem::transmute(base + (VA_HOME_CLOSE_NEW_SEASON - IMAGE_BASE));
            close_ns(top_wnd);
            auto_train_all_my_teams_once(cgame, cur_year);
        } else {
            auto_train_all_my_teams_once(cgame, cur_year);
            let mode = *((cgame + 0x24) as *const i32);
            let next_m = if is_readable(cgame, 0xF8) {
                *((cgame + 0xF0) as *const usize)
            } else {
                0
            };
            let is_today_fn: IsMatchTodayFn = std::mem::transmute(base + (VA_IS_MATCH_TODAY - IMAGE_BASE));
            let is_match_day = SIM_AI_MY_TEAM.load(Ordering::Relaxed)
                && (mode == 1 || mode == 6)
                && is_readable(next_m, 0x70)
                && is_today_fn(sched, next_m) != 0;

            if is_match_day {
                // Let Cricket Captain's own native AI engine pick both teams' XIs & simulate
                // the match directly without stopping on TeamSelection / MatchScreen UI!
                LAST_BREADCRUMB_OP.store(20, Ordering::Relaxed);
                let skip_engine: VoidWndFn = std::mem::transmute(base + (VA_AI_SKIP_NEXT_MATCH - IMAGE_BASE));
                skip_engine(cgame);
                SIM_MATCHES_SKIPPED.fetch_add(1, Ordering::Relaxed);
                if crate::MOD_LOGGER_ENABLED.load(Ordering::Relaxed) {
                    let _ = logger::scan_and_log_all(crate::MOD_LOGGER_MY_ONLY.load(Ordering::Relaxed));
                }
            } else {
                LAST_BREADCRUMB_OP.store(3, Ordering::Relaxed);
                let home_cont: VoidWndFn = std::mem::transmute(base + (VA_HOME_CONTINUE - IMAGE_BASE));
                home_cont(top_wnd);
            }
        }
        delay.max(1)
    } else if scr_hash == str_hash(base, "doPlayerAverages") {
        // If user started Sim while stuck on Test/Tour Squad Selection ("too many players"),
        // use the game's own AI squad auto-picker (FUN_14017e0d0) to fix size & return Home!
        let sel_team = if is_readable(top_wnd, 0x3C0) {
            *((top_wnd + 0x3A0) as *const usize)
        } else {
            0
        };
        let req_count = if is_readable(top_wnd, 0x3C0) {
            *((top_wnd + 0x3B8) as *const i32)
        } else {
            0
        };
        if is_readable(sel_team, 0x40) && req_count > 0 {
            if SIM_AI_MY_TEAM.load(Ordering::Relaxed) {
                LAST_BREADCRUMB_OP.store(21, Ordering::Relaxed);
                let ai_pick_exit: VoidWndFn = std::mem::transmute(base + (VA_TEST_SEL_AI_DONE - IMAGE_BASE));
                ai_pick_exit(top_wnd);
            } else {
                LAST_BREADCRUMB_OP.store(14, Ordering::Relaxed);
                let cont: VoidWndFn = std::mem::transmute(base + (VA_TEST_SEL_CONTINUE - IMAGE_BASE));
                cont(top_wnd);
            }
        } else {
            LAST_BREADCRUMB_OP.store(14, Ordering::Relaxed);
            if !dispatch_target_action(base, action_target, "actionBackToHome") {
                let _ = dispatch_target_action(base, action_target, "actionGoToHome");
            }
        }
        delay + 5
    } else if scr_hash == str_hash(base, "doTeamSelection") {
        if SIM_AI_MY_TEAM.load(Ordering::Relaxed)
            && SIM_AI_XI_PICKED_WND.load(Ordering::Relaxed) != top_wnd as u64
            && is_readable(top_wnd, 0x270)
        {
            LAST_BREADCRUMB_OP.store(4, Ordering::Relaxed);
            let team = *((top_wnd + 0x248) as *const usize);
            let match_info = *((top_wnd + 0x268) as *const usize);
            if is_readable(team, 0x40) && is_readable(match_info, 0x70) {
                let squad_n = *((team + 0x30) as *const i32);
                if squad_n >= 11 {
                    let mut mode_buf = [0u32; 4];
                    let make_mode: MakeXiModeFn = std::mem::transmute(base + (VA_MAKE_XI_MODE - IMAGE_BASE));
                    make_mode(mode_buf.as_mut_ptr(), 3);
                    let sel_xi: AiSelectXiFn = std::mem::transmute(base + (VA_TEAM_AI_SELECT_XI - IMAGE_BASE));
                    sel_xi(team, match_info + 0x68, 11, 0, mode_buf.as_mut_ptr(), 0, 0, 0);
                }
            }
            SIM_AI_XI_PICKED_WND.store(top_wnd as u64, Ordering::Relaxed);
        }
        LAST_BREADCRUMB_OP.store(5, Ordering::Relaxed);
        let skip_fn: SkipMatchFn = std::mem::transmute(base + (VA_TEAM_SEL_SKIP_MATCH - IMAGE_BASE));
        skip_fn(top_wnd, 1);
        SIM_MATCHES_SKIPPED.fetch_add(1, Ordering::Relaxed);
        delay + 4
    } else if scr_hash == str_hash(base, "doMatchScreen") {
        LAST_BREADCRUMB_OP.store(6, Ordering::Relaxed);
        if is_readable(top_wnd, 0x868) {
            *((top_wnd + 0x864) as *mut i32) = 0;
        }
        let cont: VoidWndFn = std::mem::transmute(base + (VA_MATCH_CONTINUE - IMAGE_BASE));
        cont(top_wnd);
        delay + 4
    } else if scr_hash == str_hash(base, "doTossScreen") {
        LAST_BREADCRUMB_OP.store(7, Ordering::Relaxed);
        let find_name: FindCtrlNameFn = std::mem::transmute(base + (VA_UI_FIND_CTRL_NAME - IMAGE_BASE));
        let ctrl = find_name(top_wnd, b"TossScreen\0".as_ptr() as *const c_char);
        if is_readable(ctrl, 0x10) {
            let _ = dispatch_target_action(base, ctrl, "actionContinue");
        } else {
            let _ = dispatch_target_action(base, action_target, "actionSelectContinue");
        }
        delay + 5
    } else if scr_hash == str_hash(base, "doMatchSummary") {
        LAST_BREADCRUMB_OP.store(8, Ordering::Relaxed);
        if crate::MOD_LOGGER_ENABLED.load(Ordering::Relaxed) {
            let _ = logger::scan_and_log_all(crate::MOD_LOGGER_MY_ONLY.load(Ordering::Relaxed));
        }
        let cont: VoidWndFn = std::mem::transmute(base + (VA_MATCH_SUMMARY_CONTINUE - IMAGE_BASE));
        cont(top_wnd);
        (delay + 4).max(16)
    } else if scr_hash == str_hash(base, "doTransfers") {
        if !is_readable(top_wnd, 0x4A0) {
            return;
        }
        let phase = *((top_wnd + 0x480) as *const i32);
        let timer_end = *((top_wnd + 0x488) as *const i32);
        let timer_bid = *((top_wnd + 0x48C) as *const i32);
        let round = *((top_wnd + 0x494) as *const i32);

        if timer_bid > 0 || timer_end > 0 {
            if let Ok(mut g) = SIM_RT.lock() {
                if let Some(rt) = g.as_mut() {
                    rt.last_progress_frame = tick_now;
                    rt.next_action_frame = tick_now + 3;
                    rt.status = format!("AI Contracts / Bidding {} (Rd {})...", cur_year, round);
                }
            }
            return;
        }

        if phase == 0 {
            LAST_BREADCRUMB_OP.store(9, Ordering::Relaxed);
            let fin: TransfersFinishRenewFn = std::mem::transmute(base + (VA_TRANSFERS_FINISH_RENEW - IMAGE_BASE));
            fin(top_wnd, 1);
            delay + 6
        } else if round > 0 {
            LAST_BREADCRUMB_OP.store(10, Ordering::Relaxed);
            let ticks = sdl_get_ticks();
            *((top_wnd + 0x48C) as *mut i32) = (ticks.saturating_sub(400)).max(1) as i32;
            if let Ok(mut g) = SIM_RT.lock() {
                if let Some(rt) = g.as_mut() {
                    rt.last_progress_frame = tick_now;
                }
            }
            6
        } else {
            LAST_BREADCRUMB_OP.store(11, Ordering::Relaxed);
            let adv: VoidWndFn = std::mem::transmute(base + (VA_TRANSFERS_ADVANCE - IMAGE_BASE));
            adv(top_wnd);
            delay + 6
        }
    } else if scr_hash == str_hash(base, "doCoachAndPhysio") {
        LAST_BREADCRUMB_OP.store(12, Ordering::Relaxed);
        auto_train_all_my_teams_once(cgame, cur_year);
        let cont: VoidWndFn = std::mem::transmute(base + (VA_COACH_PHYSIO_CONTINUE - IMAGE_BASE));
        cont(top_wnd);
        (delay + 4).max(16)
    } else if scr_hash == str_hash(base, "doSeasonEnd") {
        LAST_BREADCRUMB_OP.store(13, Ordering::Relaxed);
        if crate::MOD_LOGGER_ENABLED.load(Ordering::Relaxed) {
            let _ = logger::scan_and_log_all(crate::MOD_LOGGER_MY_ONLY.load(Ordering::Relaxed));
        }
        let cont: VoidWndFn = std::mem::transmute(base + (VA_SEASON_END_CONTINUE - IMAGE_BASE));
        cont(top_wnd);
        (delay + 6).max(18)
    } else {
        LAST_BREADCRUMB_OP.store(15, Ordering::Relaxed);
        if !dispatch_target_action(base, action_target, "actionGoToHome") {
            if !dispatch_target_action(base, action_target, "actionSelectContinue") {
                let _ = dispatch_target_action(base, action_target, "actionContinue");
            }
        }
        delay + 5
    };

    SIM_STEPS.fetch_add(1, Ordering::Relaxed);
    if let Ok(mut g) = SIM_RT.lock() {
        if let Some(rt) = g.as_mut() {
            rt.next_action_frame = tick_now + step_wait;
            rt.status = format!("Simulating {} Day {} ({})", cur_year, cur_day, scr_label);
        }
    }
}
