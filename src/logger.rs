//! Nuanced multi-year match, dismissal/wicket breakdown, tournament & player story logger.
//!
//! Writes structured, graph-friendly CSV & JSON datasets plus human-readable Markdown stories:
//!   <game_dir>/cc26_logs/
//!     index.json
//!     matches_master.csv
//!     matches_my_team.csv
//!     players_career_master.csv
//!     trophies_master.json / .csv
//!     seasons/<year>/
//!       season_summary.json
//!       <competition_slug>/
//!         series_matches.csv
//!         scorecards/<date>_<team1>_vs_<team2>_d<day>.json & .md
//!     players/<pid>_<name_slug>/
//!       story.json
//!       story.md
//!       match_log.csv

use crate::{player, read_player_snapshot_attrs, IMAGE_BASE, VA_APP_STATE};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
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
pub struct WicketVictim {
    pub batter_pid: u16,
    pub batter_name: String,
    pub batter_runs: i32,
    pub dismissal_kind: String,
    pub dismissal_text: String,
}

#[derive(Clone, Debug)]
pub struct BatEntry {
    pub pid: u16,
    pub name: String,
    pub bat_pos: usize,
    pub runs: i32,
    pub balls: i32,
    pub fours: i32,
    pub sixes: i32,
    pub boundary_runs: i32,
    pub running_runs: i32,
    pub boundary_pct: i32,
    pub scoring_style: String,
    pub not_out: bool,
    pub dismissal_kind: String,
    pub dismissal_text: String,
    pub bowler_pid: u16,
    pub bowler_name: String,
    pub fielder_name: String,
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
    pub victims: Vec<WicketVictim>,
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
    pub tier: String, // "International" | "Franchise" | "Domestic"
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

#[derive(Clone, Debug)]
pub struct PlayerAppearance {
    pub pid: u16,
    pub name: String,
    pub season_year: i32,
    pub date_str: String,
    pub tier: String,
    pub competition: String,
    pub format: String,
    pub for_team: String,
    pub vs_team: String,
    pub is_my_team: bool,
    // Batting
    pub did_bat: bool,
    pub bat_pos: usize,
    pub runs: i32,
    pub balls_faced: i32,
    pub fours: i32,
    pub sixes: i32,
    pub boundary_pct: i32,
    pub scoring_style: String,
    pub not_out: bool,
    pub dismissal_kind: String,
    pub dismissal_text: String,
    // Bowling
    pub did_bowl: bool,
    pub bowl_overs: String,
    pub bowl_balls: i32,
    pub bowl_maidens: i32,
    pub bowl_runs: i32,
    pub bowl_wickets: i32,
    pub wickets_summary: String, // e.g. "Caught:Smith(42); Bowled:Kohli(15)"
    // Attribute snapshot at this match
    pub age: i32,
    pub bat_cur: i32,
    pub bat_peak: i32,
    pub bowl_cur: i32,
    pub bowl_peak: i32,
    pub bat_form: i32,
    pub bowl_form: i32,
    pub fit_pct: i32,
    pub growth_tier: u8,
}

#[derive(Clone, Debug, Default)]
struct TierAgg {
    matches: usize,
    innings: usize,
    not_outs: usize,
    runs: i32,
    balls_faced: i32,
    fours: i32,
    sixes: i32,
    high_score: i32,
    fifties: usize,
    hundreds: usize,
    wickets: i32,
    balls_bowled: i32,
    runs_conceded: i32,
    maidens: i32,
    best_wkts: i32,
    best_runs: i32,
}

impl TierAgg {
    fn bat_avg(&self) -> f64 {
        let outs = self.innings.saturating_sub(self.not_outs);
        if outs > 0 {
            (self.runs as f64) / (outs as f64)
        } else {
            self.runs as f64
        }
    }
    fn bat_sr(&self) -> f64 {
        if self.balls_faced > 0 {
            (self.runs as f64) * 100.0 / (self.balls_faced as f64)
        } else {
            0.0
        }
    }
    fn bowl_econ(&self) -> f64 {
        if self.balls_bowled > 0 {
            (self.runs_conceded as f64) * 6.0 / (self.balls_bowled as f64)
        } else {
            0.0
        }
    }
}

pub struct LoggerState {
    pub initialized: bool,
    pub root_dir: PathBuf,
    pub seen_match_keys: HashSet<String>,
    pub matches: Vec<MatchRecord>,
    pub seen_trophy_count: usize,
    pub trophies: Vec<TrophyRecord>,
    pub player_events: HashMap<u16, Vec<PlayerAppearance>>,
    pub last_status: String,
    pub frame_counter: u64,
}

fn logger_root_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("cc26_logs")))
        .unwrap_or_else(|| PathBuf::from("cc26_logs"))
}

fn logger_config_path() -> PathBuf {
    logger_root_dir().join("logger_config.txt")
}

pub fn load_config_flags() -> (bool, bool) {
    let Ok(contents) = fs::read_to_string(logger_config_path()) else {
        return (false, false);
    };
    let mut enabled = false;
    let mut my_only = false;
    for line in contents.lines() {
        let line = line.trim();
        if let Some(v) = line.strip_prefix("enabled=") {
            enabled = v.trim() == "1" || v.trim().eq_ignore_ascii_case("true");
        } else if let Some(v) = line.strip_prefix("my_only=") {
            my_only = v.trim() == "1" || v.trim().eq_ignore_ascii_case("true");
        }
    }
    (enabled, my_only)
}

pub fn save_config_flags(enabled: bool, my_only: bool) {
    let root = logger_root_dir();
    let _ = fs::create_dir_all(&root);
    let body = format!(
        "enabled={}\nmy_only={}\n",
        if enabled { 1 } else { 0 },
        if my_only { 1 } else { 0 }
    );
    let _ = fs::write(root.join("logger_config.txt"), body);
}

impl LoggerState {
    fn new() -> Self {
        let root = logger_root_dir();
        Self {
            initialized: false,
            root_dir: root,
            seen_match_keys: HashSet::new(),
            matches: Vec::new(),
            seen_trophy_count: 0,
            trophies: Vec::new(),
            player_events: HashMap::new(),
            last_status: "Ready — toggle Auto-Logger or click Scan & Log".into(),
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
        load_persisted_state(st);
    }
    f(st)
}

pub struct LoggerSummary {
    pub log_dir: String,
    pub matches_logged: usize,
    pub trophies_logged: usize,
    pub players_tracked: usize,
    pub years_count: usize,
    pub last_status: String,
}

pub fn get_summary() -> LoggerSummary {
    with_logger(|st| {
        let mut years: BTreeSet<i32> = st.matches.iter().map(|m| m.season_year).collect();
        for evs in st.player_events.values() {
            for e in evs {
                years.insert(e.season_year);
            }
        }
        LoggerSummary {
            log_dir: st.root_dir.to_string_lossy().into_owned(),
            matches_logged: st.seen_match_keys.len().max(st.matches.len()),
            trophies_logged: st.trophies.len().max(st.seen_trophy_count),
            players_tracked: st.player_events.len(),
            years_count: years.len(),
            last_status: st.last_status.clone(),
        }
    })
}

fn sanitize_field(s: &str) -> String {
    s.replace(['|', '\n', '\r'], " ").trim().to_string()
}

fn load_persisted_state(st: &mut LoggerState) {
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
    let pev_file = st.root_dir.join(".player_events.tsv");
    if let Ok(txt) = fs::read_to_string(&pev_file) {
        for line in txt.lines() {
            let t = line.trim();
            if t.is_empty() || t.starts_with('#') {
                continue;
            }
            let p: Vec<&str> = t.split('|').collect();
            if p.len() < 34 {
                continue;
            }
            let Ok(pid) = p[0].parse::<u16>() else { continue };
            let ev = PlayerAppearance {
                pid,
                name: p[1].to_string(),
                season_year: p[2].parse().unwrap_or(2026),
                date_str: p[3].to_string(),
                tier: p[4].to_string(),
                competition: p[5].to_string(),
                format: p[6].to_string(),
                for_team: p[7].to_string(),
                vs_team: p[8].to_string(),
                is_my_team: p[9] == "1",
                did_bat: p[10] == "1",
                bat_pos: p[11].parse().unwrap_or(0),
                runs: p[12].parse().unwrap_or(0),
                balls_faced: p[13].parse().unwrap_or(0),
                fours: p[14].parse().unwrap_or(0),
                sixes: p[15].parse().unwrap_or(0),
                boundary_pct: p[16].parse().unwrap_or(0),
                scoring_style: p[17].to_string(),
                not_out: p[18] == "1",
                dismissal_kind: p[19].to_string(),
                dismissal_text: p[20].to_string(),
                did_bowl: p[21] == "1",
                bowl_overs: p[22].to_string(),
                bowl_balls: p[23].parse().unwrap_or(0),
                bowl_maidens: p[24].parse().unwrap_or(0),
                bowl_runs: p[25].parse().unwrap_or(0),
                bowl_wickets: p[26].parse().unwrap_or(0),
                wickets_summary: p[27].to_string(),
                age: p[28].parse().unwrap_or(0),
                bat_cur: p[29].parse().unwrap_or(0),
                bat_peak: p[30].parse().unwrap_or(0),
                bowl_cur: p[31].parse().unwrap_or(0),
                bowl_peak: p[32].parse().unwrap_or(0),
                bat_form: p[33].parse().unwrap_or(50),
                bowl_form: p.get(34).and_then(|s| s.parse().ok()).unwrap_or(50),
                fit_pct: p.get(35).and_then(|s| s.parse().ok()).unwrap_or(100),
                growth_tier: p.get(36).and_then(|s| s.parse().ok()).unwrap_or(0),
            };
            st.player_events.entry(pid).or_default().push(ev);
        }
    }
}

fn append_seen_key(st: &LoggerState, key: &str) {
    let _ = fs::create_dir_all(&st.root_dir);
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(st.root_dir.join(".seen_keys.txt")) {
        let _ = writeln!(f, "{}", key);
    }
}

fn append_seen_trophy(st: &LoggerState, tr: &TrophyRecord) {
    let _ = fs::create_dir_all(&st.root_dir);
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(st.root_dir.join(".seen_trophies.txt")) {
        let _ = writeln!(
            f,
            "{}|{}|{}|{}|{}",
            tr.slot, tr.trophy_id, tr.year, sanitize_field(&tr.trophy_name), sanitize_field(&tr.managed_teams)
        );
    }
}

fn append_player_event(st: &LoggerState, ev: &PlayerAppearance) {
    let _ = fs::create_dir_all(&st.root_dir);
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(st.root_dir.join(".player_events.tsv")) {
        let _ = writeln!(
            f,
            "{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}",
            ev.pid,
            sanitize_field(&ev.name),
            ev.season_year,
            sanitize_field(&ev.date_str),
            sanitize_field(&ev.tier),
            sanitize_field(&ev.competition),
            sanitize_field(&ev.format),
            sanitize_field(&ev.for_team),
            sanitize_field(&ev.vs_team),
            if ev.is_my_team { 1 } else { 0 },
            if ev.did_bat { 1 } else { 0 },
            ev.bat_pos,
            ev.runs,
            ev.balls_faced,
            ev.fours,
            ev.sixes,
            ev.boundary_pct,
            sanitize_field(&ev.scoring_style),
            if ev.not_out { 1 } else { 0 },
            sanitize_field(&ev.dismissal_kind),
            sanitize_field(&ev.dismissal_text),
            if ev.did_bowl { 1 } else { 0 },
            sanitize_field(&ev.bowl_overs),
            ev.bowl_balls,
            ev.bowl_maidens,
            ev.bowl_runs,
            ev.bowl_wickets,
            sanitize_field(&ev.wickets_summary),
            ev.age,
            ev.bat_cur,
            ev.bat_peak,
            ev.bowl_cur,
            ev.bowl_peak,
            ev.bat_form,
            ev.bowl_form,
            ev.fit_pct,
            ev.growth_tier,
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
    if out.is_empty() { "other".to_string() } else { out }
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
        if rem == 0 { format!("{}", ov) } else { format!("{}.{}", ov, rem) }
    }
}

fn classify_scoring_style(runs: i32, balls: i32, boundary_pct: i32) -> &'static str {
    if runs == 0 && balls <= 3 {
        return "Early Departure";
    }
    if runs == 0 {
        return "Duck";
    }
    let sr = if balls > 0 { (runs as f64) * 100.0 / (balls as f64) } else { 0.0 };
    if boundary_pct >= 72 && sr >= 135.0 {
        "Explosive Boundary-Hitter"
    } else if boundary_pct >= 62 || sr >= 115.0 {
        "Aggressive Strokeplay"
    } else if runs >= 30 && boundary_pct <= 45 {
        "Anchor / Strike Rotator"
    } else if balls >= 45 && sr < 55.0 {
        "Patient Grafter"
    } else if balls <= 14 && sr >= 120.0 {
        "Quick Cameo"
    } else {
        "Balanced Knock"
    }
}

fn decode_dismissal(
    code: u8,
    fld_slot: u8,
    bowl_slot: u8,
    fielder_name: &str,
    bowler_name: &str,
) -> (bool, String, String) {
    match code {
        0 => (true, "DNB".into(), "-".into()),
        1 => (true, "Not Out".into(), "not out".into()),
        2 => {
            if fld_slot < 11 && fld_slot == bowl_slot && !bowler_name.is_empty() {
                ("Caught & Bowled", format!("c & b {}", bowler_name))
            } else if !fielder_name.is_empty() && !bowler_name.is_empty() {
                ("Caught", format!("c {} b {}", fielder_name, bowler_name))
            } else if !bowler_name.is_empty() {
                ("Caught", format!("c sub b {}", bowler_name))
            } else {
                ("Caught", "caught".into())
            }
            .pipe_out(false)
        }
        3 => (
            false,
            "Bowled".into(),
            if !bowler_name.is_empty() { format!("b {}", bowler_name) } else { "bowled".into() },
        ),
        6 => (
            false,
            "Hit Wicket".into(),
            if !bowler_name.is_empty() { format!("hit wkt b {}", bowler_name) } else { "hit wkt".into() },
        ),
        7 => (false, "Handled Ball".into(), "handled ball".into()),
        8 => (
            false,
            "Run Out".into(),
            if !fielder_name.is_empty() {
                format!("run out ({})", fielder_name)
            } else {
                "run out".into()
            },
        ),
        12 => (
            false,
            "LBW".into(),
            if !bowler_name.is_empty() { format!("lbw b {}", bowler_name) } else { "lbw".into() },
        ),
        13 => (
            false,
            "Stumped".into(),
            if !fielder_name.is_empty() && !bowler_name.is_empty() {
                format!("st {} b {}", fielder_name, bowler_name)
            } else if !bowler_name.is_empty() {
                format!("st b {}", bowler_name)
            } else {
                "stumped".into()
            },
        ),
        14 => (true, "Retired Hurt".into(), "retired hurt".into()),
        _ => (false, "Out".into(), "out".into()),
    }
}

trait PipeOut {
    fn pipe_out(self, not_out: bool) -> (bool, String, String);
}
impl PipeOut for (&str, String) {
    fn pipe_out(self, not_out: bool) -> (bool, String, String) {
        (not_out, self.0.to_string(), self.1)
    }
}

pub(crate) fn day_to_date_parts(season_year: i32, day_of_season: i32) -> (i32, i32, i32) {
    let month_days: [(i32, i32); 12] = [
        (4, 30), (5, 31), (6, 30), (7, 31), (8, 31), (9, 30),
        (10, 31), (11, 30), (12, 31), (1, 31), (2, 28), (3, 31),
    ];
    let mut d = day_of_season.max(1);
    for (m_num, len) in month_days {
        if d <= len {
            let cal_year = if m_num <= 3 { season_year + 1 } else { season_year };
            return (cal_year, m_num, d);
        }
        d -= len;
    }
    (season_year + 1, 3, 31)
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

unsafe fn competition_name_format_tier(base: usize, comp_id: u32) -> (String, String, String, bool) {
    let cid = comp_id & 0x7F;
    let is_100 = matches!(cid, 4 | 5 | 6);
    if cid < 0x30 {
        let ovr_entry = base + (VA_COMP_NAME_OVR - IMAGE_BASE) + (cid as usize) * 16;
        let def_entry = base + (VA_COMP_NAME_TABLE - IMAGE_BASE) + (cid as usize) * 16;
        let name = read_game_cstr_slot(ovr_entry)
            .or_else(|| read_game_cstr_slot(def_entry))
            .unwrap_or_else(|| format!("Competition #{}", cid));
        let low = name.to_ascii_lowercase();
        let is_franchise = low.contains("indian 20")
            || low.contains("ipl")
            || low.contains("big bash")
            || low.contains("cpl")
            || low.contains("psl")
            || low.contains("sa20")
            || low.contains("ilt20")
            || low.contains("mlc")
            || low.contains("hundred")
            || low.contains("100")
            || low.contains("super smash")
            || low.contains("blast");
        let fmt = if low.contains("100") || low.contains("hundred") {
            "100-Ball"
        } else if low.contains("20") || is_franchise {
            "T20"
        } else if low.contains("one day") || low.contains("od") || low.contains("list a") || low.contains("50") {
            "One Day"
        } else {
            "First Class"
        };
        let tier = if is_franchise { "Franchise" } else { "Domestic" };
        return (name, fmt.to_string(), tier.to_string(), is_100);
    }

    let (name, fmt, tier) = match cid {
        0x30 => ("World League", "First Class", "International"),
        0x31 => ("World Cup", "ODI", "International"),
        0x32 => ("T20 World Cup", "T20I", "International"),
        0x33 => ("ODI Tournament", "ODI", "International"),
        0x34 => ("Int T20 Tournament", "T20I", "International"),
        0x35 => ("Test Match", "Test", "International"),
        0x36 => ("One Day International", "ODI", "International"),
        0x37 => ("Champions Cup", "ODI", "International"),
        0x38 => ("Asia Cup ODI", "ODI", "International"),
        0x39 => ("Asia Cup T20", "T20I", "International"),
        0x3A => ("Three Day Friendly", "First Class", "Domestic"),
        0x3B => ("One Day Friendly", "One Day", "Domestic"),
        0x3C => ("Second Team 3-Day", "First Class", "Domestic"),
        0x3D => ("University Match", "First Class", "Domestic"),
        0x3E => ("20 Over International", "T20I", "International"),
        0x3F => ("One Day Match", "One Day", "Domestic"),
        0x40 => ("First Class Match", "First Class", "Domestic"),
        0x41 => ("20 Over Match", "T20", "Domestic"),
        0x42 => ("Net ODI", "ODI", "International"),
        0x43 => ("Net Test Match", "Test", "International"),
        0x44 => ("Net T20I Match", "T20I", "International"),
        0x45 => ("20 Over Friendly", "T20", "Domestic"),
        0x46 => ("Second Team OD", "One Day", "Domestic"),
        0x47 => ("Second Team T20", "T20", "Domestic"),
        0x48 => ("Net Practice", "Net", "Domestic"),
        0x49 => ("Champions Trophy", "ODI", "International"),
        0x4A..=0x4E => ("Special Trophy", "Tournament", "International"),
        _ => ("Competition", "Match", "Domestic"),
    };
    (name.to_string(), fmt.to_string(), tier.to_string(), false)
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

unsafe fn lookup_player_ptr(base: usize, players_db: usize, pid: u16) -> usize {
    if pid == 0 || players_db < 0x10000 {
        return 0;
    }
    let f: PlayerLookupFn = std::mem::transmute(base + (VA_DB_PLAYER_LOOKUP - IMAGE_BASE));
    let mut pptr: usize = 0;
    f(players_db, pid, &mut pptr);
    if pptr > 0x10000 { pptr } else { 0 }
}

unsafe fn lookup_player_name(base: usize, players_db: usize, pid: u16) -> String {
    if pid == 0 {
        return String::new();
    }
    let pptr = lookup_player_ptr(base, players_db, pid);
    if pptr > 0x10000 {
        player::read_first_name(pptr)
    } else {
        format!("Player_{}", pid)
    }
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
    let (competition, format, tier, is_100) = competition_name_format_tier(base, comp_id);
    let (cal_year, month_num, day_num) = day_to_date_parts(season_year, day_of_season);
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
                let d_off = inn + 0x1E + i * 3;
                let d_code = *(d_off as *const u8);
                let d_fld_slot = *((d_off + 1) as *const u8);
                let d_bowl_slot = *((d_off + 2) as *const u8);
                let _ = d_fld_slot;
                let fielder_pid = if d_fld_slot < 11 { *((inn + 0x40 + i * 2) as *const u16) } else { 0 };
                let bowler_pid = if d_bowl_slot < 11 { *((inn + 0x56 + i * 2) as *const u16) } else { 0 };

                let name = lookup_player_name(base, players_db, pid);
                let fielder_name = if fielder_pid != 0 { lookup_player_name(base, players_db, fielder_pid) } else { String::new() };
                let bowler_name = if bowler_pid != 0 { lookup_player_name(base, players_db, bowler_pid) } else { String::new() };

                let (not_out, dismissal_kind, dismissal_text) =
                    decode_dismissal(d_code, d_fld_slot, d_bowl_slot, &fielder_name, &bowler_name);
                let boundary_runs = fours * 4 + sixes * 6;
                let running_runs = (b_runs - boundary_runs).max(0);
                let boundary_pct = if b_runs > 0 { ((boundary_runs * 100) / b_runs).clamp(0, 100) } else { 0 };
                let scoring_style = classify_scoring_style(b_runs, b_balls, boundary_pct).to_string();

                if b_runs > best_bat_runs {
                    best_bat_runs = b_runs;
                    top_scorer = format!("{} {} ({})", name, b_runs, b_balls);
                }
                batsmen.push(BatEntry {
                    pid,
                    name,
                    bat_pos: i + 1,
                    runs: b_runs,
                    balls: b_balls,
                    fours,
                    sixes,
                    boundary_runs,
                    running_runs,
                    boundary_pct,
                    scoring_style,
                    not_out,
                    dismissal_kind,
                    dismissal_text,
                    bowler_pid,
                    bowler_name,
                    fielder_name,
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
                let victims: Vec<WicketVictim> = batsmen
                    .iter()
                    .filter(|b| !b.not_out && b.bowler_pid == pid)
                    .map(|b| WicketVictim {
                        batter_pid: b.pid,
                        batter_name: b.name.clone(),
                        batter_runs: b.runs,
                        dismissal_kind: b.dismissal_kind.clone(),
                        dismissal_text: b.dismissal_text.clone(),
                    })
                    .collect();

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
                    victims,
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
                let d_code = *((b_ptr + 0x58) as *const u8);
                if b_balls <= 0 && b_runs <= 0 && d_code <= 1 {
                    continue;
                }
                let fours = (*((b_ptr + 0x34) as *const i32)).max(0);
                let sixes = (*((b_ptr + 0x40) as *const i32)).max(0);
                let d_fld_slot = *((b_ptr + 0x59) as *const u8);
                let d_bowl_slot = *((b_ptr + 0x5A) as *const u8);

                let (_fielder_pid, fielder_name) = if d_fld_slot < 11 {
                    let f_ptr = *((inn + 0x4E0 + (d_fld_slot as usize) * 0x30) as *const usize);
                    if f_ptr > 0x10000 {
                        (player::read_player_id(f_ptr), player::read_first_name(f_ptr))
                    } else {
                        (0, String::new())
                    }
                } else {
                    (0, String::new())
                };
                let (bowler_pid, bowler_name) = if d_bowl_slot < 11 {
                    let w_ptr = *((inn + 0x4E0 + (d_bowl_slot as usize) * 0x30) as *const usize);
                    if w_ptr > 0x10000 {
                        (player::read_player_id(w_ptr), player::read_first_name(w_ptr))
                    } else {
                        (0, String::new())
                    }
                } else {
                    (0, String::new())
                };

                let pid = player::read_player_id(p_ptr);
                let name = player::read_first_name(p_ptr);
                let (not_out, dismissal_kind, dismissal_text) =
                    decode_dismissal(d_code, d_fld_slot, d_bowl_slot, &fielder_name, &bowler_name);
                let boundary_runs = fours * 4 + sixes * 6;
                let running_runs = (b_runs - boundary_runs).max(0);
                let boundary_pct = if b_runs > 0 { ((boundary_runs * 100) / b_runs).clamp(0, 100) } else { 0 };
                let scoring_style = classify_scoring_style(b_runs, b_balls.max(0), boundary_pct).to_string();

                if b_runs > best_bat_runs {
                    best_bat_runs = b_runs;
                    top_scorer = format!("{} {} ({})", name, b_runs, b_balls);
                }
                batsmen.push(BatEntry {
                    pid,
                    name,
                    bat_pos: i + 1,
                    runs: b_runs,
                    balls: b_balls.max(0),
                    fours,
                    sixes,
                    boundary_runs,
                    running_runs,
                    boundary_pct,
                    scoring_style,
                    not_out,
                    dismissal_kind,
                    dismissal_text,
                    bowler_pid,
                    bowler_name,
                    fielder_name,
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

                let victims: Vec<WicketVictim> = batsmen
                    .iter()
                    .filter(|b| !b.not_out && b.bowler_pid == pid)
                    .map(|b| WicketVictim {
                        batter_pid: b.pid,
                        batter_name: b.name.clone(),
                        batter_runs: b.runs,
                        dismissal_kind: b.dismissal_kind.clone(),
                        dismissal_text: b.dismissal_text.clone(),
                    })
                    .collect();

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
                    victims,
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
            .map(|i| if i.wickets >= 10 { format!("{}", i.runs) } else { format!("{}/{}", i.runs, i.wickets) })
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
                (win_team.clone(), format!("{} beat {} ({}: {} | {}: {})", win_team, lose_team, t1, team1_score, t2, team2_score))
            }
        }
    } else {
        let side_flag = *((cr_match + 0x14) as *const i32);
        let win_team = if side_flag == 0 { t1.clone() } else { t2.clone() };
        let lose_team = if side_flag == 0 { t2.clone() } else { t1.clone() };
        (win_team.clone(), format!("{} beat {} ({}: {} | {}: {})", win_team, lose_team, t1, team1_score, t2, team2_score))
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
        tier,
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

    let mut j = String::with_capacity(4096);
    j.push_str("{\n");
    j.push_str(&format!("  \"unique_key\": \"{}\",\n", json_esc(&m.unique_key)));
    j.push_str(&format!("  \"season_year\": {},\n", m.season_year));
    j.push_str(&format!("  \"day_of_season\": {},\n", m.day_of_season));
    j.push_str(&format!("  \"date\": \"{}\",\n", json_esc(&m.date_str)));
    j.push_str(&format!("  \"comp_id\": {},\n", m.comp_id));
    j.push_str(&format!("  \"competition\": \"{}\",\n", json_esc(&m.competition)));
    j.push_str(&format!("  \"format\": \"{}\",\n", json_esc(&m.format)));
    j.push_str(&format!("  \"tier\": \"{}\",\n", json_esc(&m.tier)));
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
                "        {{\"pos\": {}, \"player_id\": {}, \"name\": \"{}\", \"runs\": {}, \"balls\": {}, \"fours\": {}, \"sixes\": {}, \"boundary_runs\": {}, \"running_runs\": {}, \"boundary_pct\": {}, \"strike_rate\": {:.1}, \"scoring_style\": \"{}\", \"not_out\": {}, \"dismissal_kind\": \"{}\", \"dismissal_text\": \"{}\", \"bowler\": \"{}\", \"fielder\": \"{}\"}}{}\n",
                b.bat_pos, b.pid, json_esc(&b.name), b.runs, b.balls, b.fours, b.sixes,
                b.boundary_runs, b.running_runs, b.boundary_pct, sr, json_esc(&b.scoring_style),
                b.not_out, json_esc(&b.dismissal_kind), json_esc(&b.dismissal_text),
                json_esc(&b.bowler_name), json_esc(&b.fielder_name),
                if bi + 1 < inn.batsmen.len() { "," } else { "" }
            ));
        }
        j.push_str("      ],\n      \"bowling\": [\n");
        for (wi, w) in inn.bowlers.iter().enumerate() {
            let econ = if w.balls > 0 { (w.runs as f64) * 6.0 / (w.balls as f64) } else { 0.0 };
            let v_json: Vec<String> = w
                .victims
                .iter()
                .map(|v| {
                    format!(
                        "{{\"batter_id\": {}, \"batter\": \"{}\", \"runs\": {}, \"how\": \"{}\", \"detail\": \"{}\"}}",
                        v.batter_pid, json_esc(&v.batter_name), v.batter_runs, json_esc(&v.dismissal_kind), json_esc(&v.dismissal_text)
                    )
                })
                .collect();
            j.push_str(&format!(
                "        {{\"player_id\": {}, \"name\": \"{}\", \"overs\": \"{}\", \"maidens\": {}, \"runs\": {}, \"wickets\": {}, \"economy\": {:.2}, \"victims\": [{}]}}{}\n",
                w.pid, json_esc(&w.name), json_esc(&w.overs_str), w.maidens, w.runs, w.wickets, econ,
                v_json.join(", "),
                if wi + 1 < inn.bowlers.len() { "," } else { "" }
            ));
        }
        j.push_str("      ]\n    }");
        if ii + 1 < m.innings.len() { j.push(','); }
        j.push('\n');
    }
    j.push_str("  ]\n}\n");
    let _ = fs::write(&json_path, j);

    // Rich Markdown story scorecard
    let mut md = String::with_capacity(3072);
    md.push_str(&format!("# {} vs {} — {} ({})\n\n", m.team1, m.team2, m.competition, m.tier));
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
        md.push_str("| # | Batter | How Out | Runs | Balls | 4s | 6s | SR | Bnd% | Style |\n");
        md.push_str("| ---: | --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | --- |\n");
        for b in &inn.batsmen {
            let sr = if b.balls > 0 { (b.runs as f64) * 100.0 / (b.balls as f64) } else { 0.0 };
            md.push_str(&format!(
                "| {} | {} | {} | {} | {} | {} | {} | {:.1} | {}% | {} |\n",
                b.bat_pos, b.name, b.dismissal_text, b.runs, b.balls, b.fours, b.sixes, sr, b.boundary_pct, b.scoring_style
            ));
        }
        md.push_str("\n| Bowler | Overs | M | Runs | Wkts | Econ | Wicket Breakdown |\n");
        md.push_str("| --- | ---: | ---: | ---: | ---: | ---: | --- |\n");
        for w in &inn.bowlers {
            let econ = if w.balls > 0 { (w.runs as f64) * 6.0 / (w.balls as f64) } else { 0.0 };
            let v_txt = if w.victims.is_empty() {
                "-".to_string()
            } else {
                w.victims
                    .iter()
                    .map(|v| format!("{} ({} - {})", v.batter_name, v.batter_runs, v.dismissal_kind))
                    .collect::<Vec<_>>()
                    .join("; ")
            };
            md.push_str(&format!(
                "| {} | {} | {} | {} | {} | {:.2} | {} |\n",
                w.name, w.overs_str, w.maidens, w.runs, w.wickets, econ, v_txt
            ));
        }
        md.push('\n');
    }
    let _ = fs::write(&md_path, md);

    let csv_hdr = "season_year,date,day_of_season,tier,competition,format,team1,team1_score,team2,team2_score,winner,my_team,total_runs,total_wickets,top_scorer,top_bowler,scorecard_file\n";
    let csv_row = format!(
        "{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}\n",
        m.season_year, csv_esc(&m.date_str), m.day_of_season, csv_esc(&m.tier),
        csv_esc(&m.competition), csv_esc(&m.format), csv_esc(&m.team1), csv_esc(&m.team1_score),
        csv_esc(&m.team2), csv_esc(&m.team2_score), csv_esc(&m.winner),
        if m.my_team_involved { 1 } else { 0 }, m.total_runs, m.total_wickets,
        csv_esc(&m.top_scorer), csv_esc(&m.top_bowler), csv_esc(&rel_sc_path),
    );

    for p in [comp_dir.join("series_matches.csv"), st.root_dir.join("matches_master.csv")] {
        let need = !p.exists();
        if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(p) {
            if need { let _ = f.write_all(csv_hdr.as_bytes()); }
            let _ = f.write_all(csv_row.as_bytes());
        }
    }
    if m.my_team_involved {
        let p = st.root_dir.join("matches_my_team.csv");
        let need = !p.exists();
        if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(p) {
            if need { let _ = f.write_all(csv_hdr.as_bytes()); }
            let _ = f.write_all(csv_row.as_bytes());
        }
    }

    Some(rel_sc_path)
}

unsafe fn collect_player_appearances(
    base: usize,
    players_db: usize,
    m: &MatchRecord,
    my_set: &HashSet<String>,
) -> Vec<PlayerAppearance> {
    // Merge batsman + bowler performances per player in this match
    struct Tmp {
        name: String,
        for_team: String,
        vs_team: String,
        did_bat: bool,
        bat_pos: usize,
        runs: i32,
        balls_faced: i32,
        fours: i32,
        sixes: i32,
        boundary_pct: i32,
        scoring_style: String,
        not_out: bool,
        dismissal_kind: String,
        dismissal_text: String,
        did_bowl: bool,
        bowl_overs: String,
        bowl_balls: i32,
        bowl_maidens: i32,
        bowl_runs: i32,
        bowl_wickets: i32,
        victims: Vec<String>,
    }

    // Track per (pid, innings_idx) or aggregate per match? One row per appearance (or aggregated per match per player)
    let mut by_pid: HashMap<u16, Tmp> = HashMap::new();
    for inn in &m.innings {
        for b in &inn.batsmen {
            if b.pid == 0 { continue; }
            let e = by_pid.entry(b.pid).or_insert_with(|| Tmp {
                name: b.name.clone(),
                for_team: inn.batting_team.clone(),
                vs_team: inn.bowling_team.clone(),
                did_bat: false,
                bat_pos: b.bat_pos,
                runs: 0,
                balls_faced: 0,
                fours: 0,
                sixes: 0,
                boundary_pct: 0,
                scoring_style: String::new(),
                not_out: true,
                dismissal_kind: String::new(),
                dismissal_text: String::new(),
                did_bowl: false,
                bowl_overs: String::new(),
                bowl_balls: 0,
                bowl_maidens: 0,
                bowl_runs: 0,
                bowl_wickets: 0,
                victims: Vec::new(),
            });
            e.did_bat = true;
            if e.bat_pos == 0 { e.bat_pos = b.bat_pos; }
            e.runs += b.runs;
            e.balls_faced += b.balls;
            e.fours += b.fours;
            e.sixes += b.sixes;
            let br = e.fours * 4 + e.sixes * 6;
            e.boundary_pct = if e.runs > 0 { ((br * 100) / e.runs).clamp(0, 100) } else { 0 };
            e.scoring_style = classify_scoring_style(e.runs, e.balls_faced, e.boundary_pct).to_string();
            e.not_out = b.not_out;
            e.dismissal_kind = b.dismissal_kind.clone();
            e.dismissal_text = b.dismissal_text.clone();
        }
        for w in &inn.bowlers {
            if w.pid == 0 { continue; }
            let e = by_pid.entry(w.pid).or_insert_with(|| Tmp {
                name: w.name.clone(),
                for_team: inn.bowling_team.clone(),
                vs_team: inn.batting_team.clone(),
                did_bat: false,
                bat_pos: 0,
                runs: 0,
                balls_faced: 0,
                fours: 0,
                sixes: 0,
                boundary_pct: 0,
                scoring_style: String::new(),
                not_out: true,
                dismissal_kind: String::new(),
                dismissal_text: String::new(),
                did_bowl: false,
                bowl_overs: String::new(),
                bowl_balls: 0,
                bowl_maidens: 0,
                bowl_runs: 0,
                bowl_wickets: 0,
                victims: Vec::new(),
            });
            e.did_bowl = true;
            e.bowl_balls += w.balls;
            e.bowl_maidens += w.maidens;
            e.bowl_runs += w.runs;
            e.bowl_wickets += w.wickets;
            e.bowl_overs = format_overs_from_balls(e.bowl_balls, m.format == "100-Ball");
            for v in &w.victims {
                e.victims.push(format!("{}:{}({})", v.dismissal_kind, v.batter_name, v.batter_runs));
            }
        }
    }

    let mut out = Vec::with_capacity(by_pid.len());
    for (pid, t) in by_pid {
        let p_ptr = lookup_player_ptr(base, players_db, pid);
        let attrs = read_player_snapshot_attrs(p_ptr);
        let is_my = my_set.contains(&t.for_team);
        out.push(PlayerAppearance {
            pid,
            name: t.name,
            season_year: m.season_year,
            date_str: m.date_str.clone(),
            tier: m.tier.clone(),
            competition: m.competition.clone(),
            format: m.format.clone(),
            for_team: t.for_team,
            vs_team: t.vs_team,
            is_my_team: is_my,
            did_bat: t.did_bat,
            bat_pos: t.bat_pos,
            runs: t.runs,
            balls_faced: t.balls_faced,
            fours: t.fours,
            sixes: t.sixes,
            boundary_pct: t.boundary_pct,
            scoring_style: t.scoring_style,
            not_out: t.not_out,
            dismissal_kind: t.dismissal_kind,
            dismissal_text: t.dismissal_text,
            did_bowl: t.did_bowl,
            bowl_overs: t.bowl_overs,
            bowl_balls: t.bowl_balls,
            bowl_maidens: t.bowl_maidens,
            bowl_runs: t.bowl_runs,
            bowl_wickets: t.bowl_wickets,
            wickets_summary: t.victims.join("; "),
            age: attrs.map_or(0, |a| a.age),
            bat_cur: attrs.map_or(0, |a| a.bat_cur),
            bat_peak: attrs.map_or(0, |a| a.bat_peak),
            bowl_cur: attrs.map_or(0, |a| a.bowl_cur),
            bowl_peak: attrs.map_or(0, |a| a.bowl_peak),
            bat_form: attrs.map_or(50, |a| a.bat_form),
            bowl_form: attrs.map_or(50, |a| a.bowl_form),
            fit_pct: attrs.map_or(100, |a| a.fit_pct),
            growth_tier: attrs.map_or(0, |a| a.growth_tier),
        });
    }
    out
}

fn agg_events(list: &[&PlayerAppearance], tier_filter: Option<&str>) -> TierAgg {
    let mut a = TierAgg::default();
    a.best_runs = 9999;
    for ev in list {
        if let Some(tf) = tier_filter {
            if ev.tier != tf { continue; }
        }
        a.matches += 1;
        if ev.did_bat {
            a.innings += 1;
            if ev.not_outs_check() { a.not_outs += 1; }
            a.runs += ev.runs;
            a.balls_faced += ev.balls_faced;
            a.fours += ev.fours;
            a.sixes += ev.sixes;
            if ev.runs > a.high_score { a.high_score = ev.runs; }
            if ev.runs >= 100 { a.hundreds += 1; } else if ev.runs >= 50 { a.fifties += 1; }
        }
        if ev.did_bowl {
            a.wickets += ev.bowl_wickets;
            a.balls_bowled += ev.bowl_balls;
            a.runs_conceded += ev.bowl_runs;
            a.maidens += ev.bowl_maidens;
            if ev.bowl_wickets > a.best_wkts || (ev.bowl_wickets == a.best_wkts && ev.bowl_runs < a.best_runs) {
                a.best_wkts = ev.bowl_wickets;
                a.best_runs = ev.bowl_runs;
            }
        }
    }
    if a.best_wkts == 0 && a.best_runs == 9999 {
        a.best_runs = 0;
    }
    a
}

impl PlayerAppearance {
    fn not_outs_check(&self) -> bool {
        self.not_out
    }
}

fn write_player_story_files(st: &LoggerState, pid: u16) {
    let Some(events) = st.player_events.get(&pid) else { return };
    if events.is_empty() { return; }

    let latest = events.last().unwrap();
    let p_dir = st.root_dir.join("players").join(format!("{}_{}", pid, slugify(&latest.name)));
    if fs::create_dir_all(&p_dir).is_err() {
        return;
    }

    // 1. match_log.csv
    let mut mcsv = String::from("season_year,date,tier,competition,format,for_team,vs_team,bat_pos,runs,balls_faced,4s,6s,sr,boundary_pct,scoring_style,dismissal_kind,dismissal_text,bowl_overs,bowl_maidens,bowl_runs,bowl_wickets,bowl_econ,wickets_breakdown,age,bat_cur,bat_peak,bowl_cur,bowl_peak,bat_form,bowl_form,fit_pct\n");
    for ev in events {
        let sr = if ev.balls_faced > 0 { (ev.runs as f64) * 100.0 / (ev.balls_faced as f64) } else { 0.0 };
        let econ = if ev.bowl_balls > 0 { (ev.bowl_runs as f64) * 6.0 / (ev.bowl_balls as f64) } else { 0.0 };
        mcsv.push_str(&format!(
            "{},{},{},{},{},{},{},{},{},{},{},{},{:.1},{},{},{},{},{},{},{},{},{:.2},{},{},{},{},{},{},{},{},{}\n",
            ev.season_year, csv_esc(&ev.date_str), csv_esc(&ev.tier), csv_esc(&ev.competition), csv_esc(&ev.format),
            csv_esc(&ev.for_team), csv_esc(&ev.vs_team), ev.bat_pos, ev.runs, ev.balls_faced, ev.fours, ev.sixes, sr,
            ev.boundary_pct, csv_esc(&ev.scoring_style), csv_esc(&ev.dismissal_kind), csv_esc(&ev.dismissal_text),
            csv_esc(&ev.bowl_overs), ev.bowl_maidens, ev.bowl_runs, ev.bowl_wickets, econ, csv_esc(&ev.wickets_summary),
            ev.age, ev.bat_cur, ev.bat_peak, ev.bowl_cur, ev.bowl_peak, ev.bat_form, ev.bowl_form, ev.fit_pct,
        ));
    }
    let _ = fs::write(p_dir.join("match_log.csv"), mcsv);

    // 2. Group by year for progression story
    let mut by_yr: BTreeMap<i32, Vec<&PlayerAppearance>> = BTreeMap::new();
    for ev in events {
        by_yr.entry(ev.season_year).or_default().push(ev);
    }

    let mut dismissal_counts: BTreeMap<&str, usize> = BTreeMap::new();
    let mut wicket_kind_counts: BTreeMap<String, usize> = BTreeMap::new();
    for ev in events {
        if ev.did_bat && !ev.dismissal_kind.is_empty() && ev.dismissal_kind != "DNB" {
            *dismissal_counts.entry(ev.dismissal_kind.as_str()).or_insert(0) += 1;
        }
        if !ev.wickets_summary.is_empty() {
            for part in ev.wickets_summary.split("; ") {
                if let Some((kind, _)) = part.split_once(':') {
                    *wicket_kind_counts.entry(kind.to_string()).or_insert(0) += 1;
                }
            }
        }
    }

    let mut prev_bat: Option<i32> = None;
    let mut prev_bowl: Option<i32> = None;
    let mut sj = String::with_capacity(3072);
    let mut smd = String::with_capacity(3072);

    smd.push_str(&format!("# Career Story: {} (ID {})\n\n", latest.name, pid));
    smd.push_str(&format!("- **Latest Team:** {} | **Age:** {} | **Prodigy Tier:** {}\n", latest.for_team, latest.age, latest.growth_tier));
    smd.push_str(&format!("- **Latest Ratings:** Bat {} (Peak {}) • Bowl {} (Peak {}) • Form Bat {}% / Bowl {}% • Fit {}%\n",
        latest.bat_cur, latest.bat_peak, latest.bowl_cur, latest.bowl_peak, latest.bat_form, latest.bowl_form, latest.fit_pct));

    let all_evs: Vec<&PlayerAppearance> = events.iter().collect();
    let dom_all = agg_events(&all_evs, Some("Domestic"));
    let fran_all = agg_events(&all_evs, Some("Franchise"));
    let intl_all = agg_events(&all_evs, Some("International"));
    smd.push_str(&format!(
        "- **Domestic Totals:** {}m, {} runs (Avg {:.1}, SR {:.1}, HS {}), {} wkts (Econ {:.2})\n",
        dom_all.matches, dom_all.runs, dom_all.bat_avg(), dom_all.bat_sr(), dom_all.high_score, dom_all.wickets, dom_all.bowl_econ()
    ));
    smd.push_str(&format!(
        "- **Franchise / IPL Totals:** {}m, {} runs (Avg {:.1}, SR {:.1}), {} wkts (Econ {:.2})\n",
        fran_all.matches, fran_all.runs, fran_all.bat_avg(), fran_all.bat_sr(), fran_all.wickets, fran_all.bowl_econ()
    ));
    smd.push_str(&format!(
        "- **International Totals:** {}m, {} runs (Avg {:.1}, SR {:.1}, HS {}), {} wkts (Econ {:.2})\n\n",
        intl_all.matches, intl_all.runs, intl_all.bat_avg(), intl_all.bat_sr(), intl_all.high_score, intl_all.wickets, intl_all.bowl_econ()
    ));

    smd.push_str("## Year-by-Year Progression & Career Arc\n\n");
    smd.push_str("| Season | Age | Bat (Δ) | Bowl (Δ) | Domestic | Franchise | International | Story Note |\n");
    smd.push_str("| --- | ---: | --- | --- | --- | --- | --- | --- |\n");

    sj.push_str("{\n");
    sj.push_str(&format!("  \"player_id\": {},\n  \"name\": \"{}\",\n  \"latest_age\": {},\n  \"seasons\": [\n", pid, json_esc(&latest.name), latest.age));

    let yr_len = by_yr.len();
    for (yi, (&yr, ylist)) in by_yr.iter().enumerate() {
        let last_y = ylist.last().unwrap();
        let bat_delta = prev_bat.map_or(0, |pb| last_y.bat_cur - pb);
        let bowl_delta = prev_bowl.map_or(0, |pw| last_y.bowl_cur - pw);
        let dom = agg_events(ylist, Some("Domestic"));
        let fran = agg_events(ylist, Some("Franchise"));
        let intl = agg_events(ylist, Some("International"));
        let tot = agg_events(ylist, None);

        let trend = if bat_delta >= 4 || bowl_delta >= 4 {
            "Major Growth Surge"
        } else if bat_delta <= -4 || bowl_delta <= -4 {
            "Drop / Aging Decline"
        } else if dom.bat_avg() >= 50.0 && intl.matches == 0 && dom.innings >= 3 {
            "Pounding Domestic Doors"
        } else if tot.hundreds > 0 || tot.best_wkts >= 5 {
            "Standout Milestone Season"
        } else if last_y.bat_form >= 80 || last_y.bowl_form >= 80 {
            "Peak Form Streak"
        } else if last_y.bat_form <= 28 && last_y.bowl_form <= 28 {
            "Form Slump / Dropped Risk"
        } else {
            "Steady Campaign"
        };

        smd.push_str(&format!(
            "| {} | {} | {} ({:+}) | {} ({:+}) | {}r / {}w | {}r / {}w | {}r / {}w | {} |\n",
            yr, last_y.age, last_y.bat_cur, bat_delta, last_y.bowl_cur, bowl_delta,
            dom.runs, dom.wickets, fran.runs, fran.wickets, intl.runs, intl.wickets, trend
        ));

        sj.push_str(&format!(
            "    {{\"year\": {}, \"age\": {}, \"bat_cur\": {}, \"bat_peak\": {}, \"bat_delta\": {}, \"bowl_cur\": {}, \"bowl_peak\": {}, \"bowl_delta\": {}, \"dom_runs\": {}, \"dom_avg\": {:.1}, \"dom_wkts\": {}, \"fran_runs\": {}, \"fran_wkts\": {}, \"intl_runs\": {}, \"intl_avg\": {:.1}, \"intl_wkts\": {}, \"trend\": \"{}\"}}{}\n",
            yr, last_y.age, last_y.bat_cur, last_y.bat_peak, bat_delta,
            last_y.bowl_cur, last_y.bowl_peak, bowl_delta,
            dom.runs, dom.bat_avg(), dom.wickets, fran.runs, fran.wickets,
            intl.runs, intl.bat_avg(), intl.wickets, json_esc(trend),
            if yi + 1 < yr_len { "," } else { "" }
        ));
        prev_bat = Some(last_y.bat_cur);
        prev_bowl = Some(last_y.bowl_cur);
    }
    sj.push_str("  ]\n}\n");
    let _ = fs::write(p_dir.join("story.json"), sj);

    if !dismissal_counts.is_empty() {
        smd.push_str("\n## Dismissal Modes (How They Got Out)\n");
        for (k, v) in &dismissal_counts {
            smd.push_str(&format!("- **{}**: {}\n", k, v));
        }
    }
    if !wicket_kind_counts.is_empty() {
        smd.push_str("\n## Wicket Breakdown (How They Took Wickets)\n");
        for (k, v) in &wicket_kind_counts {
            smd.push_str(&format!("- **{}**: {}\n", k, v));
        }
    }
    let _ = fs::write(p_dir.join("story.md"), smd);
}

fn rewrite_players_master_csv(st: &LoggerState) {
    let _ = fs::create_dir_all(&st.root_dir);
    let mut csv = String::from("player_id,name,season_year,age,latest_team,bat_cur,bat_peak,bat_delta,bowl_cur,bowl_peak,bowl_delta,fit_pct,bat_form,bowl_form,dom_matches,dom_runs,dom_avg,dom_wkts,dom_econ,fran_matches,fran_runs,fran_wkts,intl_matches,intl_runs,intl_avg,intl_wkts,intl_econ,career_trend\n");

    let mut pids: Vec<u16> = st.player_events.keys().copied().collect();
    pids.sort_unstable();
    for pid in pids {
        let Some(evs) = st.player_events.get(&pid) else { continue };
        let mut by_yr: BTreeMap<i32, Vec<&PlayerAppearance>> = BTreeMap::new();
        for e in evs {
            by_yr.entry(e.season_year).or_default().push(e);
        }
        let mut prev_b: Option<i32> = None;
        let mut prev_w: Option<i32> = None;
        for (yr, list) in by_yr {
            let last = list.last().unwrap();
            let bd = prev_b.map_or(0, |p| last.bat_cur - p);
            let wd = prev_w.map_or(0, |p| last.bowl_cur - p);
            let dom = agg_events(&list, Some("Domestic"));
            let fran = agg_events(&list, Some("Franchise"));
            let intl = agg_events(&list, Some("International"));
            let trend = if bd >= 4 || wd >= 4 {
                "Rising"
            } else if bd <= -4 || wd <= -4 {
                "Declining"
            } else if dom.bat_avg() >= 50.0 && intl.matches == 0 && dom.innings >= 3 {
                "Domestic Dominator"
            } else if last.bat_form <= 28 && last.bowl_form <= 28 {
                "Slump / Dropped Risk"
            } else {
                "Steady"
            };
            csv.push_str(&format!(
                "{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{:.1},{},{:.2},{},{},{},{},{},{:.1},{},{:.2},{}\n",
                pid, csv_esc(&last.name), yr, last.age, csv_esc(&last.for_team),
                last.bat_cur, last.bat_peak, bd, last.bowl_cur, last.bowl_peak, wd,
                last.fit_pct, last.bat_form, last.bowl_form,
                dom.matches, dom.runs, dom.bat_avg(), dom.wickets, dom.bowl_econ(),
                fran.matches, fran.runs, fran.wickets,
                intl.matches, intl.runs, intl.bat_avg(), intl.wickets, intl.bowl_econ(),
                trend,
            ));
            prev_b = Some(last.bat_cur);
            prev_w = Some(last.bowl_cur);
        }
    }
    let _ = fs::write(st.root_dir.join("players_career_master.csv"), csv);
}

fn rewrite_summaries_and_trophies(st: &LoggerState) {
    let _ = fs::create_dir_all(&st.root_dir);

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
                json_esc(cname), cnt,
                if idx + 1 < comps.len() { "," } else { "" }
            ));
        }
        s.push_str("  },\n  \"trophies\": [\n");
        for (idx, tr) in tr_yr.iter().enumerate() {
            s.push_str(&format!(
                "    {{\"trophy_id\": {}, \"name\": \"{}\", \"teams\": \"{}\"}}{}\n",
                tr.trophy_id, json_esc(&tr.trophy_name), json_esc(&tr.managed_teams),
                if idx + 1 < tr_yr.len() { "," } else { "" }
            ));
        }
        s.push_str("  ]\n}\n");
        let _ = fs::write(ydir.join("season_summary.json"), s);
    }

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

    rewrite_players_master_csv(st);

    let mut years_all: BTreeSet<i32> = by_year.keys().copied().collect();
    for evs in st.player_events.values() {
        for e in evs {
            years_all.insert(e.season_year);
        }
    }
    let mut idx = String::new();
    idx.push_str("{\n");
    idx.push_str(&format!("  \"total_matches_logged\": {},\n", st.seen_match_keys.len().max(st.matches.len())));
    idx.push_str(&format!("  \"session_matches_parsed\": {},\n", st.matches.len()));
    idx.push_str(&format!("  \"players_tracked\": {},\n", st.player_events.len()));
    idx.push_str(&format!("  \"total_trophies_logged\": {},\n", st.trophies.len()));
    idx.push_str(&format!(
        "  \"years_tracked\": [{}],\n",
        years_all.iter().map(|y| y.to_string()).collect::<Vec<_>>().join(", ")
    ));
    idx.push_str(&format!("  \"root_folder\": \"{}\"\n", json_esc(&st.root_dir.to_string_lossy())));
    idx.push_str("}\n");
    let _ = fs::write(st.root_dir.join("index.json"), idx);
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

pub unsafe fn current_season_year(base: usize) -> i32 {
    let app = *((base + (VA_APP_STATE - IMAGE_BASE)) as *const usize);
    if app < 0x10000 { return 2026; }
    let engine = *((app + 0x688) as *const usize);
    if engine < 0x10000 { return 2026; }
    let comp_mgr = *((engine + 0x378) as *const usize);
    if comp_mgr < 0x10000 { return 2026; }
    let yr = *((comp_mgr + 0x0C) as *const i32);
    if (1900..=2200).contains(&yr) { yr } else { 2026 }
}

pub unsafe fn on_trophy_awarded(trophy_id: u32) {
    let Some(&base) = crate::EXE_BASE.get() else { return; };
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
    if app < 0x10000 { return (0, 0); }
    let engine = *((app + 0x688) as *const usize);
    if engine < 0x10000 { return (0, 0); }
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
    let mut touched_pids: HashSet<u16> = HashSet::new();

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

                        // Record longitudinal player appearances & skill snapshots
                        let apps = collect_player_appearances(base, players_db, &m, &my_set);
                        for ev in apps {
                            let pid = ev.pid;
                            append_player_event(st, &ev);
                            st.player_events.entry(pid).or_default().push(ev);
                            touched_pids.insert(pid);
                        }

                        st.matches.push(m);
                        new_matches += 1;
                    }
                }
            }
        }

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

        for pid in touched_pids {
            write_player_story_files(st, pid);
        }

        if new_matches > 0 || new_trophies > 0 {
            rewrite_summaries_and_trophies(st);
            st.last_status = format!(
                "Logged +{} matches & +{} trophies ({} players tracked)",
                new_matches,
                new_trophies,
                st.player_events.len()
            );
        }
    });

    (new_matches, new_trophies)
}
