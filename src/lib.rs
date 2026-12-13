#![allow(non_snake_case)]
//! Cricket Captain 2026 — Modern Material Design In-Game Overhaul Menu (SDL2 Proxy DLL)
//!
//! Hidden at startup until F2 is pressed.
//! Tabs:
//!   1. Player Stats  — Edit all 10 player stats & form (0..2000% + 1600% GOD MODE)
//!   2. Age & Roles   — Coaching, Fitness (0..100%), Age/DOB, Heal Injury, Unretire, Keeper
//!   3. Out & Wkt %   — Live Bat Out % & Bowl Wicket % sliders saved per player
//!   4. Club & Rules  — Squad Budget, Staff Tiers & Sessions, Unlimited Overseas, Worth Cap Bypass
//!   5. Match & Pitch — Force Sunny/No Rain, Live Pitch Bounce & Spin, Boundary Size
//!   6. Bulk Actions  — Batch overhaul across all loaded players

mod diag;
mod forwards;
mod gl_ui;
mod logger;
mod player;
mod sim;
mod ui;

use retour::RawDetour;
use std::ffi::{c_char, c_int, c_void};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering};
use std::sync::{Mutex, OnceLock};
use windows_sys::Win32::Foundation::HMODULE;
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleA, GetProcAddress, LoadLibraryA};
use windows_sys::Win32::System::SystemServices::DLL_PROCESS_ATTACH;

const IMAGE_BASE: usize = 0x14000_0000;

// App & User Team global + Player hooks
const VA_APP_STATE: usize = 0x14070_68B0;      // DAT_1407068b0
const VA_GET_BAT_FORM: usize = 0x14029_2130;
const VA_GET_BOWL_FORM: usize = 0x14025_9B40;
const VA_PLAYER_FITNESS: usize = 0x14029_2C60;
const VA_TROPHY_ADD: usize = 0x14001_2810;
const VA_PLAYER_DTOR: usize = 0x14028_E810;
const VA_PLAYER_SET_KEEPER: usize = 0x14029_1CA0;
const VA_PROFILE_REFRESH: usize = 0x14018_8B40; // GPlayerProfile::FUN_140188b40
const VA_PROFILE_STATS: usize = 0x14018_9840;   // GPlayerProfile::FUN_140189840
const VA_PROFILE_DTOR: usize = 0x14018_21E0;    // GPlayerProfile::~GPlayerProfile
const VA_PLAYER_EDITOR_REFRESH: usize = 0x14018_0B20;
const VA_PLAYER_RETIRE_BASE: [usize; 6] = [
    0x14029_5A40,
    0x14029_5A90,
    0x14029_5AE0,
    0x14029_5B30,
    0x14029_5B80,
    0x14029_5BD0,
];

// Database & Team & Rules hooks
const VA_DB_LOAD_ALL: usize = 0x14026_4E10;
const VA_TEAM_GET_BUDGET_REM: usize = 0x1402D_5380;
const VA_TEAM_ADD_PLAYER: usize = 0x1402B_B070;
const VA_TEAM_GET_SQUAD_PLAYER: usize = 0x1402B_B150;
const VA_TEAM_GET_COACH_OBJ: usize = 0x1402B_C260;
const VA_TEAM_GET_FIELD_OBJ: usize = 0x1402B_C2D0;
const VA_TEAM_GET_PHYSIO_OBJ: usize = 0x1402B_C340;
const VA_COACH_SET_SESSIONS: usize = 0x14025_E820;
const VA_COACH_ASSIGN_SESSION: usize = 0x14025_ED00; // CrCoach::assign(coach, player, mode, kind, chained, field_tech)
const VA_TEAM_MAX_OVERSEAS_SQ: usize = 0x1402D_B950;
const VA_TEAM_MAX_OVERSEAS_XI: usize = 0x1402D_BA50;
const VA_TEAM_MAX_OVERSEAS_T20: usize = 0x1402D_BB50;
const VA_PLAYER_MAX_WORTH: usize = 0x1402F_94B0;

// Match, Toss & Lifecycle hooks
const VA_MATCH_DATA_SETUP: usize = 0x14027_9210;
const VA_COND_INIT: usize = 0x14033_D580;
const VA_COND_COPY: usize = 0x14033_DD90;
const VA_COND_DTOR: usize = 0x14033_E0A0;
const VA_TOSS_SCREEN_FLIP: usize = 0x1401A_DF10; // GTossScreen::FUN_1401adf10
const VA_COIN_ANIM: usize = 0x1400E_9800;        // GCoinTossCtrl::FUN_1400e9800
const VA_SET_INJURY_BAN: usize = 0x14033_A950;   // FUN_14033a950(injury_ptr, type)
const VA_DB_LOOKUP_PLAYER: usize = 0x14028_8F40; // CrPlayerDatabase::lookup

// Selection / Domestic Player Table & Scout Engine hooks/evaluators
const VA_PLIST_CTOR: usize = 0x14019_1050;       // GPlayersList::ctor(this, table_name, ...)
const VA_PLIST_DTOR: usize = 0x14019_1810;       // GPlayersList::~GPlayersList
const VA_PLIST_POPULATE: usize = 0x14019_1C90;   // GPlayersList::populate
const VA_PLIST_PLACEHOLDERS: usize = 0x14019_4000; // GPlayersList::fill_placeholders (clears players)
const VA_PLIST_ADD_ROW: usize = 0x14019_4B50;    // GPlayersList::add_player_row(this, player)
const VA_STR_HASH: usize = 0x14038_5F80;         // FUN_140385f80(const char*) -> u32 key id
const VA_PLAYER_AGE: usize = 0x14028_DA60;       // CrPlayer::age_years(player) -> i32
const VA_PLAYER_CUR_BAT: usize = 0x14029_2190;   // CrPlayer::cur_bat_q12(player, &mut i32)
const VA_PLAYER_PEAK_BAT: usize = 0x1402E_D6D0;  // CrPlayer::proj_bat_q12(player, &mut u32, age)
const VA_PLAYER_CUR_BOWL: usize = 0x14025_8E70;  // CrPlayer::cur_bowl_q12(player, &mut i32)
const VA_PLAYER_PEAK_BOWL: usize = 0x1402F_7740; // CrPlayer::proj_bowl_q12(player, &mut u32, age)
const VA_TEAM_IS_CLUB: usize = 0x1402C_DEF0;     // FUN_1402cdef0(team) -> i32
const VA_TEAM_IS_FRANCHISE: usize = 0x1402C_DF20;// FUN_1402cdf20(team) -> i32
const VA_TEAM_COMP_ID: usize = 0x14030_1E30;     // FUN_140301e30(team) -> u32
const VA_PLAYER_IS_OVS_COMP: usize = 0x14029_8630;// FUN_140298630(player, comp_id) -> i32
const VA_PLAYER_ELIG_ID: usize = 0x14028_D290;   // FUN_14028d290(player) -> u16

// Ball-by-ball simulation hooks & helpers
const VA_SIM_BOWL_DELIVERY: usize = 0x1401D_C6F0;
const VA_SIM_COMMIT_BALL: usize = 0x1401E_5C10;
const VA_SIM_CHECK_WICKET: usize = 0x1401E_7210;
const VA_SET_PITCH_LINE: usize = 0x14033_C540;
const VA_SET_BALL_LEN: usize = 0x14033_B2B0;

// SDL2 constants
const SDL_KEYDOWN: u32 = 0x300;
const SDL_TEXTINPUT: u32 = 0x303;
const SDL_MOUSEMOTION: u32 = 0x400;
const SDL_MOUSEBUTTONDOWN: u32 = 0x401;
const SDL_MOUSEBUTTONUP: u32 = 0x402;
const SDL_MOUSEWHEEL: u32 = 0x403;
const SDL_SCANCODE_F2: u32 = 59;
const SDL_SCANCODE_BACKSPACE: u32 = 42;
const SDL_SCANCODE_ESCAPE: u32 = 41;

type SwapWindowFn = unsafe extern "C" fn(*mut c_void);
type PollEventFn = unsafe extern "C" fn(*mut [u8; 56]) -> c_int;
type GetWindowSizeFn = unsafe extern "C" fn(*mut c_void, *mut c_int, *mut c_int);
type GetProcAddrFn = unsafe extern "C" fn(*const c_char) -> *const c_void;

struct SdlOrig {
    swap_window: SwapWindowFn,
    poll_event: PollEventFn,
    get_window_size: Option<GetWindowSizeFn>,
    gl_get_proc_address: Option<GetProcAddrFn>,
}

unsafe impl Send for SdlOrig {}
unsafe impl Sync for SdlOrig {}

static SDL_ORIG: OnceLock<Option<SdlOrig>> = OnceLock::new();
static HOOKS_INSTALLED: AtomicBool = AtomicBool::new(false);
static EXE_BASE: OnceLock<usize> = OnceLock::new();

#[inline]
pub(crate) fn exe_base() -> usize {
    *EXE_BASE.get().unwrap_or(&0)
}

// Global rule mod toggles
pub(crate) static MOD_UNLIMITED_OVERSEAS: AtomicBool = AtomicBool::new(false);
pub(crate) static MOD_IGNORE_WORTH_CAP: AtomicBool = AtomicBool::new(false);
pub(crate) static MOD_UNLIMITED_BUDGET: AtomicBool = AtomicBool::new(false);
pub(crate) static MOD_FORCE_SUNNY: AtomicBool = AtomicBool::new(false);
pub(crate) static MOD_NO_INJURIES: AtomicBool = AtomicBool::new(false);
pub(crate) static MOD_NEVER_RETIRE: AtomicBool = AtomicBool::new(false);
pub(crate) static MOD_ALWAYS_WIN_TOSS: AtomicBool = AtomicBool::new(false);
pub(crate) static MOD_NO_EXTRAS_MY_BOWL: AtomicBool = AtomicBool::new(false);
pub(crate) static MOD_SCORING_MODE: AtomicU8 = AtomicU8::new(0); // 0=Norm, 1=My6s, 2=My4s, 3=Blitz, 4=OppDot
pub(crate) static MOD_UNLIMITED_TRAINING: AtomicBool = AtomicBool::new(false);
pub(crate) static MOD_AUTO_TRAINING: AtomicBool = AtomicBool::new(false);
pub(crate) static MOD_AUTO_TRAIN_FIT_FIRST: AtomicBool = AtomicBool::new(true);
pub(crate) static MOD_TRAINING_STYLE: AtomicU8 = AtomicU8::new(0); // 0=Balanced, 1=Youth, 2=MatchPrep, 3=T20Ipl
pub(crate) static MOD_LOGGER_ENABLED: AtomicBool = AtomicBool::new(false);
pub(crate) static MOD_LOGGER_MY_ONLY: AtomicBool = AtomicBool::new(false);

fn get_sdl_orig() -> Option<&'static SdlOrig> {
    SDL_ORIG
        .get_or_init(|| unsafe {
            let h = LoadLibraryA(b"SDL2_orig.dll\0".as_ptr());
            if h.is_null() {
                return None;
            }
            let p_swap = GetProcAddress(h, b"SDL_GL_SwapWindow\0".as_ptr())?;
            let p_poll = GetProcAddress(h, b"SDL_PollEvent\0".as_ptr())?;
            let p_wsize = GetProcAddress(h, b"SDL_GetWindowSize\0".as_ptr());
            let p_glproc = GetProcAddress(h, b"SDL_GL_GetProcAddress\0".as_ptr());

            Some(SdlOrig {
                swap_window: std::mem::transmute::<_, SwapWindowFn>(p_swap),
                poll_event: std::mem::transmute::<_, PollEventFn>(p_poll),
                get_window_size: p_wsize.map(|f| std::mem::transmute::<_, GetWindowSizeFn>(f)),
                gl_get_proc_address: p_glproc.map(|f| std::mem::transmute::<_, GetProcAddrFn>(f)),
            })
        })
        .as_ref()
}

// --------------------------------------------------------------------------
// Hook Types & Trampolines
// --------------------------------------------------------------------------
type GetFormFn = unsafe extern "C" fn(usize, usize) -> usize;
type DtorFn = unsafe extern "C" fn(usize);
type DbLoadAllFn = unsafe extern "C" fn(usize, usize, usize) -> usize;
pub(crate) type TeamGetI32Fn = unsafe extern "C" fn(usize) -> i32;
type TeamLimitFn = unsafe extern "C" fn(usize, i32) -> i32;
type PlayerWorthFn = unsafe extern "C" fn(usize, u32, i32) -> i32;
type TeamGetSquadPlayerFn = unsafe extern "C" fn(usize, i32, *mut usize);
type TeamGetStaffObjFn = unsafe extern "C" fn(usize, *mut usize);
type StaffSetSessionsFn = unsafe extern "C" fn(usize, u32);
type PlayerFlagSetFn = unsafe extern "C" fn(usize, i32);
type ProfileHookFn = unsafe extern "C" fn(usize);
type MatchSetupFn = unsafe extern "C" fn(
    usize, usize, usize, u32, usize, usize, i32, usize, usize, usize, i32, usize, usize,
) -> usize;
type CondInitFn = unsafe extern "C" fn(usize, usize, u32, usize) -> usize;
type CondCopyFn = unsafe extern "C" fn(usize, usize) -> usize;
type SimBowlDeliveryFn = unsafe extern "C" fn(usize, i32);
type SimCommitBallFn = unsafe extern "C" fn(usize, usize);
type SimCheckWicketFn = unsafe extern "C" fn(usize) -> i32;
type SetPitchLineFn = unsafe extern "C" fn(usize, i32);
type SetBallLenFn = unsafe extern "C" fn(usize, *mut u32);
type TossFlipFn = unsafe extern "C" fn(usize, i8);
type CoinAnimFn = unsafe extern "C" fn(usize, i8, u32);
type SetInjuryFn = unsafe extern "C" fn(usize, u32);
type DbLookupPlayerFn = unsafe extern "C" fn(usize, u16, *mut usize);
type PListCtorFn = unsafe extern "C" fn(usize, *const c_char, u32, u8, u32, u32) -> usize;
type PListPopulateFn = unsafe extern "C" fn(usize);
type PListPlaceholdersFn = unsafe extern "C" fn(usize) -> usize;
type PListAddRowFn = unsafe extern "C" fn(usize, usize);
type StrHashFn = unsafe extern "C" fn(*const c_char) -> u32;
type PlayerAgeFn = unsafe extern "C" fn(usize) -> i32;
type PlayerCurSkillFn = unsafe extern "C" fn(usize, *mut i32) -> *mut i32;
type PlayerProjSkillFn = unsafe extern "C" fn(usize, *mut u32, i32) -> *mut u32;
type TeamCompIdFn = unsafe extern "C" fn(usize) -> u32;
type PlayerOvsCompFn = unsafe extern "C" fn(usize, u32) -> i32;
type PlayerEligIdFn = unsafe extern "C" fn(usize) -> u16;
type CoachAssignFn = unsafe extern "C" fn(usize, usize, i32, u32, usize, i32);
type TrophyAddFn = unsafe extern "C" fn(usize, u32);

static TRAMP_BAT_FORM: OnceLock<GetFormFn> = OnceLock::new();
static TRAMP_BOWL_FORM: OnceLock<GetFormFn> = OnceLock::new();
static TRAMP_FITNESS: OnceLock<GetFormFn> = OnceLock::new();
static TRAMP_TROPHY_ADD: OnceLock<TrophyAddFn> = OnceLock::new();
static TRAMP_PLAYER_DTOR: OnceLock<DtorFn> = OnceLock::new();
static TRAMP_DB_LOAD_ALL: OnceLock<DbLoadAllFn> = OnceLock::new();
pub(crate) static TRAMP_GET_BUDGET_REM: OnceLock<TeamGetI32Fn> = OnceLock::new();
static TRAMP_OVERSEAS_SQ: OnceLock<TeamLimitFn> = OnceLock::new();
static TRAMP_OVERSEAS_XI: OnceLock<TeamLimitFn> = OnceLock::new();
static TRAMP_OVERSEAS_T20: OnceLock<TeamGetI32Fn> = OnceLock::new();
static TRAMP_PLAYER_WORTH: OnceLock<PlayerWorthFn> = OnceLock::new();
static TRAMP_MATCH_SETUP: OnceLock<MatchSetupFn> = OnceLock::new();
static TRAMP_COND_INIT: OnceLock<CondInitFn> = OnceLock::new();
static TRAMP_COND_COPY: OnceLock<CondCopyFn> = OnceLock::new();
static TRAMP_COND_DTOR: OnceLock<DtorFn> = OnceLock::new();
static TRAMP_SIM_BOWL_DELIVERY: OnceLock<SimBowlDeliveryFn> = OnceLock::new();
static TRAMP_SIM_COMMIT_BALL: OnceLock<SimCommitBallFn> = OnceLock::new();
static TRAMP_SIM_CHECK_WICKET: OnceLock<SimCheckWicketFn> = OnceLock::new();
static TRAMP_PROFILE_REFRESH: OnceLock<ProfileHookFn> = OnceLock::new();
static TRAMP_PROFILE_STATS: OnceLock<ProfileHookFn> = OnceLock::new();
static TRAMP_PROFILE_DTOR: OnceLock<DtorFn> = OnceLock::new();
static TRAMP_PLAYER_EDITOR_REFRESH: OnceLock<ProfileHookFn> = OnceLock::new();
static TRAMP_TOSS_FLIP: OnceLock<TossFlipFn> = OnceLock::new();
static TRAMP_SET_INJURY: OnceLock<SetInjuryFn> = OnceLock::new();
static TRAMP_PLIST_CTOR: OnceLock<PListCtorFn> = OnceLock::new();
static TRAMP_PLIST_DTOR: OnceLock<DtorFn> = OnceLock::new();
static TRAMP_PLIST_POPULATE: OnceLock<PListPopulateFn> = OnceLock::new();
static TRAMP_PLIST_PLACEHOLDERS: OnceLock<PListPlaceholdersFn> = OnceLock::new();
static TRAMP_PLIST_ADD_ROW: OnceLock<PListAddRowFn> = OnceLock::new();
static TRAMP_COACH_ASSIGN: OnceLock<CoachAssignFn> = OnceLock::new();
static TRAMP_RETIRE: [OnceLock<PlayerFlagSetFn>; 6] = [
    OnceLock::new(),
    OnceLock::new(),
    OnceLock::new(),
    OnceLock::new(),
    OnceLock::new(),
    OnceLock::new(),
];
static DETOURS: Mutex<Vec<RawDetour>> = Mutex::new(Vec::new());
static RNG_STATE: AtomicU64 = AtomicU64::new(0x9E37_79B9_7F4A_7C15);

#[inline]
fn roll_pct() -> u8 {
    let mut x = RNG_STATE.load(Ordering::Relaxed);
    loop {
        if x == 0 {
            x = 0x9E37_79B9_7F4A_7C15;
        }
        let mut next = x;
        next ^= next >> 12;
        next ^= next << 25;
        next ^= next >> 27;
        if RNG_STATE
            .compare_exchange_weak(x, next, Ordering::Relaxed, Ordering::Relaxed)
            .is_ok()
        {
            let v = next.wrapping_mul(0x2545_F491_4F6C_DD1D);
            return ((v >> 32) % 100) as u8;
        }
        x = RNG_STATE.load(Ordering::Relaxed);
    }
}

pub(crate) unsafe fn get_my_teams() -> Vec<usize> {
    let mut out = Vec::new();
    let Some(&base) = EXE_BASE.get() else {
        return out;
    };
    let app = *((base + (VA_APP_STATE - IMAGE_BASE)) as *const usize);
    if app < 0x10000 {
        return out;
    }
    let mgr = *((app + 0x688) as *const usize);
    if mgr < 0x10000 {
        return out;
    }
    for off in [0x50usize, 0x60usize, 0x58usize] {
        let t = *((mgr + off) as *const usize);
        if t > 0x10000 && !out.contains(&t) {
            out.push(t);
        }
    }
    out
}

unsafe extern "C" fn hk_get_bat_form(player_ptr: usize, out_fp: usize) -> usize {
    let res = if let Some(orig) = TRAMP_BAT_FORM.get() {
        orig(player_ptr, out_fp)
    } else {
        out_fp
    };
    if player::HAS_ANY_FORM_OVERRIDE.load(Ordering::Relaxed) && out_fp > 0x10000 {
        let ovr = player::with_registry(|reg| {
            reg.form_overrides
                .get(&player_ptr)
                .and_then(|(b, _)| *b)
                .or_else(|| reg.players.get(&player_ptr).and_then(|p| p.bat_form_override))
        });
        if let Some(pct) = ovr {
            *(out_fp as *mut i32) = (((pct as f64) / 100.0) * 4096.0) as i32;
        }
    }
    res
}

unsafe extern "C" fn hk_get_bowl_form(player_ptr: usize, out_fp: usize) -> usize {
    let res = if let Some(orig) = TRAMP_BOWL_FORM.get() {
        orig(player_ptr, out_fp)
    } else {
        out_fp
    };
    if player::HAS_ANY_FORM_OVERRIDE.load(Ordering::Relaxed) && out_fp > 0x10000 {
        let ovr = player::with_registry(|reg| {
            reg.form_overrides
                .get(&player_ptr)
                .and_then(|(_, w)| *w)
                .or_else(|| reg.players.get(&player_ptr).and_then(|p| p.bowl_form_override))
        });
        if let Some(pct) = ovr {
            *(out_fp as *mut i32) = (((pct as f64) / 100.0) * 4096.0) as i32;
        }
    }
    res
}

unsafe extern "C" fn hk_get_fitness(player_ptr: usize, out_fp: usize) -> usize {
    let res = if let Some(orig) = TRAMP_FITNESS.get() {
        orig(player_ptr, out_fp)
    } else {
        out_fp
    };
    if player::HAS_ANY_FIT_OVERRIDE.load(Ordering::Relaxed) && out_fp > 0x10000 {
        let ovr = player::with_registry(|reg| reg.fit_overrides.get(&player_ptr).copied());
        if let Some(pct) = ovr {
            *(out_fp as *mut i32) = (((pct as f64) / 100.0) * 4096.0) as i32;
        }
    }
    res
}

unsafe extern "C" fn hk_trophy_add(mgr: usize, trophy_id: u32) {
    if let Some(orig) = TRAMP_TROPHY_ADD.get() {
        orig(mgr, trophy_id);
    }
    if MOD_LOGGER_ENABLED.load(Ordering::Relaxed) {
        logger::on_trophy_awarded(trophy_id);
    }
}

unsafe fn set_active_profile_player(profile_obj: usize, p_ptr: usize) {
    if p_ptr <= 0x10000 {
        return;
    }
    let name = player::read_first_name(p_ptr);
    player::with_registry(|reg| {
        reg.active_profile_obj = profile_obj;
        reg.active_profile_player = p_ptr;
        reg.record_player(p_ptr, Some(name));
    });
}

unsafe extern "C" fn hk_profile_refresh(profile: usize) {
    if let Some(orig) = TRAMP_PROFILE_REFRESH.get() {
        orig(profile);
    }
    if profile > 0x10000 {
        let p_ptr = *((profile + 0xD8) as *const usize);
        set_active_profile_player(profile, p_ptr);
    }
}

unsafe extern "C" fn hk_profile_stats(profile: usize) {
    if let Some(orig) = TRAMP_PROFILE_STATS.get() {
        orig(profile);
    }
    if profile > 0x10000 {
        let p_ptr = *((profile + 0xD8) as *const usize);
        set_active_profile_player(profile, p_ptr);
    }
}

unsafe extern "C" fn hk_profile_dtor(profile: usize) {
    player::with_registry(|reg| {
        if reg.active_profile_obj == 0 || reg.active_profile_obj == profile {
            reg.active_profile_obj = 0;
            reg.active_profile_player = 0;
        }
    });
    if let Some(orig) = TRAMP_PROFILE_DTOR.get() {
        orig(profile);
    }
}

unsafe extern "C" fn hk_player_editor_refresh(popup: usize) {
    if let Some(orig) = TRAMP_PLAYER_EDITOR_REFRESH.get() {
        orig(popup);
    }
    if popup > 0x10000 {
        let p_ptr = *((popup + 0x2E8) as *const usize);
        if p_ptr > 0x10000 {
            let name = player::read_first_name(p_ptr);
            player::with_registry(|reg| {
                reg.record_player(p_ptr, Some(name));
                if reg.active_profile_player != 0 {
                    reg.active_profile_player = p_ptr;
                }
            });
        }
    }
}

unsafe extern "C" fn hk_player_dtor(player_ptr: usize) {
    player::with_registry(|reg| reg.remove_player(player_ptr));
    if let Some(orig) = TRAMP_PLAYER_DTOR.get() {
        orig(player_ptr);
    }
}

unsafe extern "C" fn hk_db_load_all(db: usize, a2: usize, a3: usize) -> usize {
    player::with_registry(|reg| {
        reg.clear();
        reg.active_db = db;
    });
    if let Some(orig) = TRAMP_DB_LOAD_ALL.get() {
        orig(db, a2, a3)
    } else {
        0
    }
}

unsafe extern "C" fn hk_get_budget_rem(team_ptr: usize) -> i32 {
    let real = if let Some(orig) = TRAMP_GET_BUDGET_REM.get() {
        orig(team_ptr)
    } else {
        0
    };
    if MOD_UNLIMITED_BUDGET.load(Ordering::Relaxed) && get_my_teams().contains(&team_ptr) {
        real.max(500_000_000)
    } else {
        real
    }
}

unsafe extern "C" fn hk_overseas_sq(team_ptr: usize, p2: i32) -> i32 {
    if MOD_UNLIMITED_OVERSEAS.load(Ordering::Relaxed) {
        return 99;
    }
    TRAMP_OVERSEAS_SQ.get().map_or(0, |f| f(team_ptr, p2))
}

unsafe extern "C" fn hk_overseas_xi(team_ptr: usize, p2: i32) -> i32 {
    if MOD_UNLIMITED_OVERSEAS.load(Ordering::Relaxed) {
        return 11;
    }
    TRAMP_OVERSEAS_XI.get().map_or(0, |f| f(team_ptr, p2))
}

unsafe extern "C" fn hk_overseas_t20(team_ptr: usize) -> i32 {
    if MOD_UNLIMITED_OVERSEAS.load(Ordering::Relaxed) {
        return 99;
    }
    TRAMP_OVERSEAS_T20.get().map_or(0, |f| f(team_ptr))
}

unsafe extern "C" fn hk_player_worth(p_ptr: usize, comp: u32, is_t20: i32) -> i32 {
    if MOD_IGNORE_WORTH_CAP.load(Ordering::Relaxed) {
        return 50_000_000;
    }
    TRAMP_PLAYER_WORTH.get().map_or(0, |f| f(p_ptr, comp, is_t20))
}

unsafe extern "C" fn hk_match_setup(
    m: usize, t1: usize, t2: usize, a4: u32, a5: usize, a6: usize, a7: i32,
    a8: usize, a9: usize, a10: usize, a11: i32, a12: usize, a13: usize,
) -> usize {
    let res = TRAMP_MATCH_SETUP.get().map_or(m, |f| f(m, t1, t2, a4, a5, a6, a7, a8, a9, a10, a11, a12, a13));
    let cond = *((m + player::MATCH_OFF_CONDITIONS) as *const usize);
    player::with_registry(|reg| {
        reg.active_match = m;
        reg.match_t1 = t1;
        reg.match_t2 = t2;
        if cond > 0x10000 {
            reg.active_conditions = cond;
        }
    });
    if MOD_FORCE_SUNNY.load(Ordering::Relaxed) && cond > 0x10000 {
        player::force_sunny_conditions(cond);
    }
    res
}

unsafe extern "C" fn hk_cond_init(c: usize, a2: usize, a3: u32, a4: usize) -> usize {
    let res = TRAMP_COND_INIT.get().map_or(c, |f| f(c, a2, a3, a4));
    player::with_registry(|reg| reg.active_conditions = c);
    if MOD_FORCE_SUNNY.load(Ordering::Relaxed) {
        player::force_sunny_conditions(c);
    }
    res
}

unsafe extern "C" fn hk_cond_copy(c: usize, src: usize) -> usize {
    let res = TRAMP_COND_COPY.get().map_or(c, |f| f(c, src));
    player::with_registry(|reg| reg.active_conditions = c);
    if MOD_FORCE_SUNNY.load(Ordering::Relaxed) {
        player::force_sunny_conditions(c);
    }
    res
}

unsafe extern "C" fn hk_cond_dtor(c: usize) {
    player::with_registry(|reg| {
        if reg.active_conditions == c {
            reg.active_conditions = 0;
        }
    });
    if let Some(orig) = TRAMP_COND_DTOR.get() {
        orig(c);
    }
}

unsafe fn sim_active_innings(sim: usize) -> usize {
    if sim < 0x10000 {
        return 0;
    }
    let match_data = *((sim + 0x48) as *const usize);
    if match_data < 0x10000 {
        return 0;
    }
    let mut n = *((match_data + 0x60) as *const i32);
    if n > 0 {
        if n > 4 {
            n = 4;
        }
        let mut cur = *((match_data + 0x64) as *const i32);
        if cur >= 0 {
            if cur >= n {
                cur = n - 1;
            }
            if (0..4).contains(&cur) {
                return *((match_data + 0x40 + (cur as usize) * 8) as *const usize);
            }
            return 0;
        }
    }
    *((match_data + 0x40) as *const usize)
}

unsafe fn innings_batsman(innings: usize, slot: i8) -> (usize, u16) {
    if innings < 0x10000 || slot < 0 || slot >= 11 {
        return (0, 0);
    }
    let rec = innings + 0xB8 + (slot as usize) * 0x60;
    (*((rec + 8) as *const usize), *(rec as *const u16))
}

unsafe fn innings_bowler(innings: usize, slot: i8) -> (usize, u16) {
    if innings < 0x10000 || slot < 0 || slot >= 11 {
        return (0, 0);
    }
    let rec = innings + 0x4D8 + (slot as usize) * 0x30;
    (*((rec + 8) as *const usize), *(rec as *const u16))
}

#[inline]
fn is_dismissal_code(code: u8) -> bool {
    !matches!(code, 0 | 1 | 4 | 5 | 9 | 10 | 11)
}

#[inline]
unsafe fn write_not_out(dismissal_ptr: usize) {
    if dismissal_ptr >= 0x10000 {
        *(dismissal_ptr as *mut u8) = 1;
        *((dismissal_ptr + 1) as *mut u8) = 0x16;
        *((dismissal_ptr + 2) as *mut u8) = 0x16;
    }
}

unsafe fn protect_never_out_delivery(sim: usize) {
    if !player::HAS_ANY_NEVER_OUT.load(Ordering::Relaxed) || sim < 0x10000 {
        return;
    }
    let innings = sim_active_innings(sim);
    let ball = *((sim + 0x40) as *const usize);
    let ball3d = *((sim + 0x70) as *const usize);
    if innings < 0x10000 || ball < 0x10000 {
        return;
    }

    let striker_slot = *((innings + 8) as *const i8);
    let non_striker_slot = *((innings + 9) as *const i8);
    let (s_ptr, s_id) = innings_batsman(innings, striker_slot);
    let striker_protected = player::is_never_out(s_ptr, s_id);

    let runout_victim_protected = || -> bool {
        let is_2d = *((sim + 0x58) as *const i32) != 0 && *((sim + 0x5C) as *const i32) != 0;
        let runs = if is_2d || ball3d < 0x10000 {
            *((ball + 0x68) as *const i32)
        } else {
            *((ball3d + 0x88) as *const i32)
        };
        let odd = runs == 1 || runs == 3;
        let bvar12 = if is_2d {
            odd
        } else if ball3d >= 0x10000 && *((ball3d + 0xB84) as *const i32) != 0 {
            odd
        } else {
            !odd
        };
        let cur_out = *((innings + 0x58) as *const i8);
        let victim_slot = if bvar12 {
            cur_out
        } else if cur_out == striker_slot {
            non_striker_slot
        } else {
            striker_slot
        };
        let (v_ptr, v_id) = innings_batsman(innings, victim_slot);
        player::is_never_out(v_ptr, v_id)
    };

    let code = *((ball + 0xC0) as *const u8);
    if is_dismissal_code(code) {
        let block = if code == 8 {
            runout_victim_protected()
        } else {
            striker_protected
        };
        if block {
            write_not_out(ball + 0xC0);
            if ball3d >= 0x10000 {
                write_not_out(ball3d + 0xE0);
            }
            return;
        }
    }

    if ball3d >= 0x10000 {
        let b3_code = *((ball3d + 0xE0) as *const u8);
        if is_dismissal_code(b3_code) {
            let block = if b3_code == 8 {
                runout_victim_protected()
            } else {
                striker_protected
            };
            if block {
                write_not_out(ball3d + 0xE0);
                write_not_out(ball + 0xC0);
            }
        }
    }
}

unsafe extern "C" fn hk_sim_check_wicket(sim: usize) -> i32 {
    if sim < 0x10000 {
        return TRAMP_SIM_CHECK_WICKET.get().map_or(0, |f| f(sim));
    }

    let check_bat = player::HAS_ANY_BAT_OUT_MOD.load(Ordering::Relaxed);
    let check_bowl = player::HAS_ANY_BOWL_WKT_MOD.load(Ordering::Relaxed);
    if !check_bat && !check_bowl {
        return TRAMP_SIM_CHECK_WICKET.get().map_or(0, |f| f(sim));
    }

    let innings = sim_active_innings(sim);
    let ball = *((sim + 0x40) as *const usize);
    if innings < 0x10000 || ball < 0x10000 {
        return TRAMP_SIM_CHECK_WICKET.get().map_or(0, |f| f(sim));
    }

    let striker_slot = *((innings + 8) as *const i8);
    let bowler_slot = *((innings + 10) as *const i8);
    let (s_ptr, s_id) = innings_batsman(innings, striker_slot);
    let (b_ptr, b_id) = innings_bowler(innings, bowler_slot);

    let bat_pct = if check_bat {
        player::get_bat_out_pct(s_ptr, s_id)
    } else {
        None
    };
    let bowl_pct = if check_bowl {
        player::get_bowl_wkt_pct(b_ptr, b_id)
    } else {
        None
    };

    let Some(target_pct) = (match (bat_pct, bowl_pct) {
        (None, None) => None,
        (Some(0), _) => Some(0),
        (Some(b), None) => Some(b),
        (None, Some(w)) => Some(w),
        (Some(b), Some(w)) => Some(((b as u16 + w as u16) / 2) as u8),
    }) else {
        return TRAMP_SIM_CHECK_WICKET.get().map_or(0, |f| f(sim));
    };

    let want_wicket = if target_pct == 0 {
        false
    } else if target_pct >= 100 {
        true
    } else {
        roll_pct() < target_pct
    };

    if !want_wicket {
        write_not_out(ball + 0xC0);
        return 0;
    }

    // Guarantee a legal non-wide, non-noball, non-free-hit delivery before/after wicket roll.
    *((ball + 0xC8) as *mut i32) = 0;
    *((ball + 0x8C) as *mut i32) = 0;
    let line = *((ball + 0x94) as *const i32);
    if !(1..=5).contains(&line) {
        if let Some(&base) = EXE_BASE.get() {
            let set_line: SetPitchLineFn =
                std::mem::transmute(base + (VA_SET_PITCH_LINE - IMAGE_BASE));
            set_line(ball + 0x90, 3);
        }
    }

    let ret = TRAMP_SIM_CHECK_WICKET.get().map_or(0, |f| f(sim));
    let code = *((ball + 0xC0) as *const u8);
    let guaranteed_bowler_wicket = ret != 0 && matches!(code, 2 | 3 | 6 | 7 | 12 | 13);
    if guaranteed_bowler_wicket {
        return ret;
    }

    // Convert missed / appeal / droppable chance into clean Bowled.
    *((ball + 0x68) as *mut i32) = 0;
    *((ball + 0x80) as *mut i32) = 0;
    *((ball + 0xC8) as *mut i32) = 0;
    *((ball + 0xCC) as *mut i32) = 0;
    *((ball + 0xD0) as *mut i32) = 0;
    *((ball + 0xD4) as *mut i32) = 0;
    let ball3d = *((sim + 0x70) as *const usize);
    if ball3d >= 0x10000 {
        *((ball3d + 0x88) as *mut i32) = 0;
    }

    let is_3d = *((sim + 0x58) as *const i32) == 0 || *((sim + 0x5C) as *const i32) == 0;
    if is_3d {
        if let Some(&base) = EXE_BASE.get() {
            let set_line: SetPitchLineFn =
                std::mem::transmute(base + (VA_SET_PITCH_LINE - IMAGE_BASE));
            set_line(ball + 0x90, 3);
            let len_val = *((ball + 0xAC) as *const i32);
            if !(1..=4).contains(&len_val) {
                let set_len: SetBallLenFn =
                    std::mem::transmute(base + (VA_SET_BALL_LEN - IMAGE_BASE));
                let mut len: u32 = 3;
                set_len(ball + 0xA8, &mut len);
            }
        }
    }

    let b_idx = if (0..11).contains(&bowler_slot) {
        bowler_slot as u8
    } else {
        0
    };
    *((ball + 0xC0) as *mut u8) = 3;
    *((ball + 0xC1) as *mut u8) = 0x16;
    *((ball + 0xC2) as *mut u8) = b_idx;
    1
}

unsafe extern "C" fn hk_sim_bowl_delivery(sim: usize, param_2: i32) {
    if let Some(orig) = TRAMP_SIM_BOWL_DELIVERY.get() {
        orig(sim, param_2);
    }
    protect_never_out_delivery(sim);
}

unsafe extern "C" fn hk_toss_flip(toss_ptr: usize, do_flip: i8) {
    if let Some(orig) = TRAMP_TOSS_FLIP.get() {
        orig(toss_ptr, do_flip);
    }
    if MOD_ALWAYS_WIN_TOSS.load(Ordering::Relaxed) && do_flip != 0 && toss_ptr > 0x10000 {
        let won = *((toss_ptr + 0x17A) as *const u8);
        if won == 0 {
            *((toss_ptr + 0x17A) as *mut u8) = 1;
            let called_side = *((toss_ptr + 0x178) as *const i8);
            let coin_ctrl = *((toss_ptr + 0x198) as *const usize);
            if coin_ctrl > 0x10000 {
                if let Some(&base) = EXE_BASE.get() {
                    let coin_anim: CoinAnimFn =
                        std::mem::transmute(base + (VA_COIN_ANIM - IMAGE_BASE));
                    coin_anim(coin_ctrl, called_side, 0x5DC);
                }
            }
        }
    }
}

unsafe extern "C" fn hk_set_injury(inj_ptr: usize, inj_type: u32) {
    let eff = if MOD_NO_INJURIES.load(Ordering::Relaxed) && inj_type != 0 {
        0
    } else {
        inj_type
    };
    if let Some(orig) = TRAMP_SET_INJURY.get() {
        orig(inj_ptr, eff);
    }
}

unsafe extern "C" fn hk_plist_ctor(
    this: usize,
    table_name: *const c_char,
    p3: u32,
    p4: u8,
    p5: u32,
    p6: u32,
) -> usize {
    let res = TRAMP_PLIST_CTOR
        .get()
        .map_or(this, |f| f(this, table_name, p3, p4, p5, p6));
    if res > 0x10000 {
        let tag = if !table_name.is_null() && (table_name as usize) > 0x10000 {
            std::ffi::CStr::from_ptr(table_name)
                .to_string_lossy()
                .into_owned()
        } else {
            "PlayerTable".to_string()
        };
        player::with_registry(|reg| {
            reg.seq += 1;
            let seq = reg.seq;
            reg.screen_tables.insert(
                res,
                player::ScreenTable {
                    tag,
                    mode: 0,
                    team_ptr: 0,
                    players: Vec::new(),
                    seq,
                },
            );
        });
    }
    res
}

unsafe extern "C" fn hk_plist_dtor(this: usize) {
    player::with_registry(|reg| {
        reg.screen_tables.remove(&this);
        if reg.last_screen_table == this {
            reg.last_screen_table = 0;
        }
    });
    if let Some(orig) = TRAMP_PLIST_DTOR.get() {
        orig(this);
    }
}

unsafe extern "C" fn hk_plist_populate(this: usize) {
    if this > 0x10000 {
        let mode = *((this + 0x340) as *const i32);
        let team_ptr = *((this + 0x350) as *const usize);
        player::with_registry(|reg| {
            reg.seq += 1;
            let seq = reg.seq;
            let tbl = reg.screen_tables.entry(this).or_insert_with(|| player::ScreenTable {
                tag: "ScreenTable".to_string(),
                mode,
                team_ptr,
                players: Vec::new(),
                seq,
            });
            tbl.players.clear();
            tbl.mode = mode;
            tbl.team_ptr = team_ptr;
            tbl.seq = seq;
            reg.last_screen_table = this;
        });
    }
    if let Some(orig) = TRAMP_PLIST_POPULATE.get() {
        orig(this);
    }
    if MOD_UNLIMITED_TRAINING.load(Ordering::Relaxed) || MOD_AUTO_TRAINING.load(Ordering::Relaxed) {
        let teams = get_my_teams();
        let unlim = MOD_UNLIMITED_TRAINING.load(Ordering::Relaxed);
        for t in teams {
            if unlim {
                ensure_unlimited_training_sessions(t);
            }
            if MOD_AUTO_TRAINING.load(Ordering::Relaxed) {
                let is_coach_tbl = player::with_registry(|reg| {
                    reg.screen_tables
                        .get(&this)
                        .map_or(false, |tbl| tbl.tag.contains("Coach") || tbl.tag.contains("TeamSelection"))
                });
                if is_coach_tbl {
                    let _ = apply_auto_training(t, MOD_TRAINING_STYLE.load(Ordering::Relaxed));
                }
            }
        }
    }
}

unsafe extern "C" fn hk_coach_assign(
    coach_obj: usize,
    player_ptr: usize,
    mode: i32,
    kind: u32,
    chained_coach: usize,
    field_tech: i32,
) {
    let unlim = MOD_UNLIMITED_TRAINING.load(Ordering::Relaxed);
    if unlim {
        if coach_obj > 0x10000 {
            let cur = *((coach_obj + 0x10) as *const u32);
            *((coach_obj + 0x10) as *mut u32) = (cur & !0xFu32) | 10;
        }
        if chained_coach > 0x10000 {
            let cur = *((chained_coach + 0x10) as *const u32);
            *((chained_coach + 0x10) as *mut u32) = (cur & !0xFu32) | 10;
        }
    }
    if let Some(orig) = TRAMP_COACH_ASSIGN.get() {
        orig(coach_obj, player_ptr, mode, kind, chained_coach, field_tech);
    }
    if unlim {
        if coach_obj > 0x10000 {
            let cur = *((coach_obj + 0x10) as *const u32);
            *((coach_obj + 0x10) as *mut u32) = (cur & !0xFu32) | 10;
        }
        if chained_coach > 0x10000 {
            let cur = *((chained_coach + 0x10) as *const u32);
            *((chained_coach + 0x10) as *mut u32) = (cur & !0xFu32) | 10;
        }
    }
}

unsafe extern "C" fn hk_plist_placeholders(this: usize) -> usize {
    if this > 0x10000 {
        let mode = *((this + 0x340) as *const i32);
        let team_ptr = *((this + 0x350) as *const usize);
        player::with_registry(|reg| {
            reg.seq += 1;
            let seq = reg.seq;
            if let Some(tbl) = reg.screen_tables.get_mut(&this) {
                tbl.players.clear();
                tbl.mode = mode;
                tbl.team_ptr = team_ptr;
                tbl.seq = seq;
            }
            reg.last_screen_table = this;
        });
    }
    TRAMP_PLIST_PLACEHOLDERS.get().map_or(1, |f| f(this))
}

unsafe extern "C" fn hk_plist_add_row(this: usize, player_ptr: usize) {
    if this > 0x10000 && player_ptr > 0x10000 {
        let pid = player::read_player_id(player_ptr);
        if pid != 0 {
            player::with_registry(|reg| {
                reg.seq += 1;
                let seq = reg.seq;
                let tbl = reg.screen_tables.entry(this).or_insert_with(|| player::ScreenTable {
                    tag: "ScreenTable".to_string(),
                    mode: 0,
                    team_ptr: 0,
                    players: Vec::new(),
                    seq,
                });
                if !tbl.players.contains(&player_ptr) {
                    tbl.players.push(player_ptr);
                }
                tbl.seq = seq;
            });
        }
    }
    if let Some(orig) = TRAMP_PLIST_ADD_ROW.get() {
        orig(this, player_ptr);
    }
}

macro_rules! mk_retire_hook {
    ($name:ident, $idx:expr) => {
        unsafe extern "C" fn $name(player_ptr: usize, flag: i32) {
            let eff = if MOD_NEVER_RETIRE.load(Ordering::Relaxed) && flag != 0 {
                0
            } else {
                flag
            };
            if let Some(orig) = TRAMP_RETIRE[$idx].get() {
                orig(player_ptr, eff);
            }
        }
    };
}
mk_retire_hook!(hk_retire_0, 0);
mk_retire_hook!(hk_retire_1, 1);
mk_retire_hook!(hk_retire_2, 2);
mk_retire_hook!(hk_retire_3, 3);
mk_retire_hook!(hk_retire_4, 4);
mk_retire_hook!(hk_retire_5, 5);

unsafe fn apply_match_ball_rules(sim: usize) {
    let mode = MOD_SCORING_MODE.load(Ordering::Relaxed);
    let no_extras = MOD_NO_EXTRAS_MY_BOWL.load(Ordering::Relaxed);
    if (mode == 0 && !no_extras) || sim < 0x10000 {
        return;
    }

    let innings = sim_active_innings(sim);
    let ball = *((sim + 0x40) as *const usize);
    let ball3d = *((sim + 0x70) as *const usize);
    let match_data = *((sim + 0x48) as *const usize);
    if innings < 0x10000 || ball < 0x10000 {
        return;
    }

    let my_ids: Vec<u16> = get_my_teams()
        .into_iter()
        .map(|t| *((t + player::TEAM_OFF_ID) as *const u16))
        .filter(|&id| id != 0)
        .collect();
    if my_ids.is_empty() {
        return;
    }

    let bat_team_id = *((innings + 0x5C) as *const u16);
    let is_my_bat = bat_team_id != 0 && my_ids.contains(&bat_team_id);
    let is_user_match = if match_data >= 0x10000 {
        let t1 = *((match_data + 0x10) as *const u16);
        let t2 = *((match_data + 0x12) as *const u16);
        my_ids.contains(&t1) || my_ids.contains(&t2)
    } else {
        is_my_bat
    };
    let is_my_bowl = is_user_match && !is_my_bat;

    if no_extras && is_my_bowl {
        *((ball + 0xC8) as *mut i32) = 0;
        *((ball + 0x8C) as *mut i32) = 0;
        let line = *((ball + 0x94) as *const i32);
        if !(1..=5).contains(&line) {
            if let Some(&base) = EXE_BASE.get() {
                let set_line: SetPitchLineFn =
                    std::mem::transmute(base + (VA_SET_PITCH_LINE - IMAGE_BASE));
                set_line(ball + 0x90, 3);
            }
        }
    }

    if mode == 0 || !is_user_match {
        return;
    }

    let code = *((ball + 0xC0) as *const u8);
    if is_dismissal_code(code) {
        return;
    }

    let is_2d = *((sim + 0x58) as *const i32) != 0 && *((sim + 0x5C) as *const i32) != 0;
    let cur_runs = if is_2d || ball3d < 0x10000 {
        *((ball + 0x68) as *const i32)
    } else {
        *((ball3d + 0x88) as *const i32)
    };

    let target_runs: Option<i32> = match mode {
        1 if is_my_bat => Some(6),
        2 if is_my_bat => Some(4),
        3 if is_my_bat => {
            if cur_runs >= 4 {
                None
            } else if cur_runs > 0 {
                Some(if roll_pct() < 45 { 6 } else { 4 })
            } else if roll_pct() < 55 {
                Some(4)
            } else {
                None
            }
        }
        4 if is_my_bowl => Some(0),
        _ => None,
    };

    if let Some(r) = target_runs {
        *((ball + 0x68) as *mut i32) = r;
        *((ball + 0x80) as *mut i32) = 0;
        if ball3d >= 0x10000 {
            *((ball3d + 0x88) as *mut i32) = r;
        }
    }
}

unsafe extern "C" fn hk_sim_commit_ball(sim: usize, param_2: usize) {
    protect_never_out_delivery(sim);
    apply_match_ball_rules(sim);
    if let Some(orig) = TRAMP_SIM_COMMIT_BALL.get() {
        orig(sim, param_2);
    }
}

unsafe fn install_one<F: Copy>(target: usize, hook: *const (), slot: &OnceLock<F>) {
    match RawDetour::new(target as *const (), hook) {
        Ok(detour) => {
            let tramp: F = std::mem::transmute_copy(&detour.trampoline());
            let _ = slot.set(tramp);
            if let Err(e) = detour.enable() {
                diag::log_line(&format!("hook enable failed @ 0x{:X}: {:?}", target, e));
            } else {
                DETOURS.lock().unwrap().push(detour);
            }
        }
        Err(e) => {
            diag::log_line(&format!("hook create failed @ 0x{:X}: {:?}", target, e));
        }
    }
}

unsafe fn install_game_hooks() {
    if HOOKS_INSTALLED.swap(true, Ordering::SeqCst) {
        return;
    }
    let exe_base = GetModuleHandleA(std::ptr::null()) as usize;
    if exe_base == 0 {
        diag::log_line("install_game_hooks: exe_base == 0");
        return;
    }
    let _ = EXE_BASE.set(exe_base);
    diag::log_line(&format!("install_game_hooks: exe_base=0x{:X}", exe_base));
    let seed = (exe_base as u64) ^ 0xA5A5_5A5A_1357_2468;
    RNG_STATE.store(seed, Ordering::Relaxed);

    install_one(exe_base + (VA_GET_BAT_FORM - IMAGE_BASE), hk_get_bat_form as *const (), &TRAMP_BAT_FORM);
    install_one(exe_base + (VA_GET_BOWL_FORM - IMAGE_BASE), hk_get_bowl_form as *const (), &TRAMP_BOWL_FORM);
    install_one(exe_base + (VA_PLAYER_FITNESS - IMAGE_BASE), hk_get_fitness as *const (), &TRAMP_FITNESS);
    install_one(exe_base + (VA_TROPHY_ADD - IMAGE_BASE), hk_trophy_add as *const (), &TRAMP_TROPHY_ADD);
    install_one(exe_base + (VA_PLAYER_DTOR - IMAGE_BASE), hk_player_dtor as *const (), &TRAMP_PLAYER_DTOR);
    install_one(exe_base + (VA_PROFILE_REFRESH - IMAGE_BASE), hk_profile_refresh as *const (), &TRAMP_PROFILE_REFRESH);
    install_one(exe_base + (VA_PROFILE_STATS - IMAGE_BASE), hk_profile_stats as *const (), &TRAMP_PROFILE_STATS);
    install_one(exe_base + (VA_PROFILE_DTOR - IMAGE_BASE), hk_profile_dtor as *const (), &TRAMP_PROFILE_DTOR);
    install_one(exe_base + (VA_PLAYER_EDITOR_REFRESH - IMAGE_BASE), hk_player_editor_refresh as *const (), &TRAMP_PLAYER_EDITOR_REFRESH);
    install_one(exe_base + (VA_DB_LOAD_ALL - IMAGE_BASE), hk_db_load_all as *const (), &TRAMP_DB_LOAD_ALL);
    install_one(exe_base + (VA_TEAM_GET_BUDGET_REM - IMAGE_BASE), hk_get_budget_rem as *const (), &TRAMP_GET_BUDGET_REM);
    install_one(exe_base + (VA_TEAM_MAX_OVERSEAS_SQ - IMAGE_BASE), hk_overseas_sq as *const (), &TRAMP_OVERSEAS_SQ);
    install_one(exe_base + (VA_TEAM_MAX_OVERSEAS_XI - IMAGE_BASE), hk_overseas_xi as *const (), &TRAMP_OVERSEAS_XI);
    install_one(exe_base + (VA_TEAM_MAX_OVERSEAS_T20 - IMAGE_BASE), hk_overseas_t20 as *const (), &TRAMP_OVERSEAS_T20);
    install_one(exe_base + (VA_PLAYER_MAX_WORTH - IMAGE_BASE), hk_player_worth as *const (), &TRAMP_PLAYER_WORTH);
    install_one(exe_base + (VA_MATCH_DATA_SETUP - IMAGE_BASE), hk_match_setup as *const (), &TRAMP_MATCH_SETUP);
    install_one(exe_base + (VA_COND_INIT - IMAGE_BASE), hk_cond_init as *const (), &TRAMP_COND_INIT);
    install_one(exe_base + (VA_COND_COPY - IMAGE_BASE), hk_cond_copy as *const (), &TRAMP_COND_COPY);
    install_one(exe_base + (VA_COND_DTOR - IMAGE_BASE), hk_cond_dtor as *const (), &TRAMP_COND_DTOR);
    install_one(exe_base + (VA_SIM_BOWL_DELIVERY - IMAGE_BASE), hk_sim_bowl_delivery as *const (), &TRAMP_SIM_BOWL_DELIVERY);
    install_one(exe_base + (VA_SIM_COMMIT_BALL - IMAGE_BASE), hk_sim_commit_ball as *const (), &TRAMP_SIM_COMMIT_BALL);
    install_one(exe_base + (VA_SIM_CHECK_WICKET - IMAGE_BASE), hk_sim_check_wicket as *const (), &TRAMP_SIM_CHECK_WICKET);
    install_one(exe_base + (VA_TOSS_SCREEN_FLIP - IMAGE_BASE), hk_toss_flip as *const (), &TRAMP_TOSS_FLIP);
    install_one(exe_base + (VA_SET_INJURY_BAN - IMAGE_BASE), hk_set_injury as *const (), &TRAMP_SET_INJURY);
    install_one(exe_base + (VA_PLIST_CTOR - IMAGE_BASE), hk_plist_ctor as *const (), &TRAMP_PLIST_CTOR);
    install_one(exe_base + (VA_PLIST_DTOR - IMAGE_BASE), hk_plist_dtor as *const (), &TRAMP_PLIST_DTOR);
    install_one(exe_base + (VA_PLIST_POPULATE - IMAGE_BASE), hk_plist_populate as *const (), &TRAMP_PLIST_POPULATE);
    install_one(exe_base + (VA_PLIST_PLACEHOLDERS - IMAGE_BASE), hk_plist_placeholders as *const (), &TRAMP_PLIST_PLACEHOLDERS);
    sim::install_hooks(exe_base, install_one, install_one, install_one, install_one, install_one, install_one, install_one);
    install_one(exe_base + (VA_PLIST_ADD_ROW - IMAGE_BASE), hk_plist_add_row as *const (), &TRAMP_PLIST_ADD_ROW);
    install_one(exe_base + (VA_COACH_ASSIGN_SESSION - IMAGE_BASE), hk_coach_assign as *const (), &TRAMP_COACH_ASSIGN);
    let retire_hooks: [*const (); 6] = [
        hk_retire_0 as *const (),
        hk_retire_1 as *const (),
        hk_retire_2 as *const (),
        hk_retire_3 as *const (),
        hk_retire_4 as *const (),
        hk_retire_5 as *const (),
    ];
    for i in 0..6 {
        install_one(exe_base + (VA_PLAYER_RETIRE_BASE[i] - IMAGE_BASE), retire_hooks[i], &TRAMP_RETIRE[i]);
    }

    // Load persistent Never Out / Every Ball Wicket player flags at startup
    player::with_registry(|_| {});

    // Load persistent Career Logger flags at startup
    let (log_on, log_my_only) = logger::load_config_flags();
    MOD_LOGGER_ENABLED.store(log_on, Ordering::Relaxed);
    MOD_LOGGER_MY_ONLY.store(log_my_only, Ordering::Relaxed);
}

unsafe fn replace_loaded_players(entries: Vec<(usize, Option<String>)>) -> usize {
    let count = entries.len();
    player::with_registry(|reg| {
        let prof_p = reg.active_profile_player;
        reg.players.clear();
        for (p_ptr, name) in entries {
            reg.record_player(p_ptr, name);
        }
        if prof_p > 0x10000 && !reg.players.contains_key(&prof_p) {
            let name = player::read_first_name(prof_p);
            reg.record_player(prof_p, Some(name));
        }
        reg.sync_match_mod_flags();
    });
    count
}

pub(crate) unsafe fn load_team_squad_players(team_ptr: usize) -> usize {
    let Some(&base) = EXE_BASE.get() else {
        return 0;
    };
    let sq_count = player::get_i32(team_ptr, player::TEAM_OFF_SQUAD_COUNT);
    if sq_count <= 0 || sq_count > 120 {
        return 0;
    }
    let get_player: TeamGetSquadPlayerFn =
        std::mem::transmute(base + (VA_TEAM_GET_SQUAD_PLAYER - IMAGE_BASE));

    let mut entries = Vec::with_capacity(sq_count as usize);
    for i in 0..sq_count {
        let mut p_ptr: usize = 0;
        get_player(team_ptr, i, &mut p_ptr);
        if p_ptr > 0x10000 {
            let name = player::read_first_name(p_ptr);
            entries.push((p_ptr, Some(name)));
        }
    }
    replace_loaded_players(entries)
}

pub(crate) unsafe fn get_opponent_team() -> usize {
    let (t1, t2) = player::with_registry(|reg| (reg.match_t1, reg.match_t2));
    let my_teams = get_my_teams();
    if t1 > 0x10000 && !my_teams.contains(&t1) {
        t1
    } else if t2 > 0x10000 && !my_teams.contains(&t2) {
        t2
    } else {
        0
    }
}

unsafe fn get_active_db() -> usize {
    let cached = player::with_registry(|reg| reg.active_db);
    if cached > 0x10000 {
        return cached;
    }
    for t in get_my_teams() {
        if t > 0x10000 {
            let db = *((t + 0x2D8) as *const usize);
            if db > 0x10000 {
                player::with_registry(|reg| reg.active_db = db);
                return db;
            }
        }
    }
    0
}

pub(crate) unsafe fn search_all_db_players(query: &str, limit: usize) -> usize {
    let Some(&base) = EXE_BASE.get() else {
        return 0;
    };
    let db = get_active_db();
    if db <= 0x10000 {
        return 0;
    }
    let db_p = db + 0xE8;
    let total = *((db_p + 0x3C) as *const i32);
    let id_arr = *((db_p + 0x34) as *const *const u16);
    if total <= 0 || id_arr.is_null() || (id_arr as usize) <= 0x10000 {
        return 0;
    }

    let lookup: DbLookupPlayerFn =
        std::mem::transmute(base + (VA_DB_LOOKUP_PLAYER - IMAGE_BASE));
    let q_low = query.trim().to_lowercase();
    let cap = (total as usize).min(20000);
    let mut matched = Vec::with_capacity(limit);

    for i in 0..cap {
        let pid = *id_arr.add(i);
        let mut p_ptr: usize = 0;
        lookup(db_p, pid, &mut p_ptr);
        if p_ptr > 0x10000 {
            let name = player::read_first_name(p_ptr);
            if q_low.is_empty() || name.to_lowercase().contains(&q_low) {
                matched.push((p_ptr, Some(name)));
                if matched.len() >= limit {
                    break;
                }
            }
        }
    }

    replace_loaded_players(matched)
}

pub(crate) unsafe fn get_all_db_teams(ipl_mode: bool) -> Vec<player::TeamInfo> {
    let Some(&base) = EXE_BASE.get() else {
        return Vec::new();
    };
    let db = get_active_db();
    if db <= 0x10000 {
        return Vec::new();
    }
    let teams_db = db + 0x228;
    let lookup: unsafe extern "C" fn(usize, u16, *mut usize) -> i32 =
        std::mem::transmute(base + (0x1402E_1A40usize - IMAGE_BASE));
    let mut out = Vec::new();
    let mut seen = Vec::new();
    for tid in 1u16..=512u16 {
        let mut t_ptr: usize = 0;
        if lookup(teams_db, tid, &mut t_ptr) != 0 && t_ptr > 0x10000 && !seen.contains(&t_ptr) {
            seen.push(t_ptr);
            let info = classify_team(t_ptr);
            if info.squad_count > 0 && !info.name.is_empty() {
                out.push(info);
            }
        }
    }
    out.sort_by(|a, b| {
        let rank = |k: player::TeamKind| -> u8 {
            if ipl_mode {
                match k {
                    player::TeamKind::Ipl => 0,
                    player::TeamKind::FranchiseT20 => 1,
                    player::TeamKind::DomesticClub => 2,
                    player::TeamKind::International => 3,
                }
            } else {
                match k {
                    player::TeamKind::International => 0,
                    player::TeamKind::DomesticClub => 1,
                    player::TeamKind::Ipl => 2,
                    player::TeamKind::FranchiseT20 => 3,
                }
            }
        };
        rank(a.kind).cmp(&rank(b.kind)).then_with(|| a.name.cmp(&b.name))
    });
    out
}

pub(crate) unsafe fn load_custom_players_to_drawer(ptrs: &[usize]) -> usize {
    let entries: Vec<(usize, Option<String>)> = ptrs
        .iter()
        .copied()
        .filter(|&p| p > 0x10000)
        .map(|p| (p, Some(player::read_full_name(p))))
        .collect();
    replace_loaded_players(entries)
}

fn friendly_table_tag(tag: &str) -> &str {
    match tag {
        "dtContractPlayer" | "dtContractPlayerInfo" => "Contracts / Retention",
        "dtContractOtherOffer" | "dtContractOtherOffers" => "Other Offers",
        "dtTransferSquad" => "Auction / Transfer Pool",
        "dtTransferOffer" => "Transfer Offers",
        "dtTeamSelectionReserves" => "Selection Reserves",
        "dtTeamSelectionTeam" => "Selection XI",
        "dtTeamSelectionOpponent" => "Opponent XI",
        "dtPlayerAvgsPlayers" => "Averages / Domestic List",
        "dtPlayerAvgsTestTeam" => "National Pool",
        "dtClubInfoSquad" => "Club Squad",
        _ => tag,
    }
}

#[derive(Clone, Debug)]
pub(crate) struct ScreenListInfo {
    pub label: String,
    pub tag: String,
    pub mode: i32,
    pub team_ptr: usize,
    pub players: Vec<usize>,
    pub seq: u64,
}

/// Reads the live visible FDataRow items directly from an active GPlayersList* object.
/// Matches CC26's own row lookup (cc.c:178158 / cc.c:280558):
///   count = tbl->vtable[1](tbl)
///   row   = tbl->vtable[4](tbl, i)
///   ptr   = row->vtable[7](row, &hash("data"))
unsafe fn read_live_table_players(tbl_ptr: usize) -> Option<Vec<usize>> {
    if tbl_ptr <= 0x10000 {
        return None;
    }
    let Some(&base) = EXE_BASE.get() else {
        return None;
    };
    let vt = *(tbl_ptr as *const usize);
    if vt <= 0x10000 {
        return None;
    }
    type GetCountFn = unsafe extern "C" fn(usize) -> i32;
    type GetRowFn = unsafe extern "C" fn(usize, i32) -> usize;
    type RowGetPtrFn = unsafe extern "C" fn(usize, *const u32) -> usize;

    let get_count: GetCountFn = std::mem::transmute(*((vt + 0x08) as *const usize));
    let get_row: GetRowFn = std::mem::transmute(*((vt + 0x20) as *const usize));
    let str_hash: StrHashFn = std::mem::transmute(base + (VA_STR_HASH - IMAGE_BASE));
    let data_key = str_hash(b"data\0".as_ptr() as *const c_char);

    let count = get_count(tbl_ptr);
    if count < 0 || count > 4096 {
        return None;
    }
    let mut out = Vec::with_capacity(count as usize);
    let mut seen = std::collections::HashSet::with_capacity(count as usize);
    for i in 0..count {
        let row = get_row(tbl_ptr, i);
        if row <= 0x10000 {
            continue;
        }
        let r_vt = *(row as *const usize);
        if r_vt <= 0x10000 {
            continue;
        }
        let get_ptr: RowGetPtrFn = std::mem::transmute(*((r_vt + 0x38) as *const usize));
        let p_ptr = get_ptr(row, &data_key);
        if p_ptr > 0x10000 && player::read_player_id(p_ptr) != 0 && seen.insert(p_ptr) {
            out.push(p_ptr);
        }
    }
    Some(out)
}

pub(crate) unsafe fn get_screen_scout_lists() -> (u64, Vec<ScreenListInfo>) {
    let (active_ptr, reg_seq, snapshot): (usize, u64, Vec<(usize, player::ScreenTable)>) =
        player::with_registry(|reg| {
            let list = reg
                .screen_tables
                .iter()
                .map(|(&ptr, t)| (ptr, t.clone()))
                .collect();
            (reg.last_screen_table, reg.seq, list)
        });

    let mut tables: Vec<(usize, ScreenListInfo)> = Vec::new();
    for (ptr, t) in snapshot {
        // Read directly from the live in-memory FDataRow table so sorting, filtering,
        // round changes, and placeholder clears are reflected 1:1 with the game screen.
        let players = match read_live_table_players(ptr) {
            Some(live) => live,
            None => t.players.clone(),
        };
        if players.is_empty() {
            continue;
        }
        let mode = *((ptr + 0x340) as *const i32);
        let team_ptr = *((ptr + 0x350) as *const usize);
        tables.push((
            ptr,
            ScreenListInfo {
                label: friendly_table_tag(&t.tag).to_string(),
                tag: t.tag,
                mode,
                team_ptr,
                players,
                seq: t.seq,
            },
        ));
    }

    // Active / most-recently-populated screen table ALWAYS comes first (never merged with old screens).
    let rank = |ptr: usize, info: &ScreenListInfo| -> u8 {
        if ptr == active_ptr {
            0
        } else {
            match info.tag.as_str() {
                "dtTransferSquad" => 1,
                "dtContractPlayer" | "dtContractPlayerInfo" => 2,
                "dtContractOtherOffer" | "dtContractOtherOffers" => 3,
                "dtTransferOffer" => 4,
                "dtTeamSelectionReserves" => 5,
                "dtPlayerAvgsPlayers" => 6,
                "dtPlayerAvgsTestTeam" => 7,
                "dtTeamSelectionTeam" => 8,
                "dtClubInfoSquad" => 9,
                "dtTeamSelectionOpponent" => 11,
                _ => 10,
            }
        }
    };
    tables.sort_by(|(pa, a), (pb, b)| {
        rank(*pa, a)
            .cmp(&rank(*pb, b))
            .then_with(|| b.seq.cmp(&a.seq))
    });

    (reg_seq, tables.into_iter().map(|(_, info)| info).collect())
}

pub(crate) unsafe fn get_team_players_raw(team_ptr: usize) -> Vec<usize> {
    let mut out = Vec::new();
    let Some(&base) = EXE_BASE.get() else {
        return out;
    };
    if team_ptr <= 0x10000 {
        return out;
    }
    let sq_count = player::get_i32(team_ptr, player::TEAM_OFF_SQUAD_COUNT);
    if sq_count <= 0 || sq_count > 120 {
        return out;
    }
    let get_player: TeamGetSquadPlayerFn =
        std::mem::transmute(base + (VA_TEAM_GET_SQUAD_PLAYER - IMAGE_BASE));
    for i in 0..sq_count {
        let mut p_ptr: usize = 0;
        get_player(team_ptr, i, &mut p_ptr);
        if p_ptr > 0x10000 && !out.contains(&p_ptr) {
            out.push(p_ptr);
        }
    }
    out
}

fn is_ipl_team_name(name: &str) -> bool {
    matches!(
        name.trim(),
        "Mumbai"
            | "Chennai"
            | "Bangalore"
            | "Kolkata"
            | "Hyderabad"
            | "Delhi"
            | "Punjab"
            | "Rajasthan"
            | "Gujarat"
            | "Lucknow"
            | "Mumbai Indians"
            | "Chennai Super Kings"
            | "Royal Challengers Bengaluru"
            | "Kolkata Knight Riders"
            | "Sunrisers Hyderabad"
            | "Delhi Capitals"
            | "Punjab Kings"
            | "Rajasthan Royals"
            | "Gujarat Titans"
            | "Lucknow Super Giants"
    )
}

fn is_hundred_team_name(name: &str) -> bool {
    matches!(
        name.trim(),
        "Birmingham"
            | "London Blue"
            | "Manchester"
            | "Leeds"
            | "London Green"
            | "Southampton"
            | "Nottingham"
            | "Cardiff"
    )
}

pub(crate) unsafe fn classify_team(team_ptr: usize) -> player::TeamInfo {
    if team_ptr <= 0x10000 {
        return player::TeamInfo {
            ptr: 0,
            name: String::new(),
            squad_count: 0,
            team_id: 0,
            kind: player::TeamKind::DomesticClub,
            budget_rem: 0,
            max_ov_xi: 0,
            max_ov_sq: 0,
        };
    }
    let raw_name = player::read_cstring_a(team_ptr + player::TEAM_OFF_NAME_CSTR);
    let sq = player::get_i32(team_ptr, player::TEAM_OFF_SQUAD_COUNT);
    let id_a = *((team_ptr + player::TEAM_OFF_ID) as *const i16);
    let id_b = *((team_ptr + player::TEAM_OFF_ALT_ID) as *const i16);
    let team_id = if id_a != id_b && id_b > 0 { id_b } else { id_a };
    let Some(&base) = EXE_BASE.get() else {
        return player::TeamInfo {
            ptr: team_ptr,
            name: raw_name,
            squad_count: sq,
            team_id,
            kind: player::TeamKind::DomesticClub,
            budget_rem: 0,
            max_ov_xi: 0,
            max_ov_sq: 0,
        };
    };
    let is_club_fn: TeamGetI32Fn = std::mem::transmute(base + (VA_TEAM_IS_CLUB - IMAGE_BASE));
    let is_fran_fn: TeamGetI32Fn = std::mem::transmute(base + (VA_TEAM_IS_FRANCHISE - IMAGE_BASE));
    let comp_fn: TeamCompIdFn = std::mem::transmute(base + (VA_TEAM_COMP_ID - IMAGE_BASE));

    let is_club = is_club_fn(team_ptr) != 0;
    let is_fran = is_fran_fn(team_ptr) != 0;
    let comp_id = comp_fn(team_ptr);

    let kind = if is_ipl_team_name(&raw_name)
        || (is_fran && comp_id == 2 && !is_hundred_team_name(&raw_name))
    {
        player::TeamKind::Ipl
    } else if is_fran {
        player::TeamKind::FranchiseT20
    } else if is_club {
        player::TeamKind::DomesticClub
    } else {
        player::TeamKind::International
    };

    let budget_rem = TRAMP_GET_BUDGET_REM.get().map_or(0, |f| f(team_ptr));
    let max_ov_xi = TRAMP_OVERSEAS_XI.get().map_or(0, |f| f(team_ptr, 0));
    let max_ov_sq = TRAMP_OVERSEAS_SQ.get().map_or(0, |f| f(team_ptr, 0));

    let name = if !raw_name.is_empty() {
        raw_name
    } else {
        format!("Team #{}", team_id)
    };

    player::TeamInfo {
        ptr: team_ptr,
        name,
        squad_count: sq,
        team_id,
        kind,
        budget_rem,
        max_ov_xi,
        max_ov_sq,
    }
}

pub(crate) unsafe fn get_my_teams_info() -> Vec<player::TeamInfo> {
    get_my_teams().into_iter().map(|t| classify_team(t)).collect()
}

pub(crate) unsafe fn get_domestic_db_prospects(
    ipl_mode: bool,
    intl_team_ptr: usize,
    max_results: usize,
) -> Vec<usize> {
    let mut out = Vec::new();
    let Some(&base) = EXE_BASE.get() else {
        return out;
    };
    let db = get_active_db();
    if db <= 0x10000 {
        return out;
    }
    let db_p = db + 0xE8;
    let total = *((db_p + 0x3C) as *const i32);
    let id_arr = *((db_p + 0x34) as *const *const u16);
    if total <= 0 || id_arr.is_null() || (id_arr as usize) <= 0x10000 {
        return out;
    }
    let lookup: DbLookupPlayerFn =
        std::mem::transmute(base + (VA_DB_LOOKUP_PLAYER - IMAGE_BASE));
    let get_elig: PlayerEligIdFn =
        std::mem::transmute(base + (VA_PLAYER_ELIG_ID - IMAGE_BASE));
    let get_ovs: PlayerOvsCompFn =
        std::mem::transmute(base + (VA_PLAYER_IS_OVS_COMP - IMAGE_BASE));
    let get_age: PlayerAgeFn = std::mem::transmute(base + (VA_PLAYER_AGE - IMAGE_BASE));

    let target_nat: u16 = if !ipl_mode && intl_team_ptr > 0x10000 {
        let info = classify_team(intl_team_ptr);
        if info.kind == player::TeamKind::International {
            info.team_id.max(0) as u16
        } else {
            0
        }
    } else {
        0
    };

    let scan_cap = (total as usize).min(6000);
    let mut fallback = Vec::new();
    for i in 0..scan_cap {
        let pid = *id_arr.add(i);
        let mut p_ptr: usize = 0;
        lookup(db_p, pid, &mut p_ptr);
        if p_ptr <= 0x10000 {
            continue;
        }
        let age = get_age(p_ptr);
        if age < 16 || age > 42 {
            continue;
        }
        if !ipl_mode && target_nat != 0 {
            let p_nat = *((p_ptr + player::OFF_NATIONALITY) as *const u16);
            let p_elig = get_elig(p_ptr);
            if p_nat == target_nat || p_elig == target_nat {
                out.push(p_ptr);
                if out.len() >= max_results {
                    break;
                }
            }
        } else if ipl_mode {
            // In IPL auction pool, prioritize Indian local players + top stars (avoid bloating past cap)
            let is_ovs = get_ovs(p_ptr, 2) != 0;
            if !is_ovs {
                out.push(p_ptr);
            } else if fallback.len() < max_results / 2 {
                fallback.push(p_ptr);
            }
            if out.len() >= max_results {
                break;
            }
        } else {
            out.push(p_ptr);
            if out.len() >= max_results {
                break;
            }
        }
    }
    if ipl_mode {
        for p in fallback {
            if out.len() >= max_results {
                break;
            }
            if !out.contains(&p) {
                out.push(p);
            }
        }
    }
    out
}

#[inline]
fn bowl_q12_to_score(q12: i32) -> f32 {
    let raw = (q12.max(0x8000) as f32) / 4096.0;
    ((105.0 - raw) * 1.15).clamp(0.0, 200.0)
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct PlayerSnapshotAttrs {
    pub age: i32,
    pub bat_cur: i32,
    pub bat_peak: i32,
    pub bowl_cur: i32,
    pub bowl_peak: i32,
    pub fit_pct: i32,
    pub bat_form: i32,
    pub bowl_form: i32,
    pub growth_tier: u8,
}

pub(crate) unsafe fn read_player_snapshot_attrs(p_ptr: usize) -> Option<PlayerSnapshotAttrs> {
    if p_ptr <= 0x10000 {
        return None;
    }
    let &base = EXE_BASE.get()?;
    let get_age: PlayerAgeFn = std::mem::transmute(base + (VA_PLAYER_AGE - IMAGE_BASE));
    let get_cur_bat: PlayerCurSkillFn = std::mem::transmute(base + (VA_PLAYER_CUR_BAT - IMAGE_BASE));
    let get_peak_bat: PlayerProjSkillFn = std::mem::transmute(base + (VA_PLAYER_PEAK_BAT - IMAGE_BASE));
    let get_cur_bowl: PlayerCurSkillFn = std::mem::transmute(base + (VA_PLAYER_CUR_BOWL - IMAGE_BASE));
    let get_peak_bowl: PlayerProjSkillFn = std::mem::transmute(base + (VA_PLAYER_PEAK_BOWL - IMAGE_BASE));

    let age = get_age(p_ptr).clamp(15, 60);
    let flags = *((p_ptr + player::OFF_FLAGS) as *const u32);
    let mut cur_bat_q = 0i32;
    get_cur_bat(p_ptr, &mut cur_bat_q);
    let mut cur_bowl_q = 0i32;
    get_cur_bowl(p_ptr, &mut cur_bowl_q);

    let mut peak_bat_q = 0u32;
    let mut peak_bowl_q = 0u32;
    if age < 27 {
        get_peak_bat(p_ptr, &mut peak_bat_q, 27);
        get_peak_bowl(p_ptr, &mut peak_bowl_q, 27);
    } else {
        peak_bat_q = cur_bat_q.max(0) as u32;
        peak_bowl_q = cur_bowl_q.max(0) as u32;
    }

    let bat_cur = (cur_bat_q.max(0) as f32 / 4096.0).round() as i32;
    let mut bat_peak = ((peak_bat_q as i32).max(0) as f32 / 4096.0).round() as i32;
    let bowl_cur = bowl_q12_to_score(cur_bowl_q).round() as i32;
    let mut bowl_peak = bowl_q12_to_score(peak_bowl_q as i32).round() as i32;
    if (flags & 8) != 0 || age >= 27 {
        bat_peak = bat_peak.max(bat_cur);
        bowl_peak = bowl_peak.max(bowl_cur);
    }

    Some(PlayerSnapshotAttrs {
        age,
        bat_cur,
        bat_peak,
        bowl_cur,
        bowl_peak,
        fit_pct: player::get_scaled_bitfield_pct(p_ptr, player::OFF_FITNESS_BITS, 11, 0x7FF),
        bat_form: player::get_form_pct(p_ptr, player::OFF_BAT_FORM),
        bowl_form: player::get_form_pct(p_ptr, player::OFF_BOWL_FORM),
        growth_tier: player::get_raw_bits(p_ptr, player::OFF_PRODIGY_TRAIT, 0, 0x7) as u8,
    })
}

pub(crate) unsafe fn read_player_worth(p_ptr: usize, comp: u32, is_t20: i32) -> i32 {
    if p_ptr <= 0x10000 {
        return 0;
    }
    TRAMP_PLAYER_WORTH.get().map_or(0, |f| f(p_ptr, comp, is_t20))
}

#[derive(Clone, Debug)]
pub(crate) struct IplTeamNeeds {
    pub squad_ptrs: std::collections::HashSet<usize>,
    pub wk: usize,
    pub ar: usize,
    pub ovs: usize,
    pub need_wk: usize,
    pub need_bat: usize,
    pub need_ar: usize,
    pub need_pace: usize,
    pub need_spin: usize,
    pub max_ovs_sq: usize,
    pub summary: String,
}

#[derive(Clone, Debug)]
pub(crate) struct IplAdvice {
    pub report: player::ScoutReport,
    pub in_my_squad: bool,
    pub role_bucket: &'static str,
    pub worth: i32,
    pub fit_score: i32,
    pub action: &'static str,
    pub reason: String,
}

fn role_bucket_of(r: &player::ScoutReport) -> &'static str {
    if r.is_keeper {
        "WK"
    } else if r.is_ar {
        "AR"
    } else if r.is_bowl {
        if r.role_label.contains("Spin") {
            "SPIN"
        } else {
            "PACE"
        }
    } else {
        "BAT"
    }
}

pub(crate) unsafe fn analyze_ipl_team_needs(team_ptr: usize) -> IplTeamNeeds {
    let squad_raw = get_team_players_raw(team_ptr);
    let squad_ptrs: std::collections::HashSet<usize> = squad_raw.iter().copied().filter(|&p| p > 0x10000).collect();
    let reps = evaluate_scout_list(&squad_raw, true, 0, team_ptr);
    let (mut wk, mut bat, mut ar, mut pace, mut spin, mut ovs) = (0, 0, 0, 0, 0, 0);
    for r in &reps {
        if r.is_overseas {
            ovs += 1;
        }
        match role_bucket_of(r) {
            "WK" => wk += 1,
            "AR" => ar += 1,
            "SPIN" => spin += 1,
            "PACE" => pace += 1,
            _ => bat += 1,
        }
    }
    // Balanced 18-man T20/IPL squad targets: 2 WK, 6 BAT, 3 AR, 4 PACE, 3 SPIN
    let need_wk = 2usize.saturating_sub(wk);
    let need_bat = 6usize.saturating_sub(bat);
    let need_ar = 3usize.saturating_sub(ar);
    let need_pace = 4usize.saturating_sub(pace);
    let need_spin = 3usize.saturating_sub(spin);
    let max_ovs_sq = if MOD_UNLIMITED_OVERSEAS.load(Ordering::Relaxed) {
        18
    } else {
        6
    };
    let budget_rem = if team_ptr > 0x10000 {
        let info = classify_team(team_ptr);
        info.budget_rem
    } else {
        0
    };
    let purse_str = if budget_rem >= 1_000_000 {
        format!(" • Purse {:.1}M", budget_rem as f32 / 1_000_000.0)
    } else if budget_rem >= 1_000 {
        format!(" • Purse {}k", budget_rem / 1_000)
    } else {
        String::new()
    };

    let mut gaps = Vec::new();
    if need_wk > 0 { gaps.push(format!("+{} WK", need_wk)); }
    if need_bat > 0 { gaps.push(format!("+{} BAT", need_bat)); }
    if need_ar > 0 { gaps.push(format!("+{} AR", need_ar)); }
    if need_pace > 0 { gaps.push(format!("+{} PACE", need_pace)); }
    if need_spin > 0 { gaps.push(format!("+{} SPIN", need_spin)); }

    let summary = if gaps.is_empty() {
        format!("SQ {} • Balanced! (OVS {}/{}){}", reps.len(), ovs, max_ovs_sq, purse_str)
    } else {
        format!("SQ {} • Need: {}  (OVS {}/{}){}", reps.len(), gaps.join(" • "), ovs, max_ovs_sq, purse_str)
    };

    IplTeamNeeds {
        squad_ptrs,
        wk,
        ar,
        ovs,
        need_wk,
        need_bat,
        need_ar,
        need_pace,
        need_spin,
        max_ovs_sq,
        summary,
    }
}

pub(crate) unsafe fn build_ipl_advice_list(
    reports: &[player::ScoutReport],
    needs: &IplTeamNeeds,
    retain_view: bool,
) -> Vec<IplAdvice> {
    let mut out = Vec::with_capacity(reports.len());
    for r in reports {
        let in_my_squad = needs.squad_ptrs.contains(&r.ptr);
        let bucket = role_bucket_of(r);
        let worth = read_player_worth(r.ptr, 0, 1).max(0);

        let gap = match bucket {
            "WK" => needs.need_wk,
            "AR" => needs.need_ar,
            "PACE" => needs.need_pace,
            "SPIN" => needs.need_spin,
            _ => needs.need_bat,
        };

        let mut bonus = 0i32;
        let mut reason_parts: Vec<String> = Vec::new();
        if gap > 0 {
            let b = match bucket {
                "WK" => 14,
                "AR" | "PACE" | "SPIN" => 10,
                _ => 6,
            };
            bonus += b;
            reason_parts.push(format!("Fills {} gap", bucket));
        }
        if !r.is_overseas {
            bonus += 5;
        } else if needs.ovs >= needs.max_ovs_sq {
            bonus -= 10;
            reason_parts.push("OVS cap full".to_string());
        } else if r.peak_ovr < 72 {
            bonus -= 6;
            reason_parts.push("Weak OVS slot".to_string());
        }
        if r.age <= 23 && r.peak_ovr >= 72 {
            bonus += 6;
            reason_parts.push("Young upside".to_string());
        } else if r.age >= 33 && r.cur_ovr < 74 {
            bonus -= 6;
            reason_parts.push("Aging".to_string());
        }
        if r.injured {
            bonus -= 8;
            reason_parts.push("Injured".to_string());
        }

        let fit_score = (r.invest_score + bonus).clamp(0, 125);

        let action = if retain_view || in_my_squad {
            // Retention decision for players currently in your squad (or on contract renewal screen)
            let is_scarce = (bucket == "WK" && needs.wk <= 2) || (bucket == "AR" && needs.ar <= 2);
            if r.injured && r.cur_ovr < 72 {
                "LET GO"
            } else if r.is_overseas && (r.peak_ovr < 72 || (needs.ovs > needs.max_ovs_sq && r.cur_ovr < 76)) {
                "LET GO"
            } else if r.cur_ovr >= 75 || (r.age <= 24 && r.peak_ovr >= 76) || (is_scarce && r.peak_ovr >= 70) {
                "RETAIN"
            } else if r.peak_ovr >= 69 || (!r.is_overseas && r.cur_ovr >= 66) {
                "RTM / BID"
            } else {
                "LET GO"
            }
        } else {
            // Auction round / Target decision
            if r.is_overseas && (needs.ovs >= needs.max_ovs_sq && !MOD_UNLIMITED_OVERSEAS.load(Ordering::Relaxed)) {
                "SKIP"
            } else if gap > 0 && (r.cur_ovr >= 72 || r.peak_ovr >= 76) && (!r.is_overseas || r.peak_ovr >= 76) {
                "MUST BUY"
            } else if fit_score >= 76 || (gap > 0 && r.peak_ovr >= 70) {
                "TARGET"
            } else if (!r.is_overseas && r.age <= 24 && r.peak_ovr >= 68) || r.peak_ovr >= 71 {
                "VALUE"
            } else {
                "SKIP"
            }
        };

        if reason_parts.is_empty() {
            let tag = match action {
                "RETAIN" => format!("Core {} • Peak {}", bucket, r.peak_ovr),
                "RTM / BID" => format!("Buy back if cheap • Peak {}", r.peak_ovr),
                "LET GO" => format!("Replace in auction • Peak {}", r.peak_ovr),
                "MUST BUY" => format!("Urgent {} • Now {}", bucket, r.cur_ovr),
                "TARGET" => format!("Strong {} fit • Peak {}", bucket, r.peak_ovr),
                "VALUE" => format!("Budget {} • Age {}", bucket, r.age),
                _ => format!("Low fit • {}", if r.is_overseas { "OVS slot" } else { "depth" }),
            };
            reason_parts.push(tag);
        } else {
            reason_parts.push(format!("Peak {}", r.peak_ovr));
        }

        out.push(IplAdvice {
            report: r.clone(),
            in_my_squad,
            role_bucket: bucket,
            worth,
            fit_score,
            action,
            reason: reason_parts.join(" • "),
        });
    }
    out
}

pub(crate) unsafe fn evaluate_scout_list(
    ptrs: &[usize],
    ipl_mode: bool,
    intl_format: u8,
    active_team_ptr: usize,
) -> Vec<player::ScoutReport> {
    let Some(&base) = EXE_BASE.get() else {
        return Vec::new();
    };
    let get_age: PlayerAgeFn = std::mem::transmute(base + (VA_PLAYER_AGE - IMAGE_BASE));
    let get_cur_bat: PlayerCurSkillFn = std::mem::transmute(base + (VA_PLAYER_CUR_BAT - IMAGE_BASE));
    let get_peak_bat: PlayerProjSkillFn = std::mem::transmute(base + (VA_PLAYER_PEAK_BAT - IMAGE_BASE));
    let get_cur_bowl: PlayerCurSkillFn = std::mem::transmute(base + (VA_PLAYER_CUR_BOWL - IMAGE_BASE));
    let get_peak_bowl: PlayerProjSkillFn = std::mem::transmute(base + (VA_PLAYER_PEAK_BOWL - IMAGE_BASE));
    let get_ovs: PlayerOvsCompFn = std::mem::transmute(base + (VA_PLAYER_IS_OVS_COMP - IMAGE_BASE));
    let get_elig: PlayerEligIdFn = std::mem::transmute(base + (VA_PLAYER_ELIG_ID - IMAGE_BASE));

    let intl_nat: u16 = if !ipl_mode && active_team_ptr > 0x10000 {
        let info = classify_team(active_team_ptr);
        if info.kind == player::TeamKind::International {
            info.team_id.max(0) as u16
        } else {
            0
        }
    } else {
        0
    };

    let mut reports = Vec::with_capacity(ptrs.len());
    for &p_ptr in ptrs {
        if p_ptr <= 0x10000 {
            continue;
        }
        let name = player::read_full_name(p_ptr);
        let age = get_age(p_ptr).clamp(15, 60);
        let flags = *((p_ptr + player::OFF_FLAGS) as *const u32);
        let mut cur_bat_q = 0i32;
        get_cur_bat(p_ptr, &mut cur_bat_q);
        let mut cur_bowl_q = 0i32;
        get_cur_bowl(p_ptr, &mut cur_bowl_q);

        let mut peak_bat_q = 0u32;
        let mut peak_bowl_q = 0u32;
        if age < 27 {
            get_peak_bat(p_ptr, &mut peak_bat_q, 27);
            get_peak_bowl(p_ptr, &mut peak_bowl_q, 27);
        } else {
            peak_bat_q = cur_bat_q.max(0) as u32;
            peak_bowl_q = cur_bowl_q.max(0) as u32;
        }

        let bat_cur_f = (cur_bat_q.max(0) as f32 / 4096.0).round();
        let mut bat_peak_f = ((peak_bat_q as i32).max(0) as f32 / 4096.0).round();
        let bowl_cur_f = bowl_q12_to_score(cur_bowl_q).round();
        let mut bowl_peak_f = bowl_q12_to_score(peak_bowl_q as i32).round();

        if (flags & 8) != 0 || age >= 27 {
            bat_peak_f = bat_peak_f.max(bat_cur_f);
            bowl_peak_f = bowl_peak_f.max(bowl_cur_f);
        }

        let bat_cur = bat_cur_f as i32;
        let bat_peak = bat_peak_f as i32;
        let bowl_cur = bowl_cur_f as i32;
        let bowl_peak = bowl_peak_f as i32;

        let main_cur = bat_cur.max(bowl_cur);
        let sec_cur = bat_cur.min(bowl_cur);
        let cur_ovr = main_cur + if sec_cur >= 52 { ((sec_cur - 45) as f32 * 0.30) as i32 } else { 0 };

        let main_peak = bat_peak.max(bowl_peak);
        let sec_peak = bat_peak.min(bowl_peak);
        let peak_ovr = main_peak + if sec_peak >= 52 { ((sec_peak - 45) as f32 * 0.30) as i32 } else { 0 };
        let upside = (peak_ovr - cur_ovr).max(0);

        let is_keeper = player::is_keeper(p_ptr);
        let fc_ord = player::get_raw_bits(p_ptr, player::OFF_BAT_ORDER, 0, 0x7);
        let bowl_flags = *((p_ptr + player::OFF_BOWL_TRAIT_FLAGS) as *const u32);
        let bowl_style = (bowl_flags >> 11) & 7;
        let is_spin = bowl_style <= 1;

        let mut is_bat = false;
        let mut is_bowl = false;
        let mut is_ar = false;
        let role_label = if is_keeper {
            is_bat = true;
            "Wicketkeeper".to_string()
        } else if bat_peak >= 56 && bowl_peak >= 56 {
            is_ar = true;
            is_bat = true;
            is_bowl = true;
            if is_spin { "AR (Spin)".to_string() } else { "AR (Pace)".to_string() }
        } else if bowl_peak > bat_peak + 8 || fc_ord == 3 {
            is_bowl = true;
            if is_spin { "Spinner".to_string() } else { "Pace Bwl".to_string() }
        } else {
            is_bat = true;
            if fc_ord == 0 { "Opener".to_string() } else { "Batsman".to_string() }
        };

        let is_overseas = if ipl_mode {
            get_ovs(p_ptr, 2) != 0
        } else if intl_nat != 0 {
            let p_nat = *((p_ptr + player::OFF_NATIONALITY) as *const u16);
            let p_elig = get_elig(p_ptr);
            p_nat != intl_nat && p_elig != intl_nat
        } else {
            false
        };

        let growth_tier = player::get_raw_bits(p_ptr, player::OFF_PRODIGY_TRAIT, 0, 0x7) as u8;
        let field_pct = player::get_stat_pct(p_ptr, player::OFF_FIELDING);
        let fit_pct = player::get_scaled_bitfield_pct(p_ptr, player::OFF_FITNESS_BITS, 11, 0x7FF);
        let bat_form = player::get_form_pct(p_ptr, player::OFF_BAT_FORM);
        let bowl_form = player::get_form_pct(p_ptr, player::OFF_BOWL_FORM);
        let injured = player::is_injured_or_banned(p_ptr);

        let (invest_score, verdict) = if ipl_mode {
            // IPL T20 & Auction Valuation: rewards Indian local value, T20 AR/WK versatility, fielding & form
            let mut sc = (cur_ovr as f32 * 0.45) + (peak_ovr as f32 * 0.45);
            if age <= 21 {
                sc += if peak_ovr >= 68 { 13.0 } else { 7.0 };
            } else if age <= 24 {
                sc += 8.0;
            } else if age <= 28 {
                sc += 4.0;
            } else if age >= 35 {
                sc -= ((age - 34) * 4) as f32;
            }
            if !is_overseas {
                sc += 6.0; // Saves an overseas XI slot!
            } else if cur_ovr < 68 && peak_ovr < 72 {
                sc -= 6.0; // Poor value for a precious OVS slot
            }
            if is_ar {
                sc += 6.0;
            } else if is_keeper && bat_peak >= 56 {
                sc += 5.0;
            }
            if growth_tier == 4 {
                sc += 5.0;
            } else if growth_tier == 1 {
                sc += 2.5;
            }
            if field_pct >= 74 {
                sc += 3.0;
            }
            if bat_form.max(bowl_form) >= 65 {
                sc += 3.0;
            }
            if injured {
                sc -= 5.0;
            }
            let final_sc = sc.round().clamp(1.0, 130.0) as i32;
            let v = if is_overseas {
                if final_sc >= 82 || cur_ovr >= 78 {
                    "MARQUEE"
                } else if final_sc >= 72 {
                    "XI STARTER"
                } else if final_sc >= 62 {
                    "BACKUP OVS"
                } else {
                    "SKIP OVS"
                }
            } else if age <= 23 && peak_ovr >= 70 {
                "LOCAL GEM"
            } else if final_sc >= 78 {
                "MARQUEE"
            } else if final_sc >= 68 {
                "STEAL BUY"
            } else if final_sc >= 58 {
                "XI STARTER"
            } else {
                "SQUAD"
            };
            (final_sc, v)
        } else {
            // International Selection Mode (0=All, 1=Test/FC, 2=ODI, 3=T20I)
            let (w_cur, w_peak, frm_w, fit_w) = match intl_format {
                1 => (0.42f32, 0.50f32, 1.5f32, 4.0f32), // Test/FC: class + stamina
                2 => (0.48, 0.44, 2.5, 2.5),             // ODI: balanced
                3 => (0.50, 0.40, 4.5, 2.0),             // T20I: hot form + impact
                _ => (0.30, 0.62, 2.0, 2.0),             // Balanced National Future+Now
            };
            let mut sc = (cur_ovr as f32 * w_cur) + (peak_ovr as f32 * w_peak);
            if age <= 20 {
                sc += if peak_ovr >= 70 { 15.0 } else { 8.0 };
            } else if age <= 23 {
                sc += if peak_ovr >= 68 { 10.0 } else { 5.0 };
            } else if age <= 27 {
                sc += 4.0;
            } else if age >= 33 {
                sc -= ((age - 32) * 3) as f32;
            }
            if growth_tier == 4 {
                sc += 6.0;
            } else if growth_tier == 1 {
                sc += 3.0;
            }
            if is_ar || (is_keeper && bat_peak >= 58) {
                sc += if intl_format == 3 { 5.5 } else { 4.0 };
            }
            if fit_pct >= 75 {
                sc += fit_w;
            }
            if field_pct >= 72 {
                sc += 2.0;
            }
            if bat_form.max(bowl_form) >= 65 {
                sc += frm_w;
            }
            if injured {
                sc -= 4.0;
            }
            if is_overseas {
                sc -= 20.0; // Not eligible for this nation!
            }
            let final_sc = sc.round().clamp(1.0, 130.0) as i32;
            let v = if is_overseas {
                "INELIG"
            } else if (age <= 22 && peak_ovr >= 74 && (upside >= 7 || growth_tier == 4))
                || (age <= 21 && peak_ovr >= 78)
            {
                "WONDERKID"
            } else if cur_ovr >= 75 {
                "XI LOCK"
            } else if final_sc >= 74 && age <= 27 {
                "CALL UP!"
            } else if final_sc >= 64 {
                "CONTENDER"
            } else if age <= 22 && peak_ovr >= 66 {
                "FUTURE"
            } else {
                "DROP"
            };
            (final_sc, v)
        };

        reports.push(player::ScoutReport {
            ptr: p_ptr,
            name,
            age,
            role_label,
            is_bat,
            is_bowl,
            is_ar,
            is_keeper,
            is_overseas,
            bat_cur,
            bat_peak,
            bowl_cur,
            bowl_peak,
            cur_ovr,
            peak_ovr,
            invest_score,
            fit_pct,
            bat_form,
            bowl_form,
            injured,
            verdict,
        });
    }
    reports
}

pub(crate) unsafe fn ensure_unlimited_training_sessions(team_ptr: usize) {
    if team_ptr <= 0x10000 {
        return;
    }
    let Some(&base) = EXE_BASE.get() else {
        return;
    };
    let set_sessions: StaffSetSessionsFn =
        std::mem::transmute(base + (VA_COACH_SET_SESSIONS - IMAGE_BASE));
    for va in [VA_TEAM_GET_COACH_OBJ, VA_TEAM_GET_FIELD_OBJ, VA_TEAM_GET_PHYSIO_OBJ] {
        let get_obj: TeamGetStaffObjFn = std::mem::transmute(base + (va - IMAGE_BASE));
        let mut obj_ptr: usize = 0;
        get_obj(team_ptr, &mut obj_ptr);
        if obj_ptr > 0x10000 {
            set_sessions(obj_ptr, 10);
        }
    }
}

unsafe fn choose_nuanced_plan(r: &player::ScoutReport, style: u8) -> (player::TrainingKind, String) {
    let field_pct = player::get_stat_pct(r.ptr, player::OFF_FIELDING);
    let fit_thresh = if style == 2 { 85 } else { 75 };
    if r.injured || r.fit_pct < fit_thresh {
        let why = if r.injured {
            "Injured/Recovery".to_string()
        } else {
            format!("Low Fitness ({}%)", r.fit_pct)
        };
        return (player::TrainingKind::Physio, why);
    }

    if r.is_keeper {
        if field_pct < 82 {
            return (player::TrainingKind::Wicketkeeping, format!("WK Drill ({}%)", field_pct));
        } else if r.bat_cur < r.bat_peak && r.age <= 26 {
            return (player::TrainingKind::BatGeneral, "WK Bat Growth".to_string());
        } else {
            return (player::TrainingKind::BatTechnique, "WK Bat Tech".to_string());
        }
    }

    if r.is_ar {
        let bat_gap = r.bat_peak - r.bat_cur;
        let bowl_gap = r.bowl_peak - r.bowl_cur;
        if style == 3 && field_pct < 76 {
            return (player::TrainingKind::Fielding, format!("T20 Field ({}%)", field_pct));
        }
        if r.bat_cur + 5 < r.bowl_cur || (bat_gap > bowl_gap + 3 && r.age <= 25) {
            if r.age <= 25 && r.bat_cur < r.bat_peak {
                return (player::TrainingKind::BatGeneral, "AR Balance Bat".to_string());
            }
            return (player::TrainingKind::BatTechnique, "AR Bat Tech".to_string());
        }
        if r.bowl_cur + 5 < r.bat_cur || (bowl_gap > bat_gap + 3 && r.age <= 25) {
            if r.age <= 25 && r.bowl_cur < r.bowl_peak {
                return (player::TrainingKind::BowlGeneral, "AR Balance Bowl".to_string());
            }
            return (player::TrainingKind::BowlTechnique, "AR Bowl Tech".to_string());
        }
        if r.age <= 24 {
            return (player::TrainingKind::BatGeneral, "AR Youth Build".to_string());
        }
        return (player::TrainingKind::BowlTechnique, "AR Strike Ctrl".to_string());
    }

    if r.is_bowl {
        if style == 3 && field_pct < 70 {
            return (player::TrainingKind::Fielding, format!("T20 Field ({}%)", field_pct));
        }
        if r.age <= 24 || r.bowl_cur + 4 < r.bowl_peak || style == 1 {
            return (player::TrainingKind::BowlGeneral, "Grow Bowl Skill".to_string());
        }
        return (player::TrainingKind::BowlTechnique, "Refine Bowl Tech".to_string());
    }

    // Pure Batsman
    let fld_target = if style == 3 { 78 } else { 72 };
    if field_pct < fld_target && r.age >= 24 && r.bat_cur >= r.bat_peak {
        return (player::TrainingKind::Fielding, format!("Sharpen Field ({}%)", field_pct));
    }
    if r.age <= 24 || r.bat_cur + 4 < r.bat_peak || style == 1 {
        return (player::TrainingKind::BatGeneral, "Grow Bat Skill".to_string());
    }
    (player::TrainingKind::BatTechnique, "Refine Bat Tech".to_string())
}

pub(crate) unsafe fn get_squad_training_plans(team_ptr: usize, style: u8) -> Vec<player::TrainingPlan> {
    let ptrs = get_team_players_raw(team_ptr);
    if ptrs.is_empty() {
        return Vec::new();
    }
    let reports = evaluate_scout_list(&ptrs, false, 0, team_ptr);
    let mut out = Vec::with_capacity(reports.len());
    for r in reports {
        let active_kind = player::read_active_training(r.ptr);
        let (recommended_kind, reason) = choose_nuanced_plan(&r, style);
        let field_pct = player::get_stat_pct(r.ptr, player::OFF_FIELDING);
        out.push(player::TrainingPlan {
            ptr: r.ptr,
            name: r.name,
            age: r.age,
            role_label: r.role_label,
            active_kind,
            recommended_kind,
            reason,
            fit_pct: r.fit_pct,
            field_pct,
            bat_cur: r.bat_cur,
            bowl_cur: r.bowl_cur,
        });
    }
    out
}

pub(crate) unsafe fn assign_player_training(
    team_ptr: usize,
    player_ptr: usize,
    kind: player::TrainingKind,
) {
    if team_ptr <= 0x10000 || player_ptr <= 0x10000 {
        return;
    }
    let Some(&base) = EXE_BASE.get() else {
        return;
    };
    let get_coach: TeamGetStaffObjFn = std::mem::transmute(base + (VA_TEAM_GET_COACH_OBJ - IMAGE_BASE));
    let get_field: TeamGetStaffObjFn = std::mem::transmute(base + (VA_TEAM_GET_FIELD_OBJ - IMAGE_BASE));
    let get_phys: TeamGetStaffObjFn = std::mem::transmute(base + (VA_TEAM_GET_PHYSIO_OBJ - IMAGE_BASE));

    let mut coach_obj = 0usize;
    let mut field_obj = 0usize;
    let mut phys_obj = 0usize;
    get_coach(team_ptr, &mut coach_obj);
    get_field(team_ptr, &mut field_obj);
    get_phys(team_ptr, &mut phys_obj);

    let assign = |obj: usize, mode: i32, k: u32, ft: i32| {
        if obj <= 0x10000 {
            return;
        }
        if let Some(orig) = TRAMP_COACH_ASSIGN.get() {
            hk_coach_assign(obj, player_ptr, mode, k, 0, ft);
            let _ = orig;
        } else {
            let f: CoachAssignFn = std::mem::transmute(base + (VA_COACH_ASSIGN_SESSION - IMAGE_BASE));
            f(obj, player_ptr, mode, k, 0, ft);
        }
    };

    // Clear existing assignments cleanly first
    assign(coach_obj, 0, 0, 0);
    assign(coach_obj, 0, 1, 0);
    assign(field_obj, 0, 2, 0);
    assign(phys_obj, 0, 3, 0);

    match kind {
        player::TrainingKind::None => {}
        player::TrainingKind::BatGeneral => assign(coach_obj, 1, 0, 0),
        player::TrainingKind::BatTechnique => assign(coach_obj, 2, 0, 0),
        player::TrainingKind::BowlGeneral => assign(coach_obj, 1, 1, 0),
        player::TrainingKind::BowlTechnique => assign(coach_obj, 2, 1, 0),
        player::TrainingKind::Fielding => assign(field_obj, 1, 2, 1),
        player::TrainingKind::Wicketkeeping => assign(field_obj, 1, 2, 2),
        player::TrainingKind::Physio => assign(phys_obj, 1, 3, 0),
    }
}

pub(crate) unsafe fn collect_all_my_squad_ptrs() -> Vec<usize> {
    let mut out = Vec::new();
    for t in get_my_teams() {
        for p in get_team_players_raw(t) {
            if p > 0x10000 && !out.contains(&p) {
                out.push(p);
            }
        }
    }
    player::with_registry(|reg| {
        for &p in reg.players.keys() {
            if p > 0x10000 && !out.contains(&p) {
                out.push(p);
            }
        }
    });
    out
}

pub(crate) unsafe fn pickup_players_to_team(team_ptr: usize, ptrs: &[usize]) -> usize {
    if team_ptr <= 0x10000 {
        return 0;
    }
    let Some(&base) = EXE_BASE.get() else {
        return 0;
    };
    type TeamAddPlayerFn = unsafe extern "C" fn(usize, u16);
    let add_fn: TeamAddPlayerFn = std::mem::transmute(base + (VA_TEAM_ADD_PLAYER - IMAGE_BASE));
    let mut existing: std::collections::HashSet<u16> = get_team_players_raw(team_ptr)
        .into_iter()
        .filter(|&p| p > 0x10000)
        .map(|p| player::read_player_id(p))
        .filter(|&id| id != 0)
        .collect();
    let mut added = 0usize;
    for &p_ptr in ptrs {
        if p_ptr <= 0x10000 {
            continue;
        }
        let pid = player::read_player_id(p_ptr);
        if pid == 0 || existing.contains(&pid) {
            continue;
        }
        add_fn(team_ptr, pid);
        existing.insert(pid);
        added += 1;
    }
    added
}

pub(crate) unsafe fn pick_best_balanced_squad(
    pool_ptrs: &[usize],
    squad_size: usize,
    ipl_mode: bool,
    intl_format: u8,
    team_ptr: usize,
    allow_supplement: bool,
) -> (Vec<player::ScoutReport>, String) {
    let mut candidates_raw: Vec<usize> = pool_ptrs
        .iter()
        .copied()
        .filter(|&p| p > 0x10000 && !player::is_retired_for_format(p, ipl_mode, intl_format))
        .collect();
    // Ensure at least squad_size candidates ONLY when browsing Pool / Squad / DB (never dilute On-Screen!)
    if allow_supplement && candidates_raw.len() < squad_size {
        for p in get_team_players_raw(team_ptr) {
            if p > 0x10000
                && !player::is_retired_for_format(p, ipl_mode, intl_format)
                && !candidates_raw.contains(&p)
            {
                candidates_raw.push(p);
            }
        }
    }
    if allow_supplement && candidates_raw.len() < squad_size {
        for p in get_domestic_db_prospects(ipl_mode, team_ptr, 600) {
            if p > 0x10000
                && !player::is_retired_for_format(p, ipl_mode, intl_format)
                && !candidates_raw.contains(&p)
            {
                candidates_raw.push(p);
            }
        }
    }

    let mut reports = evaluate_scout_list(&candidates_raw, ipl_mode, intl_format, team_ptr);
    if !ipl_mode {
        reports.retain(|r| r.verdict != "INELIG");
    }

    let rank_score = |r: &player::ScoutReport| -> f32 {
        let mut s = (r.cur_ovr as f32) * 0.62 + (r.invest_score as f32) * 0.38;
        if r.injured {
            s -= 18.0;
        }
        if r.fit_pct >= 80 {
            s += 2.0;
        }
        s
    };
    reports.sort_by(|a, b| {
        rank_score(b)
            .partial_cmp(&rank_score(a))
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| b.cur_ovr.cmp(&a.cur_ovr))
    });

    let max_ovs = if !ipl_mode || MOD_UNLIMITED_OVERSEAS.load(Ordering::Relaxed) {
        squad_size
    } else {
        match squad_size {
            0..=13 => 5,
            14..=16 => 5,
            _ => 6,
        }
    };

    let (need_wk, need_bat, need_ar, need_bowl) = match squad_size {
        0..=13 => (1usize, 5usize, 2usize, 5usize),
        14..=16 => (2usize, 6usize, 3usize, 4usize),
        _ => (2usize, 7usize, 4usize, 5usize),
    };

    let mut chosen: Vec<player::ScoutReport> = Vec::with_capacity(squad_size);
    let mut used_ptrs = Vec::with_capacity(squad_size);
    let mut ovs_used = 0usize;

    let mut try_take = |pred: &dyn Fn(&player::ScoutReport) -> bool, count: usize| {
        let mut taken = 0usize;
        for r in &reports {
            if chosen.len() >= squad_size || taken >= count {
                break;
            }
            if used_ptrs.contains(&r.ptr) {
                continue;
            }
            if r.is_overseas && ovs_used >= max_ovs {
                continue;
            }
            if pred(r) {
                used_ptrs.push(r.ptr);
                if r.is_overseas {
                    ovs_used += 1;
                }
                chosen.push(r.clone());
                taken += 1;
            }
        }
    };

    try_take(&|r| r.is_keeper, need_wk);
    try_take(&|r| !r.is_keeper && !r.is_ar && !r.is_bowl && r.is_bat, need_bat);
    try_take(&|r| r.is_ar, need_ar);
    // Diversify Pace + Spin bowlers if possible
    let pace_target = (need_bowl + 1) / 2;
    let spin_target = need_bowl - pace_target;
    try_take(&|r| r.is_bowl && !r.is_ar && !r.role_label.contains("Spin"), pace_target);
    try_take(&|r| r.is_bowl && !r.is_ar && r.role_label.contains("Spin"), spin_target);
    try_take(&|r| r.is_bowl && !r.is_ar, need_bowl);
    // Fill any remaining squad spots with best remaining eligible players
    try_take(&|_| true, squad_size);

    let wk_c = chosen.iter().filter(|r| r.is_keeper).count();
    let ar_c = chosen.iter().filter(|r| r.is_ar).count();
    let bowl_c = chosen.iter().filter(|r| r.is_bowl && !r.is_ar).count();
    let bat_c = chosen.len().saturating_sub(wk_c + ar_c + bowl_c);
    let ovs_c = chosen.iter().filter(|r| r.is_overseas).count();

    let summary = if ipl_mode {
        format!("{} WK • {} BAT • {} AR • {} BWL ({} OVS)", wk_c, bat_c, ar_c, bowl_c, ovs_c)
    } else {
        format!("{} WK • {} BAT • {} AR • {} BWL", wk_c, bat_c, ar_c, bowl_c)
    };
    (chosen, summary)
}

pub(crate) unsafe fn get_staff_session_limits(team_ptr: usize) -> (usize, usize, usize) {
    if team_ptr <= 0x10000 {
        return (0, 0, 0);
    }
    let Some(&base) = EXE_BASE.get() else {
        return (0, 0, 0);
    };
    let get_obj_raw = |va: usize| -> usize {
        let f: TeamGetStaffObjFn = std::mem::transmute(base + (va - IMAGE_BASE));
        let mut obj: usize = 0;
        f(team_ptr, &mut obj);
        if obj > 0x10000 {
            ((*((obj + 0x10) as *const u32)) & 0xF) as usize
        } else {
            0
        }
    };
    (
        get_obj_raw(VA_TEAM_GET_COACH_OBJ),
        get_obj_raw(VA_TEAM_GET_FIELD_OBJ),
        get_obj_raw(VA_TEAM_GET_PHYSIO_OBJ),
    )
}

pub(crate) unsafe fn apply_auto_training(team_ptr: usize, style: u8) -> usize {
    if team_ptr <= 0x10000 {
        return 0;
    }
    let unlim = MOD_UNLIMITED_TRAINING.load(Ordering::Relaxed);
    let fit_first = MOD_AUTO_TRAIN_FIT_FIRST.load(Ordering::Relaxed);
    if unlim {
        ensure_unlimited_training_sessions(team_ptr);
        let plans = get_squad_training_plans(team_ptr, style);
        let mut count = 0usize;
        for p in &plans {
            if p.active_kind != p.recommended_kind {
                assign_player_training(team_ptr, p.ptr, p.recommended_kind);
            }
            count += 1;
        }
        ensure_unlimited_training_sessions(team_ptr);
        return count;
    }

    // Respect real game limits: clear current assignments first so staff counters refund cleanly
    let plans = get_squad_training_plans(team_ptr, style);
    for p in &plans {
        if p.active_kind != player::TrainingKind::None {
            assign_player_training(team_ptr, p.ptr, player::TrainingKind::None);
        }
    }

    let (mut coach_rem, mut field_rem, mut phys_rem) = get_staff_session_limits(team_ptr);
    let mut assigned_ptrs: Vec<usize> = Vec::new();

    // 1. Allocate Physio slots first (injuries & lowest fitness) so best players stay match-fit
    if phys_rem > 0 {
        let mut phys_cands: Vec<&player::TrainingPlan> = plans.iter().collect();
        phys_cands.sort_by(|a, b| {
            let a_inj = player::is_injured_or_banned(a.ptr);
            let b_inj = player::is_injured_or_banned(b.ptr);
            b_inj
                .cmp(&a_inj)
                .then_with(|| a.fit_pct.cmp(&b.fit_pct))
                .then_with(|| b.bat_cur.max(b.bowl_cur).cmp(&a.bat_cur.max(a.bowl_cur)))
        });
        for p in phys_cands {
            if phys_rem == 0 {
                break;
            }
            let needs_fit = player::is_injured_or_banned(p.ptr)
                || p.fit_pct < if fit_first { 98 } else { 80 };
            if needs_fit {
                assign_player_training(team_ptr, p.ptr, player::TrainingKind::Physio);
                assigned_ptrs.push(p.ptr);
                phys_rem -= 1;
            }
        }
    }

    // 2. Allocate Fielding / Wicketkeeping slots
    if field_rem > 0 {
        let mut field_cands: Vec<&player::TrainingPlan> = plans
            .iter()
            .filter(|p| !assigned_ptrs.contains(&p.ptr))
            .collect();
        field_cands.sort_by(|a, b| {
            let a_wk = a.recommended_kind == player::TrainingKind::Wicketkeeping;
            let b_wk = b.recommended_kind == player::TrainingKind::Wicketkeeping;
            b_wk.cmp(&a_wk)
                .then_with(|| a.field_pct.cmp(&b.field_pct))
                .then_with(|| a.age.cmp(&b.age))
        });
        for p in field_cands {
            if field_rem == 0 {
                break;
            }
            let kind = if player::is_keeper(p.ptr) && p.field_pct < 86 {
                player::TrainingKind::Wicketkeeping
            } else {
                player::TrainingKind::Fielding
            };
            assign_player_training(team_ptr, p.ptr, kind);
            assigned_ptrs.push(p.ptr);
            field_rem -= 1;
        }
    }

    // 3. Allocate Coach (Bat / Bowl General or Tech) slots to highest-upside/core players
    if coach_rem > 0 {
        let mut coach_cands: Vec<&player::TrainingPlan> = plans
            .iter()
            .filter(|p| !assigned_ptrs.contains(&p.ptr))
            .collect();
        coach_cands.sort_by(|a, b| {
            let a_sc = (35 - a.age).max(0) * 3 + a.bat_cur.max(a.bowl_cur);
            let b_sc = (35 - b.age).max(0) * 3 + b.bat_cur.max(b.bowl_cur);
            b_sc.cmp(&a_sc)
        });
        for p in coach_cands {
            if coach_rem == 0 {
                break;
            }
            let kind = match p.recommended_kind {
                player::TrainingKind::BatGeneral
                | player::TrainingKind::BatTechnique
                | player::TrainingKind::BowlGeneral
                | player::TrainingKind::BowlTechnique => p.recommended_kind,
                _ => {
                    if p.bowl_cur > p.bat_cur + 5 {
                        if p.age <= 24 { player::TrainingKind::BowlGeneral } else { player::TrainingKind::BowlTechnique }
                    } else if p.age <= 24 {
                        player::TrainingKind::BatGeneral
                    } else {
                        player::TrainingKind::BatTechnique
                    }
                }
            };
            assign_player_training(team_ptr, p.ptr, kind);
            assigned_ptrs.push(p.ptr);
            coach_rem -= 1;
        }
    }

    assigned_ptrs.len()
}

pub(crate) unsafe fn run_nuanced_training_session(team_ptr: usize, style: u8) -> usize {
    if team_ptr <= 0x10000 {
        return 0;
    }
    let plans = get_squad_training_plans(team_ptr, style);
    let mut trained = 0usize;
    for p in &plans {
        let eff_kind = if p.active_kind != player::TrainingKind::None {
            p.active_kind
        } else {
            assign_player_training(team_ptr, p.ptr, p.recommended_kind);
            p.recommended_kind
        };
        match eff_kind {
            player::TrainingKind::None => {}
            player::TrainingKind::Physio => {
                let nf = (p.fit_pct + 6).min(100);
                player::set_scaled_bitfield_pct(p.ptr, player::OFF_FITNESS_BITS, 11, 0x7FF, nf);
                if nf >= 90 && player::is_injured_or_banned(p.ptr) {
                    player::heal_player(p.ptr);
                }
                trained += 1;
            }
            player::TrainingKind::Fielding | player::TrainingKind::Wicketkeeping => {
                let nf = (p.field_pct + 3).min(99);
                player::set_stat_pct(p.ptr, player::OFF_FIELDING, nf, 100);
                trained += 1;
            }
            player::TrainingKind::BatGeneral | player::TrainingKind::BatTechnique => {
                let cur_ab = player::get_stat_pct(p.ptr, player::OFF_BAT_ABILITY);
                let step = if eff_kind == player::TrainingKind::BatGeneral { 2 } else { 1 };
                player::set_stat_pct(p.ptr, player::OFF_BAT_ABILITY, (cur_ab + step).min(100), 100);
                let cur_f = player::get_form_pct(p.ptr, player::OFF_BAT_FORM);
                player::set_form_pct(p.ptr, player::OFF_BAT_FORM, (cur_f + 3).min(100));
                let cur_c = player::get_raw_bits(p.ptr, player::OFF_BAT_COACH_EFF, 3, 0x7F) as i32;
                player::set_raw_bits(p.ptr, player::OFF_BAT_COACH_EFF, 3, 0x7F, (cur_c + 2).min(127) as u32);
                trained += 1;
            }
            player::TrainingKind::BowlGeneral | player::TrainingKind::BowlTechnique => {
                let cur_ab = player::get_stat_pct(p.ptr, player::OFF_BOWL_ABILITY);
                let step = if eff_kind == player::TrainingKind::BowlGeneral { 2 } else { 1 };
                player::set_stat_pct(p.ptr, player::OFF_BOWL_ABILITY, (cur_ab + step).min(100), 100);
                let cur_f = player::get_form_pct(p.ptr, player::OFF_BOWL_FORM);
                player::set_form_pct(p.ptr, player::OFF_BOWL_FORM, (cur_f + 3).min(100));
                let cur_c = player::get_raw_bits(p.ptr, player::OFF_BOWL_COACH_EFF, 7, 0x7F) as i32;
                player::set_raw_bits(p.ptr, player::OFF_BOWL_COACH_EFF, 7, 0x7F, (cur_c + 2).min(127) as u32);
                trained += 1;
            }
        }
    }
    trained
}

pub(crate) unsafe fn max_team_staff_sessions(team_ptr: usize, sessions: u32) -> usize {
    let Some(&base) = EXE_BASE.get() else {
        return 0;
    };
    let set_sessions: StaffSetSessionsFn =
        std::mem::transmute(base + (VA_COACH_SET_SESSIONS - IMAGE_BASE));
    let fns = [VA_TEAM_GET_COACH_OBJ, VA_TEAM_GET_FIELD_OBJ, VA_TEAM_GET_PHYSIO_OBJ];
    let mut count = 0usize;
    for va in fns {
        let get_obj: TeamGetStaffObjFn = std::mem::transmute(base + (va - IMAGE_BASE));
        let mut obj_ptr: usize = 0;
        get_obj(team_ptr, &mut obj_ptr);
        if obj_ptr > 0x10000 {
            set_sessions(obj_ptr, sessions);
            count += 1;
        }
    }
    count
}

pub(crate) unsafe fn set_player_keeper(player_ptr: usize, enable: bool) {
    if let Some(&base) = EXE_BASE.get() {
        let f: PlayerFlagSetFn = std::mem::transmute(base + (VA_PLAYER_SET_KEEPER - IMAGE_BASE));
        f(player_ptr, if enable { 1 } else { 0 });
    }
}

pub(crate) unsafe fn unretire_all_formats(player_ptr: usize) {
    if let Some(&base) = EXE_BASE.get() {
        for va in VA_PLAYER_RETIRE_BASE {
            let f: PlayerFlagSetFn = std::mem::transmute(base + (va - IMAGE_BASE));
            f(player_ptr, 0);
        }
    }
}

// --------------------------------------------------------------------------
// Exported SDL2 Hooks (UI hidden completely until F2 is pressed)
// --------------------------------------------------------------------------
#[no_mangle]
pub unsafe extern "C" fn SDL_PollEvent(event: *mut [u8; 56]) -> c_int {
    let Some(orig) = get_sdl_orig() else {
        return 0;
    };

    loop {
        let res = (orig.poll_event)(event);
        if res == 0 || event.is_null() {
            return res;
        }
        let ev = &*event;
        let ev_type = u32::from_le_bytes([ev[0], ev[1], ev[2], ev[3]]);
        let mut ui = ui::UI.lock().unwrap();

        if ev_type == SDL_KEYDOWN {
            let repeat = ev[13];
            let scancode = u32::from_le_bytes([ev[16], ev[17], ev[18], ev[19]]);
            if scancode == SDL_SCANCODE_F2 {
                if repeat == 0 {
                    ui.menu_open = !ui.menu_open;
                    ui.search_focused = false;
                    ui.dragging_menu = false;
                    ui.active_slider = 0;
                }
                continue;
            }
            if ui.menu_open && scancode == SDL_SCANCODE_ESCAPE {
                ui.menu_open = false;
                ui.search_focused = false;
                ui.dragging_menu = false;
                ui.active_slider = 0;
                continue;
            }
            if ui.menu_open && ui.search_focused && scancode == SDL_SCANCODE_BACKSPACE {
                ui.search.pop();
                ui.list_scroll = 0;
                continue;
            }
        } else if ev_type == SDL_TEXTINPUT {
            if ui.menu_open && ui.search_focused {
                let bytes = &ev[12..44];
                let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
                if let Ok(s) = std::str::from_utf8(&bytes[..end]) {
                    if ui.search.len() < 24 {
                        ui.search.push_str(s);
                        ui.list_scroll = 0;
                    }
                }
                continue;
            }
        } else if ev_type == SDL_MOUSEMOTION {
            ui.mouse_x = i32::from_le_bytes([ev[20], ev[21], ev[22], ev[23]]) as f32;
            ui.mouse_y = i32::from_le_bytes([ev[24], ev[25], ev[26], ev[27]]) as f32;
            let hud_cap = !ui.menu_open && sim::SIM_ACTIVE.load(Ordering::Relaxed) && ui::point_in_sim_hud(ui.mouse_x, ui.mouse_y);
            if hud_cap || (ui.menu_open && (ui::point_in_menu(ui.mouse_x, ui.mouse_y) || ui.dragging_menu || ui.active_slider != 0)) {
                continue;
            }
        } else if ev_type == SDL_MOUSEBUTTONDOWN {
            let btn = ev[16];
            ui.mouse_x = i32::from_le_bytes([ev[20], ev[21], ev[22], ev[23]]) as f32;
            ui.mouse_y = i32::from_le_bytes([ev[24], ev[25], ev[26], ev[27]]) as f32;
            if btn == 1 {
                ui.mouse_down = true;
                ui.mouse_clicked = true;
            }
            let hud_cap = !ui.menu_open && sim::SIM_ACTIVE.load(Ordering::Relaxed) && ui::point_in_sim_hud(ui.mouse_x, ui.mouse_y);
            if hud_cap || (ui.menu_open && ui::point_in_menu(ui.mouse_x, ui.mouse_y)) {
                continue;
            }
        } else if ev_type == SDL_MOUSEBUTTONUP {
            let btn = ev[16];
            let hud_cap = !ui.menu_open && sim::SIM_ACTIVE.load(Ordering::Relaxed) && ui::point_in_sim_hud(ui.mouse_x, ui.mouse_y);
            let was_captured = hud_cap || (ui.menu_open && (ui::point_in_menu(ui.mouse_x, ui.mouse_y) || ui.dragging_menu || ui.active_slider != 0));
            if btn == 1 {
                ui.mouse_down = false;
                ui.dragging_menu = false;
                ui.active_slider = 0;
            }
            if was_captured {
                continue;
            }
        } else if ev_type == SDL_MOUSEWHEEL {
            if ui.menu_open && ui::point_in_menu(ui.mouse_x, ui.mouse_y) {
                let dy = i32::from_le_bytes([ev[20], ev[21], ev[22], ev[23]]);
                ui.scroll_delta += dy;
                continue;
            }
        }

        return res;
    }
}

#[no_mangle]
pub unsafe extern "C" fn SDL_GL_SwapWindow(window: *mut c_void) {
    let Some(orig) = get_sdl_orig() else {
        return;
    };
    install_game_hooks();
    sim::tick_ai_sim();

    if MOD_LOGGER_ENABLED.load(Ordering::Relaxed) {
        let do_scan = logger::with_logger(|st| {
            st.frame_counter = st.frame_counter.wrapping_add(1);
            st.frame_counter % 120 == 1
        });
        if do_scan {
            let _ = logger::scan_and_log_all(MOD_LOGGER_MY_ONLY.load(Ordering::Relaxed));
        }
    }

    let is_open = ui::UI.lock().map(|u| u.menu_open).unwrap_or(false);
    let sim_running = sim::SIM_ACTIVE.load(Ordering::Relaxed);
    if (is_open || sim_running) && gl_ui::ensure_gl(orig.gl_get_proc_address) {
        let mut w: c_int = 1280;
        let mut h: c_int = 720;
        if let Some(get_sz) = orig.get_window_size {
            get_sz(window, &mut w, &mut h);
        }
        if is_open {
            ui::draw_mod_overlay(w.max(640) as f32, h.max(480) as f32);
        } else if sim_running {
            ui::draw_sim_floating_hud(w.max(640) as f32, h.max(480) as f32);
        }
    }

    (orig.swap_window)(window);
}

#[no_mangle]
pub unsafe extern "system" fn DllMain(_hmod: HMODULE, reason: u32, _reserved: *mut c_void) -> i32 {
    if reason == DLL_PROCESS_ATTACH {
        diag::reset_session_log();
        diag::log_line("DLL_PROCESS_ATTACH");
        forwards::init_forwards();
        diag::log_line("forwards::init_forwards done");
    }
    1
}
