//! Structured multi-year match, scorecard, series & trophy logger for Cricket Captain 2026.
//!
//! Writes clean, graph-friendly CSV & JSON datasets plus human-readable Markdown scorecards:
//!   <game_dir>/cc26_logs/
//!     index.json
//!     matches_master.csv
//!     trophies_master.json
//!     trophies_master.csv
//!     seasons/
//!       <year>/
//!         season_summary.json
//!         <competition_slug>/
//!           series_matches.csv
//!           scorecards/
//!             <date>_<team1>_vs_<team2>_<id>.json
//!             <date>_<team1>_vs_<team2>_<id>.md

use crate::{player, IMAGE_BASE, VA_APP_STATE};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::ffi::CStr;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;

const VA_TROPHY_MGR: usize = 0x1408B_0350;      // DAT_1408b0350 (GETrophyManager*)
const VA_COMP_NAME_TABLE: usize = 0x14072_3C20; // DAT_140723c20 (stride 0x10)
const VA_COMP_NAME_OVR: usize = 0x14072_3F20;   // DAT_140723f20 (stride 0x10)
const VA_DAY_BUCKETS_LEN: usize = 0x14022_4BC0; // FUN_140224bc0(bucket) -> i32
const VA_DAY_BUCKET_GET: usize = 0x14022_4A40;  // FUN_140224a40(bucket, idx) -> fix_ptr
const VA_DB_TEAM_LOOKUP: usize = 0x1402E_1A40;  // FUN_1402e1a40(teams_db, id, &out) -> i32
const VA_DB_PLAYER_LOOKUP: usize = 0x14028_8F40;// FUN_140288f40(players_db, id, &out)

type DayLenFn = unsafe extern "C" fn(usize) -> i32;
type DayGetFn = unsafe extern "C" fn(usize, i32) -> usize;
type TeamLookupFn = unsafe extern "C" fn(usize, u16, *mut usize) -> i32;
type PlayerLookupFn = unsafe extern "C" fn(usize, u16, *mut usize) -> i32;

#[derive(Clone, Debug)]
pub struct BatEntry {
    pub pid: u16,
    pub name: String,
    pub runs: i32,
    pub balls: i32,
    pub fours: i32,
    pub sixes: i32,
    pub not_out: bool,
}

#[derive(Clone, Debug)]
pub struct BowlEntry {
    pub pid: u16,
    pub name: String,
    pub overs_str: String,
    pub balls: i32,
    pub maidens: i32,
    pub runs: i32,
    pub wickets: i32,
}

#[derive(Clone, Debug)]
pub struct InningsRecord {
    pub batting_team_id: u16,
    pub batting_team: String,
    pub bowling_team_id: u16,
    pub bowling_team: String,
    pub runs: i32,
    pub wickets: i32,
    pub balls: i32,
    pub overs_str: String,
    pub extras: i32,
    pub batsmen: Vec<BatEntry>,
    pub bowlers: Vec<BowlEntry>,
}

#[derive(Clone, Debug)]
pub struct MatchRecord {
    pub unique_key: String,
    pub season_year: i32,
    pub day_of_season: i32,
    pub date_str: String,
    pub comp_id: u32,
    pub competition: String,
    pub format: String,
    pub team1: String,
    pub team2: String,
    pub team1_score: String,
    pub team2_score: String,
    pub winner: String,
    pub result_summary: String,
    pub my_team_involved: bool,
    pub top_scorer: String,
    pub top_bowler: String,
    pub total_runs: i32,
    pub total_wickets: i32,
    pub innings: Vec<InningsRecord>,
}

#[derive(Clone, Debug)]
pub struct TrophyRecord {
    pub slot: usize,
    pub trophy_id: u32,
    pub trophy_name: String,
    pub year: i32,
    pub managed_teams: String,
}

pub struct LoggerState {
    pub initialized: bool,
    pub root_dir: PathBuf,
    pub seen_match_keys: HashSet<String>,
    pub matches: Vec<MatchRecord>,
    pub seen_trophy_count: usize,
    pub trophies: Vec<TrophyRecord>,
    pub last_status: String,
    pub frame_counter: u64,
}

impl LoggerState {
    fn new() -> Self {
        let root = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join("cc26_logs")))
            .unwrap_or_else(|| PathBuf::from("cc26_logs"));
        Self {
            initialized: false,
            root_dir: root,
            seen_match_keys: HashSet::new(),
            matches: Vec::new(),
            seen_trophy_count: 0,
            trophies: Vec::new(),
            last_status: "Ready — toggle Auto-Logger or click Log Snapshot".into(),
            frame_counter: 0,
        }
    }
}

pub static LOGGER: Mutex<Option<LoggerState>> = Mutex::new(None);

pub fn with_logger<F, R>(f: F) -> R
where
    F: FnOnce(&mut LoggerState) -> R,
{
    let mut guard = LOGGER.lock().unwrap();
    let st = guard.get_or_insert_with(LoggerState::new);
    if !st.initialized {
        st.initialized = true;
        load_persisted_keys(st);
    }
    f(st)
}

pub struct LoggerSummary {
    pub log_dir: String,
    pub matches_logged: usize,
    pub trophies_logged: usize,
    pub years_count: usize,
    pub last_status: String,
}

pub fn get_summary() -> LoggerSummary {
    with_logger(|st| {
        let years: BTreeSet<i32> = st.matches.iter().map(|m| m.season_year).collect();
        LoggerSummary {
            log_dir: st.root_dir.to_string_lossy().into_owned(),
            matches_logged: st.seen_match_keys.len().max(st.matches.len()),
            trophies_logged: st.trophies.len().max(st.seen_trophy_count),
            years_count: years.len(),
            last_status: st.last_status.clone(),
        }
    })
}

fn load_persisted_keys(st: &mut LoggerState) {
    let seen_file = st.root_dir.join(".seen_keys.txt");
    if let Ok(txt) = fs::read_to_string(&seen_file) {
        for line in txt.lines() {
            let t = line.trim();
            if !t.is_empty() && !t.starts_with('#') {
                st.seen_match_keys.insert(t.to_string());
            }
        }
    }
    let tr_file = st.root_dir.join(".seen_trophies.txt");
    if let Ok(txt) = fs::read_to_string(&tr_file) {
        for line in txt.lines() {
            let t = line.trim();
            if !t.is_empty() && !t.starts_with('#') {
                let parts: Vec<&str> = t.split('|').collect();
                if parts.len() >= 4 {
                    if let (Ok(slot), Ok(tid), Ok(year)) = (
                        parts[0].parse::<usize>(),
                        parts[1].parse::<u32>(),
                        parts[2].parse::<i32>(),
                    ) {
                        st.trophies.push(TrophyRecord {
                            slot,
                            trophy_id: tid,
                            trophy_name: parts[3].to_string(),
                            year,
                            managed_teams: parts.get(4).copied().unwrap_or("").to_string(),
                        });
                    }
                }
            }
        }
        st.seen_trophy_count = st.trophies.len();
    }
}

fn append_seen_key(st: &LoggerState, key: &str) {
    let _ = fs::create_dir_all(&st.root_dir);
    let path = st.root_dir.join(".seen_keys.txt");
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(f, "{}", key);
    }
}

fn append_seen_trophy(st: &LoggerState, tr: &TrophyRecord) {
    let _ = fs::create_dir_all(&st.root_dir);
    let path = st.root_dir.join(".seen_trophies.txt");
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(
            f,
            "{}|{}|{}|{}|{}",
            tr.slot, tr.trophy_id, tr.year, tr.trophy_name, tr.managed_teams
        );
    }
}

fn slugify(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut prev_us = false;
    for ch in s.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            prev_us = false;
        } else if !prev_us && !out.is_empty() {
            out.push('_');
            prev_us = true;
        }
    }
    while out.ends_with('_') {
        out.pop();
    }
    if out.is_empty() {
        "other".to_string()
    } else {
        out
    }
}

fn json_esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 4);
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {}
            c => out.push(c),
        }
    }
    out
}

fn csv_esc(s: &str) -> String {
    if s.contains(',') || s.contains('"') || s.contains('\n') || s.contains('\r') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

fn format_overs_from_balls(balls: i32, is_100: bool) -> String {
    if balls <= 0 {
        return "0".to_string();
    }
    if is_100 {
        format!("{}b", balls)
    } else {
        let ov = balls / 6;
        let rem = balls % 6;
        if rem == 0 {
            format!("{}", ov)
        } else {
            format!("{}.{}", ov, rem)
        }
    }
}

fn day_to_date_parts(season_year: i32, day_of_season: i32) -> (i32, i32, i32, &'static str) {
    let month_days: [(i32, &str, i32); 12] = [
        (4, "Apr", 30),
        (5, "May", 31),
        (6, "Jun", 30),
        (7, "Jul", 31),
        (8, "Aug", 31),
        (9, "Sep", 30),
        (10, "Oct", 31),
        (11, "Nov", 30),
        (12, "Dec", 31),
        (1, "Jan", 31),
        (2, "Feb", 28),
        (3, "Mar", 31),
    ];
    let mut d = day_of_season.max(1);
    for (m_num, m_name, len) in month_days {
        if d <= len {
            let cal_year = if m_num <= 3 { season_year + 1 } else { season_year };
            return (cal_year, m_num, d, m_name);
        }
        d -= len;
    }
    (season_year + 1, 3, 31, "Mar")
}

unsafe fn read_game_cstr_slot(addr: usize) -> Option<String> {
    if addr < 0x10000 {
        return None;
    }
    let ptr = *(addr as *const *const i8);
    if (ptr as usize) < 0x10000 {
        return None;
    }
    let s = CStr::from_ptr(ptr).to_string_lossy().trim().to_string();
    if s.is_empty() { None } else { Some(s) }
}

unsafe fn competition_name_and_format(base: usize, comp_id: u32) -> (String, String, bool) {
    let cid = comp_id & 0x7F;
    let is_100 = matches!(cid, 4 | 5 | 6);
    if cid < 0x30 {
        let ovr_entry = base + (VA_COMP_NAME_OVR - IMAGE_BASE) + (cid as usize) * 16;
        let def_entry = base + (VA_COMP_NAME_TABLE - IMAGE_BASE) + (cid as usize) * 16;
        let name = read_game_cstr_slot(ovr_entry)
            .or_else(|| read_game_cstr_slot(def_entry))
            .unwrap_or_else(|| format!("Competition #{}", cid));
        let low = name.to_ascii_lowercase();
        let fmt = if low.contains("100") || low.contains("hundred") {
            "100-Ball"
        } else if low.contains("20") || low.contains("ipl") || low.contains("blast") || low.contains("big bash") || low.contains("super smash") || low.contains("cpl") || low.contains("psl") || low.contains("sa20") || low.contains("ilt20") || low.contains("mlc") {
            "T20"
        } else if low.contains("one day") || low.contains("od") || low.contains("list a") || low.contains("50") {
            "One Day"
        } else {
            "First Class"
        };
        return (name, fmt.to_string(), is_100);
    }

    let (name, fmt) = match cid {
        0x30 => ("World League", "First Class"),
        0x31 => ("World Cup", "ODI"),
        0x32 => ("T20 World Cup", "T20I"),
        0x33 => ("ODI Tournament", "ODI"),
        0x34 => ("Int T20 Tournament", "T20I"),
        0x35 => ("Test Match", "Test"),
        0x36 => ("One Day International", "ODI"),
        0x37 => ("Champions Cup", "ODI"),
        0x38 => ("Asia Cup ODI", "ODI"),
        0x39 => ("Asia Cup T20", "T20I"),
        0x3A => ("Three Day Friendly", "First Class"),
        0x3B => ("One Day Friendly", "One Day"),
        0x3C => ("Second Team 3-Day", "First Class"),
        0x3D => ("University Match", "First Class"),
        0x3E => ("20 Over International", "T20I"),
        0x3F => ("One Day Match", "One Day"),
        0x40 => ("First Class Match", "First Class"),
        0x41 => ("20 Over Match", "T20"),
        0x42 => ("Net ODI", "ODI"),
        0x43 => ("Net Test Match", "Test"),
        0x44 => ("Net T20I Match", "T20I"),
        0x45 => ("20 Over Friendly", "T20"),
        0x46 => ("Second Team OD", "One Day"),
        0x47 => ("Second Team T20", "T20"),
        0x48 => ("Net Practice", "Net"),
        0x49 => ("Champions Trophy", "ODI"),
        0x4A..=0x4E => ("Special Trophy", "Tournament"),
        _ => ("Competition", "Match"),
    };
    (name.to_string(), fmt.to_string(), false)
}

unsafe fn lookup_team_name(base: usize, teams_db: usize, tid: u16) -> String {
    if tid == 0 || teams_db < 0x10000 {
        return format!("Team_{}", tid);
    }
    let f: TeamLookupFn = std::mem::transmute(base + (VA_DB_TEAM_LOOKUP - IMAGE_BASE));
    let mut tptr: usize = 0;
    if f(teams_db, tid, &mut tptr) != 0 && tptr > 0x10000 {
        let nm = player::read_cstring_a(tptr + player::TEAM_OFF_NAME_CSTR);
        if !nm.is_empty() {
            return nm;
        }
    }
    format!("Team_{}", tid)
}

unsafe fn lookup_player_name(base: usize, players_db: usize, pid: u16) -> String {
    if pid == 0 || players_db < 0x10000 {
        return format!("Player_{}", pid);
    }
    let f: PlayerLookupFn = std::mem::transmute(base + (VA_DB_PLAYER_LOOKUP - IMAGE_BASE));
    let mut pptr: usize = 0;
    f(players_db, pid, &mut pptr);
    if pptr > 0x10000 {
        return player::read_first_name(pptr);
    }
    format!("Player_{}", pid)
}

unsafe fn read_cr_result(
    base: usize,
    players_db: usize,
    teams_db: usize,
    season_year: i32,
    fix_ptr: usize,
    my_team_names: &HashSet<String>,
) -> Option<MatchRecord> {
    if fix_ptr < 0x10000 {
        return None;
    }
    let flags = *((fix_ptr + 0x64) as *const u32);
    let has_archived_result = (flags & 0x8000) != 0 && *((fix_ptr + 0x40) as *const usize) > 0x10000;
    let cr_match = *((fix_ptr + 0x18) as *const usize);
    let has_live_match = !has_archived_result && cr_match > 0x10000 && *((cr_match + 0x90) as *const i32) != 0;
    if !has_archived_result && !has_live_match {
        return None;
    }

    let day_raw = *((fix_ptr + 0x08) as *const i32);
    let day_of_season = (day_raw << 22) >> 22;
    if !(1..=400).contains(&day_of_season) {
        return None;
    }
    let comp_word = *((fix_ptr + 0x68) as *const u32);
    let comp_id = comp_word & 0x7F;
    let (competition, format, is_100) = competition_name_and_format(base, comp_id);
    let (cal_year, month_num, day_num, _) = day_to_date_parts(season_year, day_of_season);
    let date_str = format!("{:04}-{:02}-{:02}", cal_year, month_num, day_num);

    let mut innings_list = Vec::new();
    let mut best_bat_runs = -1i32;
    let mut top_scorer = String::new();
    let mut best_bowl_wkts = -1i32;
    let mut best_bowl_runs = 9999i32;
    let mut top_bowler = String::new();
    let mut total_runs = 0i32;
    let mut total_wickets = 0i32;

    if has_archived_result {
        for slot_off in [0x40usize, 0x48, 0x50, 0x58] {
            let inn = *((fix_ptr + slot_off) as *const usize);
            if inn < 0x10000 {
                continue;
            }
            let bat_tid = *((inn + 0x210) as *const u16);
            let bowl_tid = *((inn + 0x212) as *const u16);
            if bat_tid == 0 || bowl_tid == 0 {
                continue;
            }
            let bat_team = lookup_team_name(base, teams_db, bat_tid);
            let bowl_team = lookup_team_name(base, teams_db, bowl_tid);

            let extras = *((inn + 0x214) as *const i32)
                + *((inn + 0x218) as *const i32)
                + *((inn + 0x21C) as *const i32)
                + *((inn + 0x220) as *const i32);
            let wickets = *((inn + 0x228) as *const i32);
            let balls = *((inn + 0x22C) as *const i32);
            let runs = *((inn + 0x230) as *const i32);
            total_runs += runs.max(0);
            total_wickets += wickets.clamp(0, 10);

            let mut batsmen = Vec::new();
            for i in 0..11usize {
                let b_runs = *((inn + 0x6C + i * 4) as *const i32);
                if b_runs < 0 {
                    continue;
                }
                let pid = *((inn + 0x08 + i * 2) as *const u16);
                if pid == 0 {
                    continue;
                }
                let b_balls = (*((inn + 0x98 + i * 4) as *const i32)).max(0);
                let fours = (*((inn + 0xC4 + i * 4) as *const i32)).max(0);
                let sixes = (*((inn + 0xF0 + i * 4) as *const i32)).max(0);
                let dis_id = *((inn + 0x56 + i * 2) as *const u16);
                let name = lookup_player_name(base, players_db, pid);
                if b_runs > best_bat_runs {
                    best_bat_runs = b_runs;
                    top_scorer = format!("{} {} ({})", name, b_runs, b_balls);
                }
                batsmen.push(BatEntry {
                    pid,
                    name,
                    runs: b_runs,
                    balls: b_balls,
                    fours,
                    sixes,
                    not_out: dis_id == 0,
                });
            }

            let mut bowlers = Vec::new();
            for i in 0..11usize {
                let b_raw = *((inn + 0x134 + i * 4) as *const i32);
                if b_raw == 0 {
                    continue;
                }
                let pid = *((inn + 0x11C + i * 2) as *const u16);
                if pid == 0 {
                    continue;
                }
                let r_conceded = if is_100 {
                    *((inn + 0x18C + i * 4) as *const i32)
                } else {
                    *((inn + 0x160 + i * 4) as *const i32)
                };
                let wkts = (*((inn + 0x1B8 + i * 4) as *const i32)).max(0);
                let maidens = (*((inn + 0x1E4 + i * 4) as *const i32)).max(0);
                let (ov_str, b_balls) = if is_100 {
                    (format!("{}b", b_raw), b_raw)
                } else {
                    let ov = b_raw / 10;
                    let rem = b_raw % 10;
                    let s = if rem == 0 { format!("{}", ov) } else { format!("{}.{}", ov, rem) };
                    (s, ov * 6 + rem)
                };
                let name = lookup_player_name(base, players_db, pid);
                if wkts > best_bowl_wkts || (wkts == best_bowl_wkts && r_conceded < best_bowl_runs) {
                    best_bowl_wkts = wkts;
                    best_bowl_runs = r_conceded;
                    top_bowler = format!("{} {}/{}", name, wkts, r_conceded);
                }
                bowlers.push(BowlEntry {
                    pid,
                    name,
                    overs_str: ov_str,
                    balls: b_balls,
                    maidens,
                    runs: r_conceded,
                    wickets: wkts,
                });
            }

            innings_list.push(InningsRecord {
                batting_team_id: bat_tid,
                batting_team: bat_team,
                bowling_team_id: bowl_tid,
                bowling_team: bowl_team,
                runs,
                wickets,
                balls,
                overs_str: format_overs_from_balls(balls, is_100),
                extras,
                batsmen,
                bowlers,
            });
        }
    } else {
        // Read live/unarchived CrMatch (cr_match + 0x40..0x58 -> CrMatchInnings)
        for slot_off in [0x40usize, 0x48, 0x50, 0x58] {
            let inn = *((cr_match + slot_off) as *const usize);
            if inn < 0x10000 {
                continue;
            }
            let bat_tid = *((inn + 0x5A) as *const u16);
            let bowl_tid = *((inn + 0x5C) as *const u16);
            if bat_tid == 0 || bowl_tid == 0 {
                continue;
            }
            let bat_team = lookup_team_name(base, teams_db, bat_tid);
            let bowl_team = lookup_team_name(base, teams_db, bowl_tid);

            let runs = *((inn + 0x10) as *const i32);
            let balls = *((inn + 0x14) as *const i32);
            let wickets = *((inn + 0x18) as *const i32);
            let extras = *((inn + 0x20) as *const i32);
            if runs == 0 && balls == 0 && wickets == 0 {
                continue;
            }
            total_runs += runs.max(0);
            total_wickets += wickets.clamp(0, 10);

            let mut batsmen = Vec::new();
            for i in 0..11usize {
                let b_ptr = inn + 0xB8 + i * 0x60;
                let p_ptr = *((b_ptr + 0x08) as *const usize);
                if p_ptr < 0x10000 {
                    continue;
                }
                let b_balls = *((b_ptr + 0x1C) as *const i32);
                let b_runs = *((b_ptr + 0x10) as *const i32);
                if b_balls <= 0 && b_runs <= 0 {
                    continue;
                }
                let fours = (*((b_ptr + 0x34) as *const i32)).max(0);
                let sixes = (*((b_ptr + 0x40) as *const i32)).max(0);
                let pid = player::read_player_id(p_ptr);
                let name = player::read_first_name(p_ptr);
                if b_runs > best_bat_runs {
                    best_bat_runs = b_runs;
                    top_scorer = format!("{} {} ({})", name, b_runs, b_balls);
                }
                batsmen.push(BatEntry {
                    pid,
                    name,
                    runs: b_runs,
                    balls: b_balls.max(0),
                    fours,
                    sixes,
                    not_out: *((b_ptr + 0x28) as *const i32) == 0,
                });
            }

            let mut bowlers = Vec::new();
            for i in 0..11usize {
                let w_ptr = inn + 0x4D8 + i * 0x30;
                let p_ptr = *((w_ptr + 0x08) as *const usize);
                if p_ptr < 0x10000 {
                    continue;
                }
                let b_balls = *((w_ptr + 0x10) as *const u16) as i32;
                if b_balls == 0 {
                    continue;
                }
                let maidens = *((w_ptr + 0x12) as *const u16) as i32;
                let r_conceded = *((w_ptr + 0x18) as *const u16) as i32;
                let wkts = *((w_ptr + 0x1A) as *const u8) as i32;
                let pid = player::read_player_id(p_ptr);
                let name = player::read_first_name(p_ptr);
                if wkts > best_bowl_wkts || (wkts == best_bowl_wkts && r_conceded < best_bowl_runs) {
                    best_bowl_wkts = wkts;
                    best_bowl_runs = r_conceded;
                    top_bowler = format!("{} {}/{}", name, wkts, r_conceded);
                }
                bowlers.push(BowlEntry {
                    pid,
                    name,
                    overs_str: format_overs_from_balls(b_balls, is_100),
                    balls: b_balls,
                    maidens,
                    runs: r_conceded,
                    wickets: wkts,
                });
            }

            innings_list.push(InningsRecord {
                batting_team_id: bat_tid,
                batting_team: bat_team,
                bowling_team_id: bowl_tid,
                bowling_team: bowl_team,
                runs,
                wickets,
                balls,
                overs_str: format_overs_from_balls(balls, is_100),
                extras,
                batsmen,
                bowlers,
            });
        }
    }

    if innings_list.is_empty() {
        return None;
    }

    let t1_id = innings_list[0].batting_team_id;
    let t1 = innings_list[0].batting_team.clone();
    let t2 = innings_list[0].bowling_team.clone();

    let fmt_team_totals = |tid: u16| -> String {
        let parts: Vec<String> = innings_list
            .iter()
            .filter(|i| i.batting_team_id == tid)
            .map(|i| {
                if i.wickets >= 10 {
                    format!("{}", i.runs)
                } else {
                    format!("{}/{}", i.runs, i.wickets)
                }
            })
            .collect();
        if parts.is_empty() { "-".to_string() } else { parts.join(" & ") }
    };
    let team1_score = fmt_team_totals(t1_id);
    let team2_score = fmt_team_totals(innings_list[0].bowling_team_id);

    let (winner, result_summary) = if has_archived_result {
        let outcome_bits = flags & 3;
        let side_flag = *((fix_ptr + 0x28) as *const i32);
        match outcome_bits {
            2 => ("Draw / No Result".to_string(), format!("{} ({}) drew/NR vs {} ({})", t1, team1_score, t2, team2_score)),
            3 => ("Tie".to_string(), format!("{} ({}) tied with {} ({})", t1, team1_score, t2, team2_score)),
            _ => {
                let win_team = if side_flag != 0 { t1.clone() } else { t2.clone() };
                let lose_team = if side_flag != 0 { t2.clone() } else { t1.clone() };
                (
                    win_team.clone(),
                    format!("{} beat {} ({}: {} | {}: {})", win_team, lose_team, t1, team1_score, t2, team2_score),
                )
            }
        }
    } else {
        let side_flag = *((cr_match + 0x14) as *const i32);
        let win_team = if side_flag == 0 { t1.clone() } else { t2.clone() };
        let lose_team = if side_flag == 0 { t2.clone() } else { t1.clone() };
        (
            win_team.clone(),
            format!("{} beat {} ({}: {} | {}: {})", win_team, lose_team, t1, team1_score, t2, team2_score),
        )
    };

    let my_team_involved = my_team_names.contains(&t1) || my_team_names.contains(&t2);
    let unique_key = format!(
        "{}_{}_{}_{}_{}_{}",
        season_year,
        day_of_season,
        comp_id,
        innings_list[0].batting_team_id,
        innings_list[0].bowling_team_id,
        innings_list.iter().map(|i| i.runs.to_string()).collect::<Vec<_>>().join("-")
    );

    Some(MatchRecord {
        unique_key,
        season_year,
        day_of_season,
        date_str,
        comp_id,
        competition,
        format,
        team1: t1,
        team2: t2,
        team1_score,
        team2_score,
        winner,
        result_summary,
        my_team_involved,
        top_scorer,
        top_bowler,
        total_runs,
        total_wickets,
        innings: innings_list,
    })
}

fn write_scorecard_files(st: &LoggerState, m: &MatchRecord) -> Option<String> {
    let year_dir = st.root_dir.join("seasons").join(format!("{}", m.season_year));
    let comp_slug = slugify(&m.competition);
    let comp_dir = year_dir.join(&comp_slug);
    let sc_dir = comp_dir.join("scorecards");
    fs::create_dir_all(&sc_dir).ok()?;

    let fname_base = format!(
        "{}_{}_vs_{}_d{}",
        m.date_str,
        slugify(&m.team1),
        slugify(&m.team2),
        m.day_of_season
    );
    let json_path = sc_dir.join(format!("{}.json", fname_base));
    let md_path = sc_dir.join(format!("{}.md", fname_base));
    let rel_sc_path = format!("seasons/{}/{}/scorecards/{}.json", m.season_year, comp_slug, fname_base);

    // Build rich JSON scorecard
    let mut j = String::with_capacity(2048);
    j.push_str("{\n");
    j.push_str(&format!("  \"unique_key\": \"{}\",\n", json_esc(&m.unique_key)));
    j.push_str(&format!("  \"season_year\": {},\n", m.season_year));
    j.push_str(&format!("  \"day_of_season\": {},\n", m.day_of_season));
    j.push_str(&format!("  \"date\": \"{}\",\n", json_esc(&m.date_str)));
    j.push_str(&format!("  \"comp_id\": {},\n", m.comp_id));
    j.push_str(&format!("  \"competition\": \"{}\",\n", json_esc(&m.competition)));
    j.push_str(&format!("  \"format\": \"{}\",\n", json_esc(&m.format)));
    j.push_str(&format!("  \"team1\": \"{}\",\n", json_esc(&m.team1)));
    j.push_str(&format!("  \"team1_score\": \"{}\",\n", json_esc(&m.team1_score)));
    j.push_str(&format!("  \"team2\": \"{}\",\n", json_esc(&m.team2)));
    j.push_str(&format!("  \"team2_score\": \"{}\",\n", json_esc(&m.team2_score)));
    j.push_str(&format!("  \"winner\": \"{}\",\n", json_esc(&m.winner)));
    j.push_str(&format!("  \"result_summary\": \"{}\",\n", json_esc(&m.result_summary)));
    j.push_str(&format!("  \"my_team_involved\": {},\n", m.my_team_involved));
    j.push_str(&format!("  \"top_scorer\": \"{}\",\n", json_esc(&m.top_scorer)));
    j.push_str(&format!("  \"top_bowler\": \"{}\",\n", json_esc(&m.top_bowler)));
    j.push_str("  \"innings\": [\n");
    for (ii, inn) in m.innings.iter().enumerate() {
        j.push_str("    {\n");
        j.push_str(&format!("      \"innings_no\": {},\n", ii + 1));
        j.push_str(&format!("      \"batting_team\": \"{}\",\n", json_esc(&inn.batting_team)));
        j.push_str(&format!("      \"bowling_team\": \"{}\",\n", json_esc(&inn.bowling_team)));
        j.push_str(&format!("      \"runs\": {},\n", inn.runs));
        j.push_str(&format!("      \"wickets\": {},\n", inn.wickets));
        j.push_str(&format!("      \"overs\": \"{}\",\n", json_esc(&inn.overs_str)));
        j.push_str(&format!("      \"balls\": {},\n", inn.balls));
        j.push_str(&format!("      \"extras\": {},\n", inn.extras));
        j.push_str("      \"batting\": [\n");
        for (bi, b) in inn.batsmen.iter().enumerate() {
            let sr = if b.balls > 0 { (b.runs as f64) * 100.0 / (b.balls as f64) } else { 0.0 };
            j.push_str(&format!(
                "        {{\"player_id\": {}, \"name\": \"{}\", \"runs\": {}, \"balls\": {}, \"fours\": {}, \"sixes\": {}, \"strike_rate\": {:.1}, \"not_out\": {}}}{}\n",
                b.pid, json_esc(&b.name), b.runs, b.balls, b.fours, b.sixes, sr, b.not_out,
                if bi + 1 < inn.batsmen.len() { "," } else { "" }
            ));
        }
        j.push_str("      ],\n      \"bowling\": [\n");
        for (wi, w) in inn.bowlers.iter().enumerate() {
            let econ = if w.balls > 0 { (w.runs as f64) * 6.0 / (w.balls as f64) } else { 0.0 };
            j.push_str(&format!(
                "        {{\"player_id\": {}, \"name\": \"{}\", \"overs\": \"{}\", \"maidens\": {}, \"runs\": {}, \"wickets\": {}, \"economy\": {:.2}}}{}\n",
                w.pid, json_esc(&w.name), json_esc(&w.overs_str), w.maidens, w.runs, w.wickets, econ,
                if wi + 1 < inn.bowlers.len() { "," } else { "" }
            ));
        }
        j.push_str("      ]\n    }");
        if ii + 1 < m.innings.len() {
            j.push(',');
        }
        j.push('\n');
    }
    j.push_str("  ]\n}\n");
    let _ = fs::write(&json_path, j);

    // Build readable Markdown scorecard
    let mut md = String::with_capacity(2048);
    md.push_str(&format!("# {} vs {} — {}\n\n", m.team1, m.team2, m.competition));
    md.push_str(&format!("- **Date:** {} (Season {})\n", m.date_str, m.season_year));
    md.push_str(&format!("- **Format:** {}\n", m.format));
    md.push_str(&format!("- **Result:** {}\n", m.result_summary));
    if !m.top_scorer.is_empty() {
        md.push_str(&format!("- **Top Scorer:** {}\n", m.top_scorer));
    }
    if !m.top_bowler.is_empty() {
        md.push_str(&format!("- **Top Bowler:** {}\n", m.top_bowler));
    }
    md.push('\n');

    for (ii, inn) in m.innings.iter().enumerate() {
        md.push_str(&format!(
            "## Innings {}: {} ({}/{}, {} ov, Extras {})\n\n",
            ii + 1, inn.batting_team, inn.runs, inn.wickets, inn.overs_str, inn.extras
        ));
        md.push_str("| Batter | Runs | Balls | 4s | 6s | SR |\n");
        md.push_str("| --- | ---: | ---: | ---: | ---: | ---: |\n");
        for b in &inn.batsmen {
            let sr = if b.balls > 0 { (b.runs as f64) * 100.0 / (b.balls as f64) } else { 0.0 };
            let star = if b.not_out { "*" } else { "" };
            md.push_str(&format!(
                "| {}{} | {} | {} | {} | {} | {:.1} |\n",
                b.name, star, b.runs, b.balls, b.fours, b.sixes, sr
            ));
        }
        md.push_str("\n| Bowler | Overs | M | Runs | Wkts | Econ |\n");
        md.push_str("| --- | ---: | ---: | ---: | ---: | ---: |\n");
        for w in &inn.bowlers {
            let econ = if w.balls > 0 { (w.runs as f64) * 6.0 / (w.balls as f64) } else { 0.0 };
            md.push_str(&format!(
                "| {} | {} | {} | {} | {} | {:.2} |\n",
                w.name, w.overs_str, w.maidens, w.runs, w.wickets, econ
            ));
        }
        md.push('\n');
    }
    let _ = fs::write(&md_path, md);

    // Append row to series CSV & global master CSV
    let csv_hdr = "season_year,date,day_of_season,competition,format,team1,team1_score,team2,team2_score,winner,my_team,total_runs,total_wickets,top_scorer,top_bowler,scorecard_file\n";
    let csv_row = format!(
        "{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}\n",
        m.season_year,
        csv_esc(&m.date_str),
        m.day_of_season,
        csv_esc(&m.competition),
        csv_esc(&m.format),
        csv_esc(&m.team1),
        csv_esc(&m.team1_score),
        csv_esc(&m.team2),
        csv_esc(&m.team2_score),
        csv_esc(&m.winner),
        if m.my_team_involved { 1 } else { 0 },
        m.total_runs,
        m.total_wickets,
        csv_esc(&m.top_scorer),
        csv_esc(&m.top_bowler),
        csv_esc(&rel_sc_path),
    );

    let series_csv = comp_dir.join("series_matches.csv");
    let need_shdr = !series_csv.exists();
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&series_csv) {
        if need_shdr {
            let _ = f.write_all(csv_hdr.as_bytes());
        }
        let _ = f.write_all(csv_row.as_bytes());
    }

    let master_csv = st.root_dir.join("matches_master.csv");
    let need_mhdr = !master_csv.exists();
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&master_csv) {
        if need_mhdr {
            let _ = f.write_all(csv_hdr.as_bytes());
        }
        let _ = f.write_all(csv_row.as_bytes());
    }

    if m.my_team_involved {
        let my_csv = st.root_dir.join("matches_my_team.csv");
        let need_myhdr = !my_csv.exists();
        if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&my_csv) {
            if need_myhdr {
                let _ = f.write_all(csv_hdr.as_bytes());
            }
            let _ = f.write_all(csv_row.as_bytes());
        }
    }

    Some(rel_sc_path)
}

fn rewrite_summaries_and_trophies(st: &LoggerState) {
    let _ = fs::create_dir_all(&st.root_dir);

    // Per-season JSON summary
    let mut by_year: BTreeMap<i32, Vec<&MatchRecord>> = BTreeMap::new();
    for m in &st.matches {
        by_year.entry(m.season_year).or_default().push(m);
    }
    for (&yr, list) in &by_year {
        let ydir = st.root_dir.join("seasons").join(format!("{}", yr));
        let _ = fs::create_dir_all(&ydir);
        let my_m = list.iter().filter(|m| m.my_team_involved).count();
        let tr_yr: Vec<&TrophyRecord> = st.trophies.iter().filter(|t| t.year == yr).collect();
        let mut comps: BTreeMap<&str, usize> = BTreeMap::new();
        let mut total_r = 0i64;
        let mut total_w = 0i64;
        for m in list {
            *comps.entry(m.competition.as_str()).or_insert(0) += 1;
            total_r += m.total_runs as i64;
            total_w += m.total_wickets as i64;
        }
        let mut s = String::new();
        s.push_str("{\n");
        s.push_str(&format!("  \"season_year\": {},\n", yr));
        s.push_str(&format!("  \"matches_logged\": {},\n", list.len()));
        s.push_str(&format!("  \"my_team_matches\": {},\n", my_m));
        s.push_str(&format!("  \"total_runs_scored\": {},\n", total_r));
        s.push_str(&format!("  \"total_wickets_fallen\": {},\n", total_w));
        s.push_str(&format!("  \"trophies_won\": {},\n", tr_yr.len()));
        s.push_str("  \"competitions\": {\n");
        for (idx, (cname, cnt)) in comps.iter().enumerate() {
            s.push_str(&format!(
                "    \"{}\": {}{}\n",
                json_esc(cname),
                cnt,
                if idx + 1 < comps.len() { "," } else { "" }
            ));
        }
        s.push_str("  },\n  \"trophies\": [\n");
        for (idx, tr) in tr_yr.iter().enumerate() {
            s.push_str(&format!(
                "    {{\"trophy_id\": {}, \"name\": \"{}\", \"teams\": \"{}\"}}{}\n",
                tr.trophy_id,
                json_esc(&tr.trophy_name),
                json_esc(&tr.managed_teams),
                if idx + 1 < tr_yr.len() { "," } else { "" }
            ));
        }
        s.push_str("  ]\n}\n");
        let _ = fs::write(ydir.join("season_summary.json"), s);
    }

    // Master trophy JSON & CSV
    let mut tj = String::from("[\n");
    let mut tc = String::from("slot,year,trophy_id,trophy_name,managed_teams\n");
    for (idx, tr) in st.trophies.iter().enumerate() {
        tj.push_str(&format!(
            "  {{\"slot\": {}, \"year\": {}, \"trophy_id\": {}, \"name\": \"{}\", \"managed_teams\": \"{}\"}}{}\n",
            tr.slot, tr.year, tr.trophy_id, json_esc(&tr.trophy_name), json_esc(&tr.managed_teams),
            if idx + 1 < st.trophies.len() { "," } else { "" }
        ));
        tc.push_str(&format!(
            "{},{},{},{},{}\n",
            tr.slot, tr.year, tr.trophy_id, csv_esc(&tr.trophy_name), csv_esc(&tr.managed_teams)
        ));
    }
    tj.push_str("]\n");
    let _ = fs::write(st.root_dir.join("trophies_master.json"), tj);
    let _ = fs::write(st.root_dir.join("trophies_master.csv"), tc);

    // Top-level career index.json
    let years: Vec<i32> = by_year.keys().copied().collect();
    let mut idx = String::new();
    idx.push_str("{\n");
    idx.push_str(&format!("  \"total_matches_logged\": {},\n", st.seen_match_keys.len().max(st.matches.len())));
    idx.push_str(&format!("  \"session_matches_parsed\": {},\n", st.matches.len()));
    idx.push_str(&format!("  \"total_trophies_logged\": {},\n", st.trophies.len()));
    idx.push_str(&format!(
        "  \"years_tracked\": [{}],\n",
        years.iter().map(|y| y.to_string()).collect::<Vec<_>>().join(", ")
    ));
    idx.push_str(&format!("  \"root_folder\": \"{}\"\n", json_esc(&st.root_dir.to_string_lossy())));
    idx.push_str("}\n");
    let _ = fs::write(st.root_dir.join("index.json"), idx);
}

pub unsafe fn current_season_year(base: usize) -> i32 {
    let app = *((base + (VA_APP_STATE - IMAGE_BASE)) as *const usize);
    if app < 0x10000 {
        return 2026;
    }
    let engine = *((app + 0x688) as *const usize);
    if engine < 0x10000 {
        return 2026;
    }
    let comp_mgr = *((engine + 0x378) as *const usize);
    if comp_mgr < 0x10000 {
        return 2026;
    }
    let yr = *((comp_mgr + 0x0C) as *const i32);
    if (1900..=2200).contains(&yr) { yr } else { 2026 }
}

fn trophy_label(tid: u32) -> String {
    match tid {
        5 => "Century (100+ Runs)".to_string(),
        6 => "Half-Century (50+ Runs)".to_string(),
        7 => "Double Century (200+ Runs)".to_string(),
        8 => "Triple Century (300+ Runs)".to_string(),
        0x27..=0x2B => format!("Major Tournament / Title (#{})", tid),
        0x33 => "10-Wicket Match Haul".to_string(),
        0x37 => "Team Century Milestone".to_string(),
        _ => format!("Trophy / Milestone #{}", tid),
    }
}

pub unsafe fn on_trophy_awarded(trophy_id: u32) {
    let Some(&base) = crate::EXE_BASE.get() else {
        return;
    };
    let tname = trophy_label(trophy_id);
    let yr = current_season_year(base);
    let teams: Vec<String> = crate::get_my_teams()
        .into_iter()
        .map(|t| player::read_cstring_a(t + player::TEAM_OFF_NAME_CSTR))
        .filter(|s| !s.is_empty())
        .collect();
    let team_str = teams.join(" / ");

    with_logger(|st| {
        let slot = st.trophies.len();
        let tr = TrophyRecord {
            slot,
            trophy_id,
            trophy_name: tname.clone(),
            year: yr,
            managed_teams: team_str,
        };
        append_seen_trophy(st, &tr);
        st.trophies.push(tr);
        st.seen_trophy_count = st.trophies.len();
        rewrite_summaries_and_trophies(st);
        st.last_status = format!("Logged trophy: {} ({})", tname, yr);
    });
}

pub unsafe fn scan_and_log_all(my_team_only: bool) -> (usize, usize) {
    let Some(&base) = crate::EXE_BASE.get() else {
        return (0, 0);
    };
    let app = *((base + (VA_APP_STATE - IMAGE_BASE)) as *const usize);
    if app < 0x10000 {
        return (0, 0);
    }
    let engine = *((app + 0x688) as *const usize);
    if engine < 0x10000 {
        return (0, 0);
    }
    let comp_mgr = *((engine + 0x378) as *const usize);
    let db = *((engine + 0x380) as *const usize);
    if comp_mgr < 0x10000 || db < 0x10000 {
        return (0, 0);
    }
    let players_db = db + 0xE8;
    let teams_db = db + 0x228;
    let season_year = *((comp_mgr + 0x0C) as *const i32);
    if !(1900..=2200).contains(&season_year) {
        return (0, 0);
    }

    let my_teams: Vec<String> = crate::get_my_teams()
        .into_iter()
        .map(|t| player::read_cstring_a(t + player::TEAM_OFF_NAME_CSTR))
        .filter(|s| !s.is_empty())
        .collect();
    let my_set: HashSet<String> = my_teams.iter().cloned().collect();
    let managed_str = my_teams.join(" / ");

    let day_len: DayLenFn = std::mem::transmute(base + (VA_DAY_BUCKETS_LEN - IMAGE_BASE));
    let day_get: DayGetFn = std::mem::transmute(base + (VA_DAY_BUCKET_GET - IMAGE_BASE));

    let mut new_matches = 0usize;
    let mut new_trophies = 0usize;

    with_logger(|st| {
        for d in 0..365usize {
            let bucket = comp_mgr + 0x10 + d * 0x1C;
            let cnt = day_len(bucket);
            if cnt <= 0 || cnt > 256 {
                continue;
            }
            for idx in 0..cnt {
                let fix = day_get(bucket, idx);
                if fix < 0x10000 {
                    continue;
                }
                if let Some(m) = read_cr_result(base, players_db, teams_db, season_year, fix, &my_set) {
                    if my_team_only && !m.my_team_involved {
                        continue;
                    }
                    if !st.seen_match_keys.contains(&m.unique_key) {
                        let _ = write_scorecard_files(st, &m);
                        append_seen_key(st, &m.unique_key);
                        st.seen_match_keys.insert(m.unique_key.clone());
                        st.matches.push(m);
                        new_matches += 1;
                    }
                }
            }
        }

        // Sync trophy manager cabinet (DAT_1408b0350)
        let trophy_mgr = *((base + (VA_TROPHY_MGR - IMAGE_BASE)) as *const usize);
        if trophy_mgr > 0x10000 {
            let cnt = *((trophy_mgr + 0x14) as *const i32);
            let ptr = *((trophy_mgr + 0x28) as *const *const u32);
            if cnt > 0 && (cnt as usize) <= 4096 && !ptr.is_null() && (ptr as usize) > 0x10000 {
                let n = cnt as usize;
                let have = st.trophies.len();
                if n > have {
                    for slot in have..n {
                        let tid = *ptr.add(slot);
                        let tname = trophy_label(tid);
                        let tr = TrophyRecord {
                            slot,
                            trophy_id: tid,
                            trophy_name: tname,
                            year: season_year,
                            managed_teams: managed_str.clone(),
                        };
                        append_seen_trophy(st, &tr);
                        st.trophies.push(tr);
                        new_trophies += 1;
                    }
                    st.seen_trophy_count = st.trophies.len();
                }
            }
        }

        if new_matches > 0 || new_trophies > 0 {
            rewrite_summaries_and_trophies(st);
            st.last_status = format!(
                "Logged +{} matches & +{} trophies (Total: {} / {})",
                new_matches,
                new_trophies,
                st.seen_match_keys.len(),
                st.trophies.len()
            );
        }
    });

    (new_matches, new_trophies)
}
