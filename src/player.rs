//! CrPlayer, CrTeam, CrMatchData & CrMatchConditions memory layouts and helpers.
//! All offsets and functions verified directly from d:\CC26\cc.c.

use std::collections::HashMap;
use std::ffi::CStr;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

pub static HAS_ANY_BAT_OUT_MOD: AtomicBool = AtomicBool::new(false);
pub static HAS_ANY_BOWL_WKT_MOD: AtomicBool = AtomicBool::new(false);
pub static HAS_ANY_NEVER_OUT: AtomicBool = AtomicBool::new(false);
pub static HAS_ANY_FORM_OVERRIDE: AtomicBool = AtomicBool::new(false);
pub static HAS_ANY_FIT_OVERRIDE: AtomicBool = AtomicBool::new(false);

// --------------------------------------------------------------------------
// CrPlayer offsets
// --------------------------------------------------------------------------
pub const OFF_PLAYER_ID: usize = 0x10;        // u16
pub const OFF_FLAGS: usize = 0x4C;
pub const OFF_DOB_PRIMARY: usize = 0x30;      // double COleDateTime days
pub const OFF_DOB_ALT2: usize = 0x3C;         // double COleDateTime days when (flags & 2) != 0
pub const OFF_FIRST_NAME_DEFAULT: usize = 0x280;
pub const OFF_LAST_NAME_DEFAULT: usize = 0x288;
pub const OFF_FIRST_NAME_ALT2: usize = 0x2A0;
pub const OFF_LAST_NAME_ALT2: usize = 0x2A8;
pub const OFF_FIRST_NAME_ALT4: usize = 0x2B8;
pub const OFF_LAST_NAME_ALT4: usize = 0x2C0;
pub const OFF_FITNESS_BITS: usize = 0x2E0;    // bits 11..21 (>> 11 & 0x7FF, 0..2047)
pub const OFF_BAT_AGGR_OD: usize = 0x2F4;
pub const OFF_BAT_AGGR_FC: usize = 0x2F8;
pub const OFF_BAT_PREFS: usize = 0x2E4;     // bits 7..9 side, 10..12 pace/spin, 13..15 foot (0..4)
pub const OFF_BAT_ORDER: usize = 0x494;     // bits 0..2 FC role (0..5), bits 3..5 OD role (0..4)
pub const OFF_KEEPER_FLAGS: usize = 0x304;  // bit 22..23 (0x400000 / 0x800000)
pub const OFF_BAT_ABILITY: usize = 0x30C;
pub const OFF_CATCHING: usize = 0x310;
pub const OFF_FIELDING: usize = 0x314;
pub const OFF_BAT_COACH_EFF: usize = 0x318;   // bits 3..9 (>> 3 & 0x7F, 0..127)
pub const OFF_RETIRE_FLAGS: usize = 0x31C;    // bits 6..11 (when flags & 8)
pub const OFF_BAT_COACH_DAYS: usize = 0x490;
pub const OFF_BOWL_COACH_DAYS: usize = 0x491;
pub const OFF_PRODIGY_TRAIT: usize = 0x4A0;    // bits 0..2 growth multiplier (4=+7%/yr, 1=+3%/yr)
pub const OFF_NATIONALITY: usize = 0x48;       // u16 country ID on CrPlayer
pub const OFF_INJURY_BAN: usize = 0x4A4;       // u32; (*p & 0x7F) != 0 when injured/banned
pub const OFF_INJURY_DAYS: usize = 0x4A8;     // i32
pub const OFF_BAT_FORM: usize = 0x5BB;        // u8 (0..255 => 0..100%)
pub const OFF_BOWL_FORM: usize = 0x5BC;       // u8 (0..255 => 0..100%)
pub const OFF_BOWL_COACH_EFF: usize = 0x432C; // bits 7..13 (>> 7 & 0x7F, 0..127)
pub const OFF_BOWL_ABILITY: usize = 0x4334;
pub const OFF_BOWL_AGGR_FC: usize = 0x4338;
pub const OFF_BOWL_AGGR_OD: usize = 0x433C;
pub const OFF_BOWL_TRAIT_FLAGS: usize = 0x4340; // bits 0..1: bowl coach/spin; bits 9..10: field coach
pub const OFF_COACH_PHYSIO_BIT: usize = 0x432C; // bit 6 (0x40): physio active

// --------------------------------------------------------------------------
// CrTeam offsets
// --------------------------------------------------------------------------
pub const TEAM_OFF_SQUAD_COUNT: usize = 0x30;
pub const TEAM_OFF_ID: usize = 0x38;
pub const TEAM_OFF_ALT_ID: usize = 0x3A;
pub const TEAM_OFF_NAME_CSTR: usize = 0x3C;
pub const TEAM_OFF_BASIC_BUDGET: usize = 0x2B0;
pub const TEAM_OFF_BONUS_BUDGET: usize = 0x2B4;
pub const TEAM_OFF_TERM_COST: usize = 0x2BC;
pub const TEAM_OFF_YOUTH_TIER: usize = 0x2C0;
pub const TEAM_OFF_PHYSIO_TIER: usize = 0x2C4;
pub const TEAM_OFF_COACH_TIER: usize = 0x2C8;

// --------------------------------------------------------------------------
// CrMatchData & CrMatchConditions offsets
// --------------------------------------------------------------------------
pub const MATCH_OFF_BOUNDARY_X: usize = 0x1C;    // f32
pub const MATCH_OFF_BOUNDARY_Y: usize = 0x20;    // f32
pub const MATCH_OFF_CONDITIONS: usize = 0xC0;    // CrMatchConditions*
pub const COND_OFF_WEATHER_DATA: usize = 0x10;   // WeatherSlot** (15 entries)
pub const COND_OFF_WEATHER_COUNT: usize = 0x18;  // i32 (15)
pub const COND_OFF_PITCH_BOUNCE: usize = 0x20;   // i32 (10..90)
pub const COND_OFF_PITCH_SPIN: usize = 0x28;     // i32 (10..90)

#[derive(Clone, Debug)]
pub struct TrackedPlayer {
    pub ptr: usize,
    pub player_id: u16,
    pub name: String,
    pub last_seen_seq: u64,
    pub bat_form_override: Option<i32>,
    pub bowl_form_override: Option<i32>,
    pub bat_out_pct: Option<u8>,   // None = Normal, Some(0) = Never Out, Some(1..=100) = Out %/ball
    pub bowl_wkt_pct: Option<u8>,  // None = Normal, Some(0..=100) = Wicket %/ball
}

#[derive(Clone, Debug)]
pub struct ScreenTable {
    pub tag: String,
    pub mode: i32,
    pub team_ptr: usize,
    pub players: Vec<usize>,
    pub seq: u64,
}

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum TeamKind {
    International,
    Ipl,
    FranchiseT20,
    DomesticClub,
}

#[derive(Clone, Debug)]
pub struct TeamInfo {
    pub ptr: usize,
    pub name: String,
    pub squad_count: i32,
    pub team_id: i16,
    pub kind: TeamKind,
    pub budget_rem: i32,
    pub max_ov_xi: i32,
    pub max_ov_sq: i32,
}

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum TrainingKind {
    None,
    BatGeneral,
    BatTechnique,
    BowlGeneral,
    BowlTechnique,
    Fielding,
    Wicketkeeping,
    Physio,
}

impl TrainingKind {
    pub fn label(self) -> &'static str {
        match self {
            TrainingKind::None => "Off",
            TrainingKind::BatGeneral => "Bat General",
            TrainingKind::BatTechnique => "Bat Tech",
            TrainingKind::BowlGeneral => "Bowl General",
            TrainingKind::BowlTechnique => "Bowl Tech",
            TrainingKind::Fielding => "Fielding",
            TrainingKind::Wicketkeeping => "WK Drill",
            TrainingKind::Physio => "Physio / Fit",
        }
    }

    pub fn next(self) -> Self {
        match self {
            TrainingKind::None => TrainingKind::BatGeneral,
            TrainingKind::BatGeneral => TrainingKind::BatTechnique,
            TrainingKind::BatTechnique => TrainingKind::BowlGeneral,
            TrainingKind::BowlGeneral => TrainingKind::BowlTechnique,
            TrainingKind::BowlTechnique => TrainingKind::Fielding,
            TrainingKind::Fielding => TrainingKind::Wicketkeeping,
            TrainingKind::Wicketkeeping => TrainingKind::Physio,
            TrainingKind::Physio => TrainingKind::None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct TrainingPlan {
    pub ptr: usize,
    pub name: String,
    pub age: i32,
    pub role_label: String,
    pub active_kind: TrainingKind,
    pub recommended_kind: TrainingKind,
    pub reason: String,
    pub fit_pct: i32,
    pub field_pct: i32,
    pub bat_cur: i32,
    pub bowl_cur: i32,
}

pub unsafe fn read_active_training(player_ptr: usize) -> TrainingKind {
    if player_ptr < 0x10000 {
        return TrainingKind::None;
    }
    let phys = (*((player_ptr + OFF_COACH_PHYSIO_BIT) as *const u32) >> 6) & 1;
    if phys != 0 {
        return TrainingKind::Physio;
    }
    let bat_mode = (*((player_ptr + OFF_BAT_COACH_EFF) as *const u32) >> 1) & 3;
    if bat_mode == 1 {
        return TrainingKind::BatGeneral;
    } else if bat_mode >= 2 {
        return TrainingKind::BatTechnique;
    }
    let bf = *((player_ptr + OFF_BOWL_TRAIT_FLAGS) as *const u32);
    let bowl_mode = bf & 3;
    if bowl_mode == 1 {
        return TrainingKind::BowlGeneral;
    } else if bowl_mode >= 2 {
        return TrainingKind::BowlTechnique;
    }
    let fld_mode = (bf >> 9) & 3;
    if fld_mode == 1 {
        return TrainingKind::Fielding;
    } else if fld_mode >= 2 {
        return TrainingKind::Wicketkeeping;
    }
    TrainingKind::None
}

#[derive(Clone, Debug)]
pub struct ScoutReport {
    pub ptr: usize,
    pub name: String,
    pub age: i32,
    pub role_label: String,
    pub is_bat: bool,
    pub is_bowl: bool,
    pub is_ar: bool,
    pub is_keeper: bool,
    pub is_overseas: bool,
    pub bat_cur: i32,
    pub bat_peak: i32,
    pub bowl_cur: i32,
    pub bowl_peak: i32,
    pub cur_ovr: i32,
    pub peak_ovr: i32,
    pub invest_score: i32,
    pub fit_pct: i32,
    pub bat_form: i32,
    pub bowl_form: i32,
    pub injured: bool,
    pub verdict: &'static str,
}

#[derive(Clone, Debug)]
pub struct PlayerSnapshot {
    pub bat_ab: i32,
    pub bowl_ab: i32,
    pub bat_aggr_fc: i32,
    pub bat_aggr_od: i32,
    pub bowl_aggr_fc: i32,
    pub bowl_aggr_od: i32,
    pub fielding: i32,
    pub catching: i32,
    pub fitness_raw: u32,
    pub bat_form: u8,
    pub bowl_form: u8,
    pub injury_ban: u32,
    pub injury_days: i32,
}

pub struct Registry {
    pub players: HashMap<usize, TrackedPlayer>,
    pub persistent_bat_out: HashMap<u16, u8>,
    pub persistent_bowl_wkt: HashMap<u16, u8>,
    pub persistent_names: HashMap<u16, String>,
    pub form_overrides: HashMap<usize, (Option<i32>, Option<i32>)>,
    pub fit_overrides: HashMap<usize, i32>,
    pub snapshots: HashMap<usize, PlayerSnapshot>,
    pub screen_tables: HashMap<usize, ScreenTable>,
    pub last_screen_table: usize,
    pub active_profile_obj: usize,
    pub active_profile_player: usize,
    pub last_active_player: usize,
    pub active_match: usize,
    pub active_conditions: usize,
    pub active_db: usize,
    pub match_t1: usize,
    pub match_t2: usize,
    pub seq: u64,
}

fn config_path() -> Option<PathBuf> {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("cc_mod_players.txt")))
}

impl Registry {
    pub fn new() -> Self {
        let mut reg = Self {
            players: HashMap::new(),
            persistent_bat_out: HashMap::new(),
            persistent_bowl_wkt: HashMap::new(),
            persistent_names: HashMap::new(),
            form_overrides: HashMap::new(),
            fit_overrides: HashMap::new(),
            snapshots: HashMap::new(),
            screen_tables: HashMap::new(),
            last_screen_table: 0,
            active_profile_obj: 0,
            active_profile_player: 0,
            last_active_player: 0,
            active_match: 0,
            active_conditions: 0,
            active_db: 0,
            match_t1: 0,
            match_t2: 0,
            seq: 0,
        };
        reg.load_persistent();
        reg.sync_match_mod_flags();
        reg
    }

    pub fn load_persistent(&mut self) {
        let Some(path) = config_path() else {
            return;
        };
        let Ok(contents) = std::fs::read_to_string(path) else {
            return;
        };
        for line in contents.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let mut parts = line.splitn(4, '|');
            let Ok(pid) = parts.next().unwrap_or("").trim().parse::<u16>() else {
                continue;
            };
            if pid == 0 {
                continue;
            }
            let parse_opt = |s: &str| -> Option<u8> {
                let s = s.trim();
                if s.is_empty() || s == "-" {
                    None
                } else {
                    s.parse::<u8>().ok().map(|v| v.min(100))
                }
            };
            let bat = parse_opt(parts.next().unwrap_or("-"));
            let bowl = parse_opt(parts.next().unwrap_or("-"));
            let name = parts.next().unwrap_or("").trim().to_string();
            if let Some(v) = bat {
                self.persistent_bat_out.insert(pid, v);
            }
            if let Some(v) = bowl {
                self.persistent_bowl_wkt.insert(pid, v);
            }
            if (bat.is_some() || bowl.is_some()) && !name.is_empty() {
                self.persistent_names.insert(pid, name);
            }
        }
    }

    pub fn save_persistent(&self) {
        let Some(path) = config_path() else {
            return;
        };
        let mut all_ids: Vec<u16> = self
            .persistent_bat_out
            .keys()
            .chain(self.persistent_bowl_wkt.keys())
            .copied()
            .collect();
        all_ids.sort_unstable();
        all_ids.dedup();
        let mut out = String::from("# CC26 Mod Persistent Chances (id|bat_out_pct|bowl_wkt_pct|name)\n");
        for pid in all_ids {
            let b_str = self
                .persistent_bat_out
                .get(&pid)
                .map(|v| v.to_string())
                .unwrap_or_else(|| "-".to_string());
            let w_str = self
                .persistent_bowl_wkt
                .get(&pid)
                .map(|v| v.to_string())
                .unwrap_or_else(|| "-".to_string());
            let name = self
                .persistent_names
                .get(&pid)
                .map(|s| s.replace('|', " "))
                .unwrap_or_default();
            out.push_str(&format!("{}|{}|{}|{}\n", pid, b_str, w_str, name));
        }
        let _ = std::fs::write(path, out);
    }

    pub fn record_player(&mut self, ptr: usize, name_hint: Option<String>) {
        if ptr < 0x10000 {
            return;
        }
        self.seq += 1;
        let seq = self.seq;
        self.last_active_player = ptr;
        let pid = unsafe { read_player_id(ptr) };
        let pers_bat = if pid != 0 { self.persistent_bat_out.get(&pid).copied() } else { None };
        let pers_bowl = if pid != 0 { self.persistent_bowl_wkt.get(&pid).copied() } else { None };
        let &(ovr_bat, ovr_bowl) = self.form_overrides.get(&ptr).unwrap_or(&(None, None));
        let entry = self.players.entry(ptr).or_insert_with(|| TrackedPlayer {
            ptr,
            player_id: pid,
            name: String::new(),
            last_seen_seq: seq,
            bat_form_override: ovr_bat,
            bowl_form_override: ovr_bowl,
            bat_out_pct: pers_bat,
            bowl_wkt_pct: pers_bowl,
        });
        entry.last_seen_seq = seq;
        entry.bat_form_override = ovr_bat;
        entry.bowl_form_override = ovr_bowl;
        if pid != 0 {
            entry.player_id = pid;
            if pers_bat.is_some() {
                entry.bat_out_pct = pers_bat;
            }
            if pers_bowl.is_some() {
                entry.bowl_wkt_pct = pers_bowl;
            }
        }
        if let Some(n) = name_hint {
            if !n.is_empty() {
                entry.name = n;
            }
        }
        if entry.name.is_empty() {
            entry.name = unsafe { read_first_name(ptr) };
        }
        self.sync_match_mod_flags();
    }

    pub fn remove_player(&mut self, ptr: usize) {
        self.players.remove(&ptr);
        self.form_overrides.remove(&ptr);
        self.fit_overrides.remove(&ptr);
        self.snapshots.remove(&ptr);
        for tbl in self.screen_tables.values_mut() {
            tbl.players.retain(|&p| p != ptr);
        }
        if self.last_active_player == ptr {
            self.last_active_player = 0;
        }
        if self.active_profile_player == ptr {
            self.active_profile_player = 0;
        }
        self.sync_match_mod_flags();
    }

    pub fn sync_match_mod_flags(&self) {
        let mut any_bat = !self.persistent_bat_out.is_empty();
        let mut any_bowl = !self.persistent_bowl_wkt.is_empty();
        let mut any_no = self.persistent_bat_out.values().any(|&v| v == 0);
        let mut any_form = self
            .form_overrides
            .values()
            .any(|(b, w)| b.is_some() || w.is_some());
        for p in self.players.values() {
            if let Some(v) = p.bat_out_pct {
                any_bat = true;
                if v == 0 {
                    any_no = true;
                }
            }
            if p.bowl_wkt_pct.is_some() {
                any_bowl = true;
            }
            if p.bat_form_override.is_some() || p.bowl_form_override.is_some() {
                any_form = true;
            }
        }
        HAS_ANY_BAT_OUT_MOD.store(any_bat, Ordering::Relaxed);
        HAS_ANY_BOWL_WKT_MOD.store(any_bowl, Ordering::Relaxed);
        HAS_ANY_NEVER_OUT.store(any_no, Ordering::Relaxed);
        HAS_ANY_FORM_OVERRIDE.store(any_form, Ordering::Relaxed);
        HAS_ANY_FIT_OVERRIDE.store(!self.fit_overrides.is_empty(), Ordering::Relaxed);
    }

    pub fn clear(&mut self) {
        self.players.clear();
        self.form_overrides.clear();
        self.fit_overrides.clear();
        self.snapshots.clear();
        self.screen_tables.clear();
        self.last_screen_table = 0;
        self.active_profile_obj = 0;
        self.active_profile_player = 0;
        self.last_active_player = 0;
        self.active_match = 0;
        self.active_conditions = 0;
        self.sync_match_mod_flags();
    }
}

pub unsafe fn read_player_id(player_ptr: usize) -> u16 {
    if player_ptr < 0x10000 {
        return 0;
    }
    *((player_ptr + OFF_PLAYER_ID) as *const u16)
}

pub fn get_player_chances(player_ptr: usize) -> (Option<u8>, Option<u8>) {
    with_registry(|reg| {
        reg.players
            .get(&player_ptr)
            .map(|p| (p.bat_out_pct, p.bowl_wkt_pct))
            .unwrap_or((None, None))
    })
}

pub fn set_bat_out_pct(player_ptr: usize, pct: Option<u8>) {
    let val = pct.map(|v| v.min(100));
    with_registry(|reg| {
        let mut pid = 0u16;
        let mut pname = String::new();
        if let Some(p) = reg.players.get_mut(&player_ptr) {
            p.bat_out_pct = val;
            if p.player_id == 0 {
                p.player_id = unsafe { read_player_id(player_ptr) };
            }
            pid = p.player_id;
            pname = p.name.clone();
        }
        if pid != 0 {
            match val {
                Some(v) => {
                    reg.persistent_bat_out.insert(pid, v);
                    if !pname.is_empty() {
                        reg.persistent_names.insert(pid, pname);
                    }
                }
                None => {
                    reg.persistent_bat_out.remove(&pid);
                    if !reg.persistent_bowl_wkt.contains_key(&pid) {
                        reg.persistent_names.remove(&pid);
                    }
                }
            }
            for p in reg.players.values_mut() {
                if p.player_id == pid {
                    p.bat_out_pct = val;
                }
            }
            reg.save_persistent();
        }
        reg.sync_match_mod_flags();
    });
}

pub fn set_bowl_wkt_pct(player_ptr: usize, pct: Option<u8>) {
    let val = pct.map(|v| v.min(100));
    with_registry(|reg| {
        let mut pid = 0u16;
        let mut pname = String::new();
        if let Some(p) = reg.players.get_mut(&player_ptr) {
            p.bowl_wkt_pct = val;
            if p.player_id == 0 {
                p.player_id = unsafe { read_player_id(player_ptr) };
            }
            pid = p.player_id;
            pname = p.name.clone();
        }
        if pid != 0 {
            match val {
                Some(v) => {
                    reg.persistent_bowl_wkt.insert(pid, v);
                    if !pname.is_empty() {
                        reg.persistent_names.insert(pid, pname);
                    }
                }
                None => {
                    reg.persistent_bowl_wkt.remove(&pid);
                    if !reg.persistent_bat_out.contains_key(&pid) {
                        reg.persistent_names.remove(&pid);
                    }
                }
            }
            for p in reg.players.values_mut() {
                if p.player_id == pid {
                    p.bowl_wkt_pct = val;
                }
            }
            reg.save_persistent();
        }
        reg.sync_match_mod_flags();
    });
}

pub fn clear_all_match_mods() {
    with_registry(|reg| {
        for p in reg.players.values_mut() {
            p.bat_out_pct = None;
            p.bowl_wkt_pct = None;
        }
        reg.persistent_bat_out.clear();
        reg.persistent_bowl_wkt.clear();
        reg.persistent_names.clear();
        reg.save_persistent();
        reg.sync_match_mod_flags();
    });
}

pub fn get_bat_out_pct(player_ptr: usize, player_id: u16) -> Option<u8> {
    if !HAS_ANY_BAT_OUT_MOD.load(Ordering::Relaxed) {
        return None;
    }
    if player_ptr < 0x10000 && player_id == 0 {
        return None;
    }
    with_registry(|reg| {
        if player_id != 0 {
            if let Some(&v) = reg.persistent_bat_out.get(&player_id) {
                return Some(v);
            }
        }
        reg.players.values().find_map(|p| {
            if (player_ptr > 0x10000 && p.ptr == player_ptr)
                || (player_id != 0 && p.player_id == player_id)
            {
                p.bat_out_pct
            } else {
                None
            }
        })
    })
}

pub fn get_bowl_wkt_pct(player_ptr: usize, player_id: u16) -> Option<u8> {
    if !HAS_ANY_BOWL_WKT_MOD.load(Ordering::Relaxed) {
        return None;
    }
    if player_ptr < 0x10000 && player_id == 0 {
        return None;
    }
    with_registry(|reg| {
        if player_id != 0 {
            if let Some(&v) = reg.persistent_bowl_wkt.get(&player_id) {
                return Some(v);
            }
        }
        reg.players.values().find_map(|p| {
            if (player_ptr > 0x10000 && p.ptr == player_ptr)
                || (player_id != 0 && p.player_id == player_id)
            {
                p.bowl_wkt_pct
            } else {
                None
            }
        })
    })
}

pub fn is_never_out(player_ptr: usize, player_id: u16) -> bool {
    if !HAS_ANY_NEVER_OUT.load(Ordering::Relaxed) {
        return false;
    }
    get_bat_out_pct(player_ptr, player_id) == Some(0)
}

pub static REGISTRY: Mutex<Option<Registry>> = Mutex::new(None);

pub fn with_registry<F, R>(f: F) -> R
where
    F: FnOnce(&mut Registry) -> R,
{
    let mut guard = REGISTRY.lock().unwrap();
    let reg = guard.get_or_insert_with(Registry::new);
    f(reg)
}

pub unsafe fn read_cstring_a(addr: usize) -> String {
    if addr < 0x10000 {
        return String::new();
    }
    let ptr = *(addr as *const *const i8);
    if ptr.is_null() || (ptr as usize) < 0x10000 {
        return String::new();
    }
    CStr::from_ptr(ptr).to_string_lossy().into_owned()
}

pub unsafe fn read_full_name(player_ptr: usize) -> String {
    if player_ptr < 0x10000 {
        return String::new();
    }
    let flags = *((player_ptr + OFF_FLAGS) as *const u32);
    let (f_off, l_off) = if (flags & 4) != 0 {
        (OFF_FIRST_NAME_ALT4, OFF_LAST_NAME_ALT4)
    } else if (flags & 2) != 0 {
        (OFF_FIRST_NAME_ALT2, OFF_LAST_NAME_ALT2)
    } else {
        (OFF_FIRST_NAME_DEFAULT, OFF_LAST_NAME_DEFAULT)
    };
    let first = read_cstring_a(player_ptr + f_off);
    let last = read_cstring_a(player_ptr + l_off);
    let full = match (first.trim(), last.trim()) {
        ("", "") => String::new(),
        (f, "") => f.to_string(),
        ("", l) => l.to_string(),
        (f, l) => format!("{} {}", f, l),
    };
    if full.is_empty() {
        format!("Player_{:X}", player_ptr & 0xFFFF)
    } else {
        full
    }
}

/// Checks retirement bits at OFF_RETIRE_FLAGS (0x31C) when (OFF_FLAGS & 8) != 0.
/// Bits: 0x040..0x100 = FC/OD/T20 (incl. Intl T20I retirements), 0x200..0x800 = Intl formats.
/// In IPL/Franchise mode, players retired from International formats (e.g. Virat Kohli, Rohit Sharma)
/// still play IPL, so only exclude players completely retired from all 6 format bits (0xFC0).
pub unsafe fn is_retired_for_format(player_ptr: usize, ipl_mode: bool, intl_format: u8) -> bool {
    if player_ptr < 0x10000 {
        return false;
    }
    let flags = *((player_ptr + OFF_FLAGS) as *const u32);
    if (flags & 8) == 0 {
        return false;
    }
    let ret = *((player_ptr + OFF_RETIRE_FLAGS) as *const u32);
    if ipl_mode {
        (ret & 0xFC0) == 0xFC0
    } else {
        match intl_format {
            1 => (ret & 0x240) != 0,
            2 => (ret & 0x480) != 0,
            3 => (ret & 0x900) != 0,
            _ => (ret & 0xE00) == 0xE00 || (ret & 0x1C0) == 0x1C0,
        }
    }
}

pub unsafe fn read_first_name(player_ptr: usize) -> String {
    if player_ptr < 0x10000 {
        return String::new();
    }
    let flags = *((player_ptr + OFF_FLAGS) as *const u32);
    let off = if (flags & 4) != 0 {
        OFF_FIRST_NAME_ALT4
    } else if (flags & 2) != 0 {
        OFF_FIRST_NAME_ALT2
    } else {
        OFF_FIRST_NAME_DEFAULT
    };
    let s = read_cstring_a(player_ptr + off);
    if s.is_empty() {
        format!("Player_{:X}", player_ptr & 0xFFFF)
    } else {
        s
    }
}

pub unsafe fn get_form_pct(player_ptr: usize, offset: usize) -> i32 {
    let ovr = with_registry(|reg| {
        reg.form_overrides
            .get(&player_ptr)
            .and_then(|(b, w)| if offset == OFF_BAT_FORM { *b } else { *w })
            .or_else(|| {
                reg.players.get(&player_ptr).and_then(|p| {
                    if offset == OFF_BAT_FORM {
                        p.bat_form_override
                    } else {
                        p.bowl_form_override
                    }
                })
            })
    });
    if let Some(v) = ovr {
        return v;
    }
    let raw = *((player_ptr + offset) as *const u8) as i32;
    (raw * 100 + 127) / 255
}

pub unsafe fn set_form_pct(player_ptr: usize, offset: usize, pct: i32) {
    let clamped = pct.clamp(0, 2000);
    let byte_pct = clamped.min(100);
    let raw = ((byte_pct * 255 + 50) / 100).clamp(0, 255) as u8;
    *((player_ptr + offset) as *mut u8) = raw;
    mark_modified(player_ptr);

    with_registry(|reg| {
        let ovr = if clamped >= 100 { Some(clamped) } else { None };
        let entry = reg.form_overrides.entry(player_ptr).or_insert((None, None));
        if offset == OFF_BAT_FORM {
            entry.0 = ovr;
        } else {
            entry.1 = ovr;
        }
        if entry.0.is_none() && entry.1.is_none() {
            reg.form_overrides.remove(&player_ptr);
        }
        if let Some(p) = reg.players.get_mut(&player_ptr) {
            if offset == OFF_BAT_FORM {
                p.bat_form_override = ovr;
            } else {
                p.bowl_form_override = ovr;
            }
        }
        reg.sync_match_mod_flags();
    });
}

pub unsafe fn get_stat_pct(player_ptr: usize, offset: usize) -> i32 {
    let fixed = *((player_ptr + offset) as *const i32);
    ((fixed + 20) * 100) / 4096
}

pub unsafe fn set_stat_pct(player_ptr: usize, offset: usize, pct: i32, max_pct: i32) {
    let clamped = pct.clamp(0, max_pct);
    let fixed = (((clamped as f64) / 100.0) * 4096.0) as i32;
    *((player_ptr + offset) as *mut i32) = fixed;
    mark_modified(player_ptr);
}

pub unsafe fn get_u8(player_ptr: usize, offset: usize) -> i32 {
    *((player_ptr + offset) as *const u8) as i32
}

pub unsafe fn set_u8(player_ptr: usize, offset: usize, val: i32) {
    *((player_ptr + offset) as *mut u8) = val.clamp(0, 255) as u8;
    mark_modified(player_ptr);
}

pub unsafe fn get_scaled_bitfield_pct(player_ptr: usize, offset: usize, shift: u32, mask: u32) -> i32 {
    let v = *((player_ptr + offset) as *const u32);
    let raw = ((v >> shift) & mask) as i32;
    let m = mask as i32;
    (raw * 100 + m / 2) / m
}

pub unsafe fn set_scaled_bitfield_pct(player_ptr: usize, offset: usize, shift: u32, mask: u32, pct: i32) {
    let clamped_pct = pct.clamp(0, 100);
    let m = mask as i32;
    let raw = ((clamped_pct * m + 50) / 100).clamp(0, m) as u32;
    let p = (player_ptr + offset) as *mut u32;
    *p = (*p & !(mask << shift)) | ((raw & mask) << shift);
    mark_modified(player_ptr);
}

pub unsafe fn is_keeper(player_ptr: usize) -> bool {
    let v = *((player_ptr + OFF_KEEPER_FLAGS) as *const u32);
    ((v >> 22) & 1) != 0 || ((v >> 23) & 1) != 0
}

pub unsafe fn shift_dob_years(player_ptr: usize, delta_years: f64) {
    let flags = *((player_ptr + OFF_FLAGS) as *const u32);
    let off = if (flags & 2) != 0 {
        OFF_DOB_ALT2
    } else {
        OFF_DOB_PRIMARY
    };
    let p = (player_ptr + off) as *mut f64;
    if *p > -657434.0 && *p < 2958465.0 {
        *p += delta_years * 365.25;
        mark_modified(player_ptr);
    }
}

pub unsafe fn set_fitness_pct(player_ptr: usize, pct: i32) {
    if player_ptr < 0x10000 {
        return;
    }
    let clamped = pct.clamp(0, 100);
    set_scaled_bitfield_pct(player_ptr, OFF_FITNESS_BITS, 11, 0x7FF, clamped);
    set_scaled_bitfield_pct(player_ptr, OFF_FITNESS_BITS, 0, 0x7FF, clamped);
    with_registry(|reg| {
        if clamped >= 100 {
            reg.fit_overrides.insert(player_ptr, 100);
        } else {
            reg.fit_overrides.remove(&player_ptr);
        }
        reg.sync_match_mod_flags();
    });
}

pub unsafe fn is_injured_or_banned(player_ptr: usize) -> bool {
    let v = *((player_ptr + OFF_INJURY_BAN) as *const u32);
    let mut masked = v & 0x7F;
    if (v & 0x70) != 0 {
        masked = 0;
    }
    masked != 0
}

pub unsafe fn heal_player(player_ptr: usize) {
    if player_ptr < 0x10000 {
        return;
    }
    let p = (player_ptr + OFF_INJURY_BAN) as *mut u32;
    *p &= !0xFFu32;
    *((player_ptr + OFF_INJURY_DAYS) as *mut i32) = 0;
    set_fitness_pct(player_ptr, 100);
    mark_modified(player_ptr);
}

pub unsafe fn save_player_snapshot(player_ptr: usize) {
    if player_ptr < 0x10000 {
        return;
    }
    let snap = PlayerSnapshot {
        bat_ab: *((player_ptr + OFF_BAT_ABILITY) as *const i32),
        bowl_ab: *((player_ptr + OFF_BOWL_ABILITY) as *const i32),
        bat_aggr_fc: *((player_ptr + OFF_BAT_AGGR_FC) as *const i32),
        bat_aggr_od: *((player_ptr + OFF_BAT_AGGR_OD) as *const i32),
        bowl_aggr_fc: *((player_ptr + OFF_BOWL_AGGR_FC) as *const i32),
        bowl_aggr_od: *((player_ptr + OFF_BOWL_AGGR_OD) as *const i32),
        fielding: *((player_ptr + OFF_FIELDING) as *const i32),
        catching: *((player_ptr + OFF_CATCHING) as *const i32),
        fitness_raw: *((player_ptr + OFF_FITNESS_BITS) as *const u32),
        bat_form: *((player_ptr + OFF_BAT_FORM) as *const u8),
        bowl_form: *((player_ptr + OFF_BOWL_FORM) as *const u8),
        injury_ban: *((player_ptr + OFF_INJURY_BAN) as *const u32),
        injury_days: *((player_ptr + OFF_INJURY_DAYS) as *const i32),
    };
    with_registry(|reg| {
        reg.snapshots.insert(player_ptr, snap);
    });
}

pub fn has_player_snapshot(player_ptr: usize) -> bool {
    with_registry(|reg| reg.snapshots.contains_key(&player_ptr))
}

pub unsafe fn restore_player_snapshot(player_ptr: usize) -> bool {
    if player_ptr < 0x10000 {
        return false;
    }
    let Some(snap) = with_registry(|reg| reg.snapshots.get(&player_ptr).cloned()) else {
        return false;
    };
    *((player_ptr + OFF_BAT_ABILITY) as *mut i32) = snap.bat_ab;
    *((player_ptr + OFF_BOWL_ABILITY) as *mut i32) = snap.bowl_ab;
    *((player_ptr + OFF_BAT_AGGR_FC) as *mut i32) = snap.bat_aggr_fc;
    *((player_ptr + OFF_BAT_AGGR_OD) as *mut i32) = snap.bat_aggr_od;
    *((player_ptr + OFF_BOWL_AGGR_FC) as *mut i32) = snap.bowl_aggr_fc;
    *((player_ptr + OFF_BOWL_AGGR_OD) as *mut i32) = snap.bowl_aggr_od;
    *((player_ptr + OFF_FIELDING) as *mut i32) = snap.fielding;
    *((player_ptr + OFF_CATCHING) as *mut i32) = snap.catching;
    *((player_ptr + OFF_FITNESS_BITS) as *mut u32) = snap.fitness_raw;
    *((player_ptr + OFF_BAT_FORM) as *mut u8) = snap.bat_form;
    *((player_ptr + OFF_BOWL_FORM) as *mut u8) = snap.bowl_form;
    *((player_ptr + OFF_INJURY_BAN) as *mut u32) = snap.injury_ban;
    *((player_ptr + OFF_INJURY_DAYS) as *mut i32) = snap.injury_days;
    mark_modified(player_ptr);
    with_registry(|reg| {
        reg.form_overrides.remove(&player_ptr);
        reg.fit_overrides.remove(&player_ptr);
        if let Some(p) = reg.players.get_mut(&player_ptr) {
            p.bat_form_override = None;
            p.bowl_form_override = None;
        }
        reg.sync_match_mod_flags();
    });
    true
}

pub unsafe fn apply_team_preset_pct(player_ptr: usize, pct: i32) {
    if player_ptr < 0x10000 {
        return;
    }
    let clamped = pct.clamp(1, 1600);
    set_stat_pct(player_ptr, OFF_BAT_ABILITY, clamped, 1600);
    set_stat_pct(player_ptr, OFF_BOWL_ABILITY, clamped, 1600);
    set_stat_pct(player_ptr, OFF_FIELDING, clamped.min(100), 100);
    set_stat_pct(player_ptr, OFF_CATCHING, clamped.min(100), 100);
}

pub unsafe fn apply_god_mode_all_stats(player_ptr: usize, pct: i32) {
    set_form_pct(player_ptr, OFF_BAT_FORM, pct);
    set_form_pct(player_ptr, OFF_BOWL_FORM, pct);
    set_stat_pct(player_ptr, OFF_BAT_ABILITY, pct, 2000);
    set_stat_pct(player_ptr, OFF_BOWL_ABILITY, pct, 2000);
    set_stat_pct(player_ptr, OFF_BAT_AGGR_FC, pct, 2000);
    set_stat_pct(player_ptr, OFF_BAT_AGGR_OD, pct, 2000);
    set_stat_pct(player_ptr, OFF_BOWL_AGGR_FC, pct, 2000);
    set_stat_pct(player_ptr, OFF_BOWL_AGGR_OD, pct, 2000);
    set_stat_pct(player_ptr, OFF_FIELDING, pct, 2000);
    set_stat_pct(player_ptr, OFF_CATCHING, pct, 2000);
    set_scaled_bitfield_pct(player_ptr, OFF_BAT_COACH_EFF, 3, 0x7F, 100);
    set_scaled_bitfield_pct(player_ptr, OFF_BOWL_COACH_EFF, 7, 0x7F, 100);
    heal_player(player_ptr);
}

pub unsafe fn force_sunny_conditions(cond_ptr: usize) {
    if cond_ptr < 0x10000 {
        return;
    }
    let slots_ptr = *((cond_ptr + COND_OFF_WEATHER_DATA) as *const *const *mut i32);
    let count = *((cond_ptr + COND_OFF_WEATHER_COUNT) as *const i32);
    if !slots_ptr.is_null() && count > 0 && count <= 30 {
        for i in 0..(count as isize) {
            let slot = *slots_ptr.offset(i);
            if !slot.is_null() && (slot as usize) > 0x10000 {
                *slot.offset(0) = 10; // Very Sunny
                *slot.offset(1) = 0;  // Rain = 0
                *slot.offset(2) = 0;  // Little/No swing
            }
        }
    }
}

pub unsafe fn get_i32(ptr: usize, offset: usize) -> i32 {
    *((ptr + offset) as *const i32)
}

pub unsafe fn set_i32(ptr: usize, offset: usize, val: i32) {
    *((ptr + offset) as *mut i32) = val;
}

pub unsafe fn get_f32(ptr: usize, offset: usize) -> f32 {
    *((ptr + offset) as *const f32)
}

pub unsafe fn set_f32(ptr: usize, offset: usize, val: f32) {
    *((ptr + offset) as *mut f32) = val;
}

pub unsafe fn get_raw_bits(player_ptr: usize, offset: usize, shift: u32, mask: u32) -> u32 {
    if player_ptr < 0x10000 {
        return 0;
    }
    (*((player_ptr + offset) as *const u32) >> shift) & mask
}

pub unsafe fn set_raw_bits(player_ptr: usize, offset: usize, shift: u32, mask: u32, val: u32) {
    if player_ptr < 0x10000 {
        return;
    }
    let p = (player_ptr + offset) as *mut u32;
    *p = (*p & !(mask << shift)) | ((val & mask) << shift);
    mark_modified(player_ptr);
}

unsafe fn mark_modified(player_ptr: usize) {
    let flags_ptr = (player_ptr + OFF_FLAGS) as *mut u32;
    *flags_ptr |= 8;
}
