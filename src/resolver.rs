#![allow(dead_code)]

use std::sync::OnceLock;
use windows_sys::Win32::System::Memory::{
    VirtualQuery, MEMORY_BASIC_INFORMATION, MEM_COMMIT, PAGE_EXECUTE, PAGE_EXECUTE_READ,
    PAGE_EXECUTE_READWRITE, PAGE_EXECUTE_WRITECOPY, PAGE_GUARD, PAGE_NOACCESS,
};

#[derive(Default, Debug, Clone)]
pub struct ResolvedAddrs {
    pub exe_base: usize,
    pub resolved_count: usize,
    pub total_count: usize,
    // Global data pointers / tables

    pub app_state: usize,
    pub main_wnd: usize,
    pub ui_base_tag: usize,
    pub screen_mgr_glob: usize,
    pub trophy_mgr: usize,
    pub comp_name_table: usize,
    pub comp_name_ovr: usize,
    // Functions & hooks
    pub get_bat_form: usize,
    pub get_bowl_form: usize,
    pub player_fitness: usize,
    pub trophy_add: usize,
    pub player_dtor: usize,
    pub player_set_keeper: usize,
    pub profile_refresh: usize,
    pub profile_stats: usize,
    pub profile_dtor: usize,
    pub player_editor_refresh: usize,
    pub player_retire_0: usize,
    pub player_retire_1: usize,
    pub player_retire_2: usize,
    pub player_retire_3: usize,
    pub player_retire_4: usize,
    pub player_retire_5: usize,
    pub db_load_all: usize,
    pub team_get_budget_rem: usize,
    pub team_add_player: usize,
    pub team_get_squad_player: usize,
    pub team_get_coach_obj: usize,
    pub team_get_field_obj: usize,
    pub team_get_physio_obj: usize,
    pub coach_set_sessions: usize,
    pub coach_assign_session: usize,
    pub team_max_overseas_sq: usize,
    pub team_max_overseas_xi: usize,
    pub team_max_overseas_t20: usize,
    pub player_max_worth: usize,
    pub match_data_setup: usize,
    pub cond_init: usize,
    pub cond_copy: usize,
    pub cond_dtor: usize,
    pub toss_screen_flip: usize,
    pub coin_anim: usize,
    pub set_injury_ban: usize,
    pub db_lookup_player: usize,
    pub plist_ctor: usize,
    pub plist_dtor: usize,
    pub plist_populate: usize,
    pub plist_placeholders: usize,
    pub plist_add_row: usize,
    pub str_hash: usize,
    pub player_age: usize,
    pub player_cur_bat: usize,
    pub player_peak_bat: usize,
    pub player_cur_bowl: usize,
    pub player_peak_bowl: usize,
    pub team_is_club: usize,
    pub team_is_franchise: usize,
    pub team_comp_id: usize,
    pub player_is_ovs_comp: usize,
    pub player_elig_id: usize,
    pub sim_bowl_delivery: usize,
    pub sim_commit_ball: usize,
    pub sim_check_wicket: usize,
    pub set_pitch_line: usize,
    pub set_ball_len: usize,
    pub day_buckets_len: usize,
    pub day_bucket_get: usize,
    pub db_team_lookup: usize,
    pub ui_find_ctrl_name: usize,
    pub ui_find_ctrl_hash: usize,
    pub dispatch_action: usize,
    pub show_ok_popup: usize,
    pub show_yesno_popup: usize,
    pub ai_contracts: usize,
    pub ai_contracts_eng: usize,
    pub ai_bid_round: usize,
    pub is_human_team: usize,
    pub coach_check: usize,
    pub ai_coach_team: usize,
    pub ai_skip_next_match: usize,
    pub is_match_today: usize,
    pub team_ai_select_xi: usize,
    pub make_xi_mode: usize,
    pub home_continue: usize,
    pub home_close_new_season: usize,
    pub team_sel_skip_match: usize,
    pub match_continue: usize,
    pub match_summary_continue: usize,
    pub test_sel_ai_done: usize,
    pub test_sel_continue: usize,
    pub transfers_finish_renew: usize,
    pub transfers_advance: usize,
    pub coach_physio_continue: usize,
    pub season_end_continue: usize,
}

static RESOLVED: OnceLock<ResolvedAddrs> = OnceLock::new();
static EMPTY: ResolvedAddrs = ResolvedAddrs {
    exe_base: 0,
    resolved_count: 0,
    total_count: 0,

    app_state: 0,
    main_wnd: 0,
    ui_base_tag: 0,
    screen_mgr_glob: 0,
    trophy_mgr: 0,
    comp_name_table: 0,
    comp_name_ovr: 0,
    get_bat_form: 0,
    get_bowl_form: 0,
    player_fitness: 0,
    trophy_add: 0,
    player_dtor: 0,
    player_set_keeper: 0,
    profile_refresh: 0,
    profile_stats: 0,
    profile_dtor: 0,
    player_editor_refresh: 0,
    player_retire_0: 0,
    player_retire_1: 0,
    player_retire_2: 0,
    player_retire_3: 0,
    player_retire_4: 0,
    player_retire_5: 0,
    db_load_all: 0,
    team_get_budget_rem: 0,
    team_add_player: 0,
    team_get_squad_player: 0,
    team_get_coach_obj: 0,
    team_get_field_obj: 0,
    team_get_physio_obj: 0,
    coach_set_sessions: 0,
    coach_assign_session: 0,
    team_max_overseas_sq: 0,
    team_max_overseas_xi: 0,
    team_max_overseas_t20: 0,
    player_max_worth: 0,
    match_data_setup: 0,
    cond_init: 0,
    cond_copy: 0,
    cond_dtor: 0,
    toss_screen_flip: 0,
    coin_anim: 0,
    set_injury_ban: 0,
    db_lookup_player: 0,
    plist_ctor: 0,
    plist_dtor: 0,
    plist_populate: 0,
    plist_placeholders: 0,
    plist_add_row: 0,
    str_hash: 0,
    player_age: 0,
    player_cur_bat: 0,
    player_peak_bat: 0,
    player_cur_bowl: 0,
    player_peak_bowl: 0,
    team_is_club: 0,
    team_is_franchise: 0,
    team_comp_id: 0,
    player_is_ovs_comp: 0,
    player_elig_id: 0,
    sim_bowl_delivery: 0,
    sim_commit_ball: 0,
    sim_check_wicket: 0,
    set_pitch_line: 0,
    set_ball_len: 0,
    day_buckets_len: 0,
    day_bucket_get: 0,
    db_team_lookup: 0,
    ui_find_ctrl_name: 0,
    ui_find_ctrl_hash: 0,
    dispatch_action: 0,
    show_ok_popup: 0,
    show_yesno_popup: 0,
    ai_contracts: 0,
    ai_contracts_eng: 0,
    ai_bid_round: 0,
    is_human_team: 0,
    coach_check: 0,
    ai_coach_team: 0,
    ai_skip_next_match: 0,
    is_match_today: 0,
    team_ai_select_xi: 0,
    make_xi_mode: 0,
    home_continue: 0,
    home_close_new_season: 0,
    team_sel_skip_match: 0,
    match_continue: 0,
    match_summary_continue: 0,
    test_sel_ai_done: 0,
    test_sel_continue: 0,
    transfers_finish_renew: 0,
    transfers_advance: 0,
    coach_physio_continue: 0,
    season_end_continue: 0,
};

pub fn addrs() -> &'static ResolvedAddrs {
    RESOLVED.get().unwrap_or(&EMPTY)
}

pub fn is_valid(addr: usize) -> bool {
    addr > 0x10000
}

fn parse_pattern(sig: &str) -> Vec<Option<u8>> {
    sig.split_whitespace()
        .map(|tok| {
            if tok == "??" || tok == "?" {
                None
            } else {
                u8::from_str_radix(tok, 16).ok()
            }
        })
        .collect()
}

fn find_matches(text: &[u8], text_va: usize, pat: &[Option<u8>], limit: usize) -> Vec<usize> {
    let mut best_start = 0usize;
    let mut best_len = 0usize;
    let mut cur_start = 0usize;
    let mut cur_len = 0usize;
    for (idx, p) in pat.iter().enumerate() {
        if p.is_some() {
            if cur_len == 0 {
                cur_start = idx;
            }
            cur_len += 1;
            if cur_len > best_len {
                best_start = cur_start;
                best_len = cur_len;
            }
        } else {
            cur_len = 0;
        }
    }
    if best_len == 0 || pat.is_empty() || text.len() < pat.len() {
        return Vec::new();
    }
    let anchor: Vec<u8> = pat[best_start..best_start + best_len]
        .iter()
        .map(|x| x.unwrap_or(0))
        .collect();
    let first = anchor[0];
    let plen = pat.len();
    let mut matches = Vec::new();
    let mut pos = 0usize;
    let search_end = text.len().saturating_sub(best_len);
    while pos <= search_end {
        let Some(rel) = text[pos..].iter().position(|&b| b == first) else {
            break;
        };
        let found = pos + rel;
        if found + best_len > text.len() {
            break;
        }
        if text[found..found + best_len] == anchor[..] && found >= best_start {
            let base = found - best_start;
            if base + plen <= text.len() {
                let mut ok = true;
                for (i, p) in pat.iter().enumerate() {
                    if let Some(byte) = p {
                        if text[base + i] != *byte {
                            ok = false;
                            break;
                        }
                    }
                }
                if ok {
                    matches.push(text_va + base);
                    if matches.len() >= limit {
                        break;
                    }
                }
            }
        }
        pos = found + 1;
    }
    matches
}

fn scan_unique(text: &[u8], text_va: usize, name: &str, sig: &str, missing: &mut Vec<String>) -> usize {
    let pat = parse_pattern(sig);
    let m = find_matches(text, text_va, &pat, 2);
    if m.len() == 1 {
        m[0]
    } else {
        missing.push(format!("{}(matches={})", name, m.len()));
        0
    }
}

fn scan_rip_data(
    text: &[u8],
    text_va: usize,
    name: &str,
    sig: &str,
    insn_len: usize,
    disp_off: usize,
    missing: &mut Vec<String>,
) -> usize {
    let va = scan_unique(text, text_va, name, sig, missing);
    if va == 0 {
        return 0;
    }
    let off = va - text_va + disp_off;
    if off + 4 > text.len() {
        missing.push(format!("{}(oob)", name));
        return 0;
    }
    let disp = i32::from_le_bytes([text[off], text[off + 1], text[off + 2], text[off + 3]]);
    va.wrapping_add(insn_len).wrapping_add(disp as isize as usize)
}

unsafe fn find_text_section(exe_base: usize) -> Option<(usize, usize)> {
    if *(exe_base as *const u16) != 0x5A4D {
        return None;
    }
    let e_lfanew = *((exe_base + 0x3C) as *const u32) as usize;
    let nt = exe_base + e_lfanew;
    if *(nt as *const u32) != 0x0000_4550 {
        return None;
    }
    let num_sec = *((nt + 6) as *const u16) as usize;
    let opt_sz = *((nt + 20) as *const u16) as usize;
    let sec_base = nt + 24 + opt_sz;
    for i in 0..num_sec {
        let sh = sec_base + i * 40;
        let name = std::slice::from_raw_parts(sh as *const u8, 8);
        if name.starts_with(b".text") {
            let vsize = *((sh + 8) as *const u32) as usize;
            let vaddr = *((sh + 12) as *const u32) as usize;
            let start = exe_base + vaddr;
            // Verify readable executable region via VirtualQuery
            let mut mbi: MEMORY_BASIC_INFORMATION = std::mem::zeroed();
            if VirtualQuery(start as *const _, &mut mbi, std::mem::size_of::<MEMORY_BASIC_INFORMATION>()) != 0 {
                let good_state = mbi.State == MEM_COMMIT;
                let prot = mbi.Protect;
                let no_guard = (prot & (PAGE_NOACCESS | PAGE_GUARD)) == 0;
                let exec = (prot & (PAGE_EXECUTE | PAGE_EXECUTE_READ | PAGE_EXECUTE_READWRITE | PAGE_EXECUTE_WRITECOPY)) != 0;
                if good_state && no_guard && exec {
                    let avail = (mbi.BaseAddress as usize + mbi.RegionSize).saturating_sub(start);
                    return Some((start, vsize.min(avail)));
                }
            }
            return Some((start, vsize));
        }
    }
    None
}

pub unsafe fn resolve(exe_base: usize) -> &'static ResolvedAddrs {
    RESOLVED.get_or_init(|| {
        let mut out = ResolvedAddrs::default();
        out.exe_base = exe_base;
        let Some((text_va, text_len)) = find_text_section(exe_base) else {
            crate::diag::log_line("RESOLVE ERROR: could not locate .text section");
            return out;
        };
        let text = std::slice::from_raw_parts(text_va as *const u8, text_len);
        let mut missing: Vec<String> = Vec::new();

        out.app_state = scan_rip_data(text, text_va, "APP_STATE", "48 89 05 ?? ?? ?? ?? 83 B8 7C 06 00 00 00 75 3C C6 05", 7, 3, &mut missing);
        out.main_wnd = scan_rip_data(text, text_va, "MAIN_WND", "8B 05 ?? ?? ?? ?? 80 B8 70 03 00 00 00 75 04 32 C0 EB 02 B0 01 88", 6, 2, &mut missing);
        out.ui_base_tag = scan_rip_data(text, text_va, "UI_BASE_TAG", "8B 05 ?? ?? ?? ?? 3B 83 C8 00 00 00 74 1B 85 C0 89 05", 6, 2, &mut missing);
        out.screen_mgr_glob = scan_rip_data(text, text_va, "SCREEN_MGR_GLOB", "8B 05 ?? ?? ?? ?? 83 B8 54 0D 00 00 01 0F 97 C0 E9", 6, 2, &mut missing);
        out.trophy_mgr = scan_rip_data(text, text_va, "TROPHY_MGR", "48 89 05 ?? ?? ?? ?? 48 89 05 ?? ?? ?? ?? 40 38 3D ?? ?? ?? ?? 75", 7, 3, &mut missing);
        out.comp_name_table = scan_rip_data(text, text_va, "COMP_NAME_TABLE", "48 8D 0D ?? ?? ?? ?? 4C 03 C1 48 8B D0 48 8D 4C 24 24 E8", 7, 3, &mut missing);
        out.comp_name_ovr = scan_rip_data(text, text_va, "COMP_NAME_OVR", "48 8D 35 ?? ?? ?? ?? 0F 1F 84 00 00 00 00 00 48 8B FB 48 C1 E7 04", 7, 3, &mut missing);
        out.get_bat_form = scan_unique(text, text_va, "GET_BAT_FORM", "40 53 48 83 EC 20 44 0F B6 81 BB 05 00 00 48 8B DA 49 C1 E0", &mut missing);
        out.get_bowl_form = scan_unique(text, text_va, "GET_BOWL_FORM", "40 53 48 83 EC 20 44 0F B6 81 BC 05 00 00 48 8B DA 49 C1 E0", &mut missing);
        out.player_fitness = scan_unique(text, text_va, "PLAYER_FITNESS", "40 53 48 83 EC 30 44 8B 81 E0 02 00 00 48 8D 44 24 40 48 89 44 24 28 41 B9 0B 00 00 00 41 C1", &mut missing);
        out.trophy_add = scan_unique(text, text_va, "TROPHY_ADD", "48 89 5C 24 08 48 89 74 24 10 57 48 83 EC 20 8B 59 14 8B F2 48 8B F9 41 B8", &mut missing);
        out.player_dtor = scan_unique(text, text_va, "PLAYER_DTOR", "48 89 4C 24 08 53 48 83 EC 20 48 8B D9 48 8D 05 ?? ?? ?? ?? 48 89 01 48 81 C1 20 43 00 00 E8", &mut missing);
        out.player_set_keeper = scan_unique(text, text_va, "PLAYER_SET_KEEPER", "48 89 5C 24 08 57 48 83 EC 20 8B DA 48 8B F9 E8 ?? ?? ?? ?? 44 8B 87 04 03 00 00 48 8B CF", &mut missing);
        out.profile_refresh = scan_unique(text, text_va, "PROFILE_REFRESH", "40 55 53 56 57 41 54 41 55 41 56 41 57 48 8D 6C 24 98 48 81 EC 68 01 00 00 48 8B 05 ?? ?? ?? ?? 48 33 C4 48 89 45 50 48 8B D9 48 8B B9 68 07 00 00", &mut missing);
        out.profile_stats = scan_unique(text, text_va, "PROFILE_STATS", "40 55 53 56 57 41 54 41 55 41 56 41 57 48 8D AC 24 28 FC FF FF 48 81 EC D8 04 00 00 0F 29 B4 24 C0 04 00", &mut missing);
        out.profile_dtor = scan_unique(text, text_va, "PROFILE_DTOR", "48 89 5C 24 10 48 89 74 24 18 48 89 4C 24 08 57 48 83 EC 20 48 8B D9 48 8D 05 ?? ?? ?? ?? 48 89 01 48 8B 89 10 08 00 00 33 FF 48 85", &mut missing);
        out.player_editor_refresh = scan_unique(text, text_va, "PLAYER_EDITOR_REFRESH", "40 55 53 56 57 41 54 41 55 41 56 41 57 48 8D 6C 24 E1 48 81 EC D8 00 00 00 48 8B 05 ?? ?? ?? ?? 48 33 C4 48 89 45 07 48 8B F1 45 33 C0 48 8D 54", &mut missing);
        out.player_retire_0 = scan_unique(text, text_va, "PLAYER_RETIRE_0", "48 89 5C 24 08 57 48 83 EC 20 8B DA 48 8B F9 E8 ?? ?? ?? ?? 83 A7 1C 03 00 00 BF 48", &mut missing);
        out.player_retire_1 = scan_unique(text, text_va, "PLAYER_RETIRE_1", "48 89 5C 24 08 57 48 83 EC 20 8B DA 48 8B F9 E8 ?? ?? ?? ?? 81 A7 1C 03 00 00 7F FF FF FF 48 8B CF", &mut missing);
        out.player_retire_2 = scan_unique(text, text_va, "PLAYER_RETIRE_2", "48 89 5C 24 08 57 48 83 EC 20 8B DA 48 8B F9 E8 ?? ?? ?? ?? 81 A7 1C 03 00 00 FF FE FF FF 48 8B CF 83", &mut missing);
        out.player_retire_3 = scan_unique(text, text_va, "PLAYER_RETIRE_3", "48 89 5C 24 08 57 48 83 EC 20 8B DA 48 8B F9 E8 ?? ?? ?? ?? 81 A7 1C 03 00 00 FF FD FF FF 48 8B CF 83", &mut missing);
        out.player_retire_4 = scan_unique(text, text_va, "PLAYER_RETIRE_4", "48 89 5C 24 08 57 48 83 EC 20 8B DA 48 8B F9 E8 ?? ?? ?? ?? 81 A7 1C 03 00 00 FF FB FF FF 48 8B CF 83", &mut missing);
        out.player_retire_5 = scan_unique(text, text_va, "PLAYER_RETIRE_5", "48 89 5C 24 08 57 48 83 EC 20 8B DA 48 8B F9 E8 ?? ?? ?? ?? 81 A7 1C 03 00 00 FF F7 FF FF 48 8B CF 83", &mut missing);
        out.db_load_all = scan_unique(text, text_va, "DB_LOAD_ALL", "40 55 53 56 57 41 56 41 57 48 8D 6C 24 A8 48 81 EC 58 01 00", &mut missing);
        out.team_get_budget_rem = scan_unique(text, text_va, "TEAM_GET_BUDGET_REM", "48 89 5C 24 10 48 89 6C 24 18 57 41 56 41 57 48 83 EC 20 8B B9 B4 02 00 00 48", &mut missing);
        out.team_add_player = scan_unique(text, text_va, "TEAM_ADD_PLAYER", "48 89 5C 24 08 48 89 74 24 10 57 48 83 EC 20 48 63 59 30 0F B7 F2 48 8B F9", &mut missing);
        out.team_get_coach_obj = scan_unique(text, text_va, "TEAM_GET_COACH_OBJ", "48 89 5C 24 08 57 48 83 EC 20 48 8B D9 48 8B FA 48 8B 89 D8 02 00 00 4C 8B C7 48 81 C1 A0 01 00 00 0F B7 93 A0 02 00 00 48 C7 07", &mut missing);
        out.team_get_field_obj = scan_unique(text, text_va, "TEAM_GET_FIELD_OBJ", "48 89 5C 24 08 57 48 83 EC 20 48 8B D9 48 8B FA 48 8B 89 D8 02 00 00 4C 8B C7 48 81 C1 A0 01 00 00 0F B7 93 A2 02 00 00 48 C7 07", &mut missing);
        out.team_get_physio_obj = scan_unique(text, text_va, "TEAM_GET_PHYSIO_OBJ", "48 89 5C 24 08 57 48 83 EC 20 48 8B D9 48 8B FA 48 8B 89 D8 02 00 00 4C 8B C7 48 81 C1 A0 01 00 00 0F B7 93 A4 02 00 00 48 C7 07", &mut missing);
        out.coach_set_sessions = scan_unique(text, text_va, "COACH_SET_SESSIONS", "44 8B 41 10 85 D2 7F 09 41 83 E0 F0 44 89 41 10 C3 83 FA 0A", &mut missing);
        out.coach_assign_session = scan_unique(text, text_va, "COACH_ASSIGN_SESSION", "48 85 D2 0F 84 ?? ?? ?? ?? 48 89 5C 24 20 55 56 57 48 83 EC", &mut missing);
        out.team_max_overseas_sq = scan_unique(text, text_va, "TEAM_MAX_OVERSEAS_SQ", "40 53 48 83 EC 20 8B DA E8 ?? ?? ?? ?? 83 F8 16 77 7C 48 8D", &mut missing);
        out.team_max_overseas_xi = scan_unique(text, text_va, "TEAM_MAX_OVERSEAS_XI", "48 83 EC 28 85 D2 74 27 E8 ?? ?? ?? ?? 83 F8 16 77 76 48 8D", &mut missing);
        out.team_max_overseas_t20 = scan_unique(text, text_va, "TEAM_MAX_OVERSEAS_T20", "48 83 EC 28 E8 ?? ?? ?? ?? 83 F8 16 77 29 48 8D 15", &mut missing);
        out.player_max_worth = scan_unique(text, text_va, "PLAYER_MAX_WORTH", "48 8B C4 48 89 58 10 55 56 57 48 81 EC 90 00 00 00 0F 29 70", &mut missing);
        out.match_data_setup = scan_unique(text, text_va, "MATCH_DATA_SETUP", "48 89 5C 24 20 48 89 4C 24 08 55 56 57 41 54 41 55 41 56 41 57 48 8B EC 48 83 EC 60 0F", &mut missing);
        out.cond_init = scan_unique(text, text_va, "COND_INIT", "48 89 5C 24 10 44 89 44 24 18 48 89 4C 24 08 55 56 57 41 54 41 55 41 56 41 57 48 83 EC 30 4D 8B F9 41", &mut missing);
        out.cond_copy = scan_unique(text, text_va, "COND_COPY", "48 89 5C 24 18 48 89 4C 24 08 56 57 41 56 48 83 EC 20 48 8B F2 48 8B F9 E8", &mut missing);
        out.cond_dtor = scan_unique(text, text_va, "COND_DTOR", "48 89 5C 24 18 48 89 4C 24 08 55 56 57 48 83 EC 20 48 8B D9 48 8D 05 ?? ?? ?? ?? 48 89 01 33 ED 8B FD 39 69 18", &mut missing);
        out.toss_screen_flip = scan_unique(text, text_va, "TOSS_SCREEN_FLIP", "48 89 5C 24 08 55 56 57 48 8B EC 48 83 EC 50 48 8B F9 C7 45 D0 00 00 00", &mut missing);
        out.coin_anim = scan_unique(text, text_va, "COIN_ANIM", "48 89 74 24 18 57 48 83 EC 50 80 B9 5C 0B 00 00 00 48 8B F9", &mut missing);
        out.set_injury_ban = scan_unique(text, text_va, "SET_INJURY_BAN", "48 89 5C 24 18 56 57 41 56 48 83 EC 20 48 63 F2 4C 8B F1 83 FE", &mut missing);
        out.plist_ctor = scan_unique(text, text_va, "PLIST_CTOR", "48 89 5C 24 18 55 56 57 41 54 41 55 41 56 41 57 48 81 EC B0 00 00 00 48 8B 05 ?? ?? ?? ?? 48 33 C4 48 89 84 24 A0 00 00 00 44 88 4C 24 20 41 8B F8", &mut missing);
        out.plist_dtor = scan_unique(text, text_va, "PLIST_DTOR", "48 89 5C 24 18 48 89 74 24 20 48 89 4C 24 08 57 48 83 EC 20 48 8B D9 48 8D 05 ?? ?? ?? ?? 48 89 01 48 8B 89 E0 04 00 00 33 FF 48", &mut missing);
        out.plist_populate = scan_unique(text, text_va, "PLIST_POPULATE", "40 55 53 56 57 41 54 41 55 41 56 41 57 48 8D 6C 24 F8 48 81 EC 08 01 00 00 48 8B 05 ?? ?? ?? ?? 48 33 C4 48 89 45 F0 48 8B D9 45 33 FF 44", &mut missing);
        out.plist_placeholders = scan_unique(text, text_va, "PLIST_PLACEHOLDERS", "40 53 55 56 57 41 54 41 55 41 56 41 57 48 81 EC A8 00 00 00 48 8B 05 ?? ?? ?? ?? 48 33 C4 48 89 84 24 90 00 00 00 48 8B F9 BA 01 00 00", &mut missing);
        out.plist_add_row = scan_unique(text, text_va, "PLIST_ADD_ROW", "48 89 5C 24 18 55 56 57 41 54 41 55 41 56 41 57 48 8D 6C 24 B0 48 81 EC 50 01 00", &mut missing);
        out.str_hash = scan_unique(text, text_va, "STR_HASH", "40 55 41 54 48 8B EC 48 83 EC 28 8B 05 ?? ?? ?? ?? 4C 8B E1 F2 0F 10 05", &mut missing);
        out.player_age = scan_unique(text, text_va, "PLAYER_AGE", "48 89 5C 24 08 48 89 74 24 10 57 48 81 EC A0 00 00 00 48 8B F9 48 8D 4C 24 70 E8", &mut missing);
        out.player_cur_bat = scan_unique(text, text_va, "PLAYER_CUR_BAT", "48 89 5C 24 18 56 48 83 EC 20 F6 41 4C 08 48 8D B1 08 03 00", &mut missing);
        out.player_peak_bat = scan_unique(text, text_va, "PLAYER_PEAK_BAT", "40 55 56 41 57 48 83 EC 40 4C 8B FA 41 8B E8 48 8D 54 24 70 48 8B F1 E8 ?? ?? ?? ?? 48 8B CE E8 ?? ?? ?? ?? 48 8B CE 3B C5 75 14 49 8B D7 E8 ?? ?? ?? ?? 49 8B C7 48 83 C4 40 41 5F 5E 5D C3 48 89 5C 24 60 48 89 7C 24 38 4C 89 74 24 30 E8 ?? ?? ?? ?? 48 8B CE 3B C5 7E 74 E8", &mut missing);
        out.player_cur_bowl = scan_unique(text, text_va, "PLAYER_CUR_BOWL", "48 89 5C 24 08 48 89 7C 24 10 F6 41 4C 08 4C 8B C2 75 21 8B 81 30 43 00 00 3D 00 40", &mut missing);
        out.player_peak_bowl = scan_unique(text, text_va, "PLAYER_PEAK_BOWL", "40 55 56 41 57 48 83 EC 40 4C 8B FA 41 8B E8 48 8D 54 24 70 48 8B F1 E8 ?? ?? ?? ?? 48 8B CE E8 ?? ?? ?? ?? 48 8B CE 3B C5 75 14 49 8B D7 E8 ?? ?? ?? ?? 49 8B C7 48 83 C4 40 41 5F 5E 5D C3 48 89 5C 24 60 48 89 7C 24 38 4C 89 74 24 30 E8 ?? ?? ?? ?? 48 8B CE 3B C5 0F 8E ?? ?? ?? ?? E8", &mut missing);
        out.team_comp_id = scan_unique(text, text_va, "TEAM_COMP_ID", "40 53 48 83 EC 20 48 8B D9 0F B7 41 38 66 FF C8 66 83 F8 01", &mut missing);
        out.player_is_ovs_comp = scan_unique(text, text_va, "PLAYER_IS_OVS_COMP", "48 89 5C 24 08 57 48 83 EC 20 F6 41 4C 08 8B FA 74 0B 8B 99", &mut missing);
        out.player_elig_id = scan_unique(text, text_va, "PLAYER_ELIG_ID", "48 89 5C 24 08 48 89 74 24 10 57 48 83 EC 20 0F B7 79 48 48 8B D9 0F B7", &mut missing);
        out.sim_bowl_delivery = scan_unique(text, text_va, "SIM_BOWL_DELIVERY", "48 89 5C 24 10 55 56 57 41 54 41 55 41 56 41 57 48 8B EC 48 83 EC 50 44 8B EA 48 8B D9 48", &mut missing);
        out.sim_commit_ball = scan_unique(text, text_va, "SIM_COMMIT_BALL", "48 89 5C 24 10 48 89 6C 24 18 56 57 41 54 41 56 41 57 48 83 EC 30 4C 8B E2 48 8B F1 8B", &mut missing);
        out.sim_check_wicket = scan_unique(text, text_va, "SIM_CHECK_WICKET", "40 55 53 56 57 41 54 41 55 41 56 41 57 48 8D AC 24 58 FF FF FF 48 81 EC A8 01 00 00 4C 8B F1 48 8B 49 40", &mut missing);
        out.set_pitch_line = scan_unique(text, text_va, "SET_PITCH_LINE", "40 53 57 48 83 EC 38 48 8B F9 85 D2 7F 16 C7 41 04 00 00 00", &mut missing);
        out.set_ball_len = scan_unique(text, text_va, "SET_BALL_LEN", "40 53 48 83 EC 20 8B 02 41 B8 01 00 00 00 BA 09 00 00 00 48", &mut missing);
        out.day_buckets_len = scan_unique(text, text_va, "DAY_BUCKETS_LEN", "40 55 57 41 56 48 83 EC 20 33 FF 33 ED 4C 8B F1 39 79 14 0F", &mut missing);
        out.day_bucket_get = scan_unique(text, text_va, "DAY_BUCKET_GET", "40 53 55 56 57 41 54 41 55 41 56 41 57 48 83 EC 28 33 F6 33 FF 44 8B FA 4C", &mut missing);
        out.ui_find_ctrl_name = scan_unique(text, text_va, "UI_FIND_CTRL_NAME", "40 53 48 81 EC 90 00 00 00 48 8B 05 ?? ?? ?? ?? 48 33 C4 48 89 84 24", &mut missing);
        out.ui_find_ctrl_hash = scan_unique(text, text_va, "UI_FIND_CTRL_HASH", "89 54 24 10 48 83 EC 28 48 8B 05 ?? ?? ?? ?? 48 8B 88 68 03 00 00", &mut missing);
        out.dispatch_action = scan_unique(text, text_va, "DISPATCH_ACTION", "40 53 55 56 57 48 83 EC 28 83 3A 00 49 8B F1 49 8B E8 48 8B", &mut missing);
        out.show_ok_popup = scan_unique(text, text_va, "SHOW_OK_POPUP", "40 55 53 56 57 41 54 41 55 41 56 41 57 48 8D 6C 24 F9 48 81 EC D8 00 00 00 48 8B 05 ?? ?? ?? ?? 48 33 C4 48 89 45 EF 49 8B F1 49 8B D8 48 89 5D 87 4C 8B F2 48 89 54 24 50 4C 8B F9 4C 8B 6D 6F 4C 8B 65 77 80 7D 7F 00 74 58 33 D2 E8", &mut missing);
        out.show_yesno_popup = scan_unique(text, text_va, "SHOW_YESNO_POPUP", "40 55 53 56 57 41 54 41 55 41 56 41 57 48 8D 6C 24 F9 48 81 EC E8 00 00 00 48 8B 05", &mut missing);
        out.ai_contracts = scan_unique(text, text_va, "AI_CONTRACTS", "48 89 5C 24 18 44 89 4C 24 20 55 56 57 41 54 41 55 41 56 41", &mut missing);
        out.ai_contracts_eng = scan_unique(text, text_va, "AI_CONTRACTS_ENG", "48 89 5C 24 18 48 89 6C 24 20 56 57 41 54 41 56 41 57 48 83 EC 30 4D 8B F1 45 8B F8 8B", &mut missing);
        out.ai_bid_round = scan_unique(text, text_va, "AI_BID_ROUND", "44 89 4C 24 20 4C 89 44 24 18 89 54 24 10 48 89 4C 24 08 55 53 56 57 41 54 41", &mut missing);
        out.is_human_team = scan_unique(text, text_va, "IS_HUMAN_TEAM", "40 53 55 56 57 48 83 EC 28 48 8B EA 48 8B F1 33 DB 0F 1F 40 00 66", &mut missing);
        out.coach_check = scan_unique(text, text_va, "COACH_CHECK", "48 89 5C 24 08 57 48 83 EC 30 83 79 28 04 48 8B D9 74 53 8B", &mut missing);
        out.ai_coach_team = scan_unique(text, text_va, "AI_COACH_TEAM", "48 89 54 24 10 55 53 56 57 41 54 41 55 41 56 41 57 48 8B EC 48 83 EC 58 8B 35 ?? ?? ?? ?? 45", &mut missing);
        out.ai_skip_next_match = scan_unique(text, text_va, "AI_SKIP_NEXT_MATCH", "40 56 48 83 EC 40 48 8B 91 F0 00 00 00 48 8B F1 48 85 D2 0F", &mut missing);
        out.is_match_today = scan_unique(text, text_va, "IS_MATCH_TODAY", "48 89 5C 24 08 48 89 74 24 10 57 48 83 EC 20 48 8B F2 48 85 D2 74 3A 48 63 41", &mut missing);
        out.team_ai_select_xi = scan_unique(text, text_va, "TEAM_AI_SELECT_XI", "44 89 4C 24 20 44 89 44 24 18 48 89 54 24 10 55 53 56 57 41 54 41", &mut missing);
        out.make_xi_mode = scan_unique(text, text_va, "MAKE_XI_MODE", "48 89 5C 24 08 57 48 83 EC 20 48 8B D9 BF 1E 00 00 00 83 FA 05 77 3A 48 63 C2 48 8D 0D ?? ?? ?? ?? 8B 94 81 18 61 34 00 48 03 D1", &mut missing);
        out.home_continue = scan_unique(text, text_va, "HOME_CONTINUE", "40 55 53 56 57 41 56 48 8B EC 48 83 EC 50 48 8B D9 48 8B 81 B0 01 00", &mut missing);
        out.home_close_new_season = scan_unique(text, text_va, "HOME_CLOSE_NEW_SEASON", "40 53 48 83 EC 20 48 8B D9 C7 81 E4 00 00 00 00 00 00 00 48", &mut missing);
        out.team_sel_skip_match = scan_unique(text, text_va, "TEAM_SEL_SKIP_MATCH", "48 89 5C 24 10 56 57 41 56 48 83 EC 50 8B F2 4C 8B F1 E8", &mut missing);
        out.match_continue = scan_unique(text, text_va, "MATCH_CONTINUE", "40 55 53 56 57 48 8B EC 48 83 EC 68 48 8B D9 48 8B 81 50 09", &mut missing);
        out.match_summary_continue = scan_unique(text, text_va, "MATCH_SUMMARY_CONTINUE", "48 89 5C 24 08 57 48 83 EC 20 48 8B F9 48 8B 05 ?? ?? ?? ?? 48 85 C0 75 24 B9 18 07 00 00 E8", &mut missing);
        out.test_sel_ai_done = scan_unique(text, text_va, "TEST_SEL_AI_DONE", "48 89 5C 24 10 48 89 74 24 18 57 48 83 EC 30 48 8B F1 48 8B 05", &mut missing);
        out.test_sel_continue = scan_unique(text, text_va, "TEST_SEL_CONTINUE", "40 55 53 56 57 41 54 41 55 41 56 41 57 48 8D 6C 24 E1 48 81 EC A8 00 00 00 48 8B D9 48 8B 89 A0 03 00", &mut missing);
        out.transfers_finish_renew = scan_unique(text, text_va, "TRANSFERS_FINISH_RENEW", "40 53 56 41 56 48 83 EC 20 48 8B F1 C7 81 94 04 00 00 0A 00", &mut missing);
        out.transfers_advance = scan_unique(text, text_va, "TRANSFERS_ADVANCE", "40 53 48 83 EC 50 48 8B D9 48 8B 81 A8 04 00 00 83 B9 80 04", &mut missing);
        out.coach_physio_continue = scan_unique(text, text_va, "COACH_PHYSIO_CONTINUE", "40 53 48 83 EC 20 48 8B D9 E8 ?? ?? ?? ?? 84 C0 75 7E 48 8B 05", &mut missing);
        out.season_end_continue = scan_unique(text, text_va, "SEASON_END_CONTINUE", "40 53 48 83 EC 20 48 8B D9 E8 ?? ?? ?? ?? 84 C0 0F 85 ?? ?? ?? ?? 48 8B 05 ?? ?? ?? ?? 48 85 C0 75 24 B9 18 07 00 00 E8 ?? ?? ?? ?? 48 89 44 24 38 48 85 C0 74 09 48 8B C8 E8 ?? ?? ?? ?? 90 48 89 05 ?? ?? ?? ?? 48 8B 88 88 06 00 00 E8 ?? ?? ?? ?? 85 C0 7E 3E 48 8B 05", &mut missing);

        let db_inner = scan_unique(text, text_va, "DB_LOOKUP_INNER", "4C 8B 51 08 44 0F B7 CA 4D 85 D2 74 23 33 D2 41 8B C1 C1 E8", &mut missing);
        let club_inner = scan_unique(text, text_va, "COMP_IS_CLUB_INNER", "40 53 48 83 EC 20 0F B7 D9 8D 43 FF 66 83 F8 11 0F 86", &mut missing);
        let fran_inner = scan_unique(text, text_va, "COMP_IS_FRANCHISE_INNER", "40 53 48 83 EC 20 0F B7 D9 B9 C2 00 00 00 0F B7 C3 66 2B C1 66 83 F8 09 0F 86 ?? ?? ?? ?? B9 CC 00 00 00 0F B7", &mut missing);

        if db_inner != 0 {
            let thunk_pat = parse_pattern("49 C7 00 00 00 00 00 E9 ?? ?? ?? ?? CC");
            for m in find_matches(text, text_va, &thunk_pat, 16) {
                let off = m - text_va + 8;
                let disp = i32::from_le_bytes([text[off], text[off + 1], text[off + 2], text[off + 3]]);
                if m.wrapping_add(12).wrapping_add(disp as isize as usize) == db_inner {
                    out.db_lookup_player = m;
                    out.db_team_lookup = m;
                    break;
                }
            }
        }
        if out.db_lookup_player == 0 {
            missing.push("DB_LOOKUP_PLAYER(0)".to_string());
            missing.push("DB_TEAM_LOOKUP(0)".to_string());
        }

        if out.db_lookup_player != 0 {
            let sq_pat = parse_pattern("48 63 C2 48 8B 51 28 48 8B 89 D8 02 00 00 48 81 C1 E8 00 00 00 0F B7 14 42 E9 ?? ?? ?? ??");
            for m in find_matches(text, text_va, &sq_pat, 8) {
                let off = m - text_va + 26;
                let disp = i32::from_le_bytes([text[off], text[off + 1], text[off + 2], text[off + 3]]);
                let tgt = m.wrapping_add(30).wrapping_add(disp as isize as usize);
                // Any matching thunk jumping to db_inner is functionally identical
                let is_db = if tgt == out.db_lookup_player {
                    true
                } else if tgt >= text_va && tgt + 12 <= text_va + text.len() {
                    let toff = tgt - text_va;
                    text[toff..toff + 8] == [0x49, 0xC7, 0x00, 0x00, 0x00, 0x00, 0x00, 0xE9] && {
                        let d2 = i32::from_le_bytes([text[toff + 8], text[toff + 9], text[toff + 10], text[toff + 11]]);
                        tgt.wrapping_add(12).wrapping_add(d2 as isize as usize) == db_inner
                    }
                } else {
                    false
                };
                if is_db {
                    out.team_get_squad_player = m;
                    break;
                }
            }
        }
        if out.team_get_squad_player == 0 {
            missing.push("TEAM_GET_SQUAD_PLAYER(0)".to_string());
        }

        if club_inner != 0 || fran_inner != 0 {
            let wrap_pat = parse_pattern("48 8B D1 41 B8 38 00 00 00 B9 3A 00 00 00 0F B7 42 3A 66 39 42 38 41 0F 44 C8 0F B7 0C 11 E9 ?? ?? ?? ??");
            for m in find_matches(text, text_va, &wrap_pat, 16) {
                let off = m - text_va + 31;
                let disp = i32::from_le_bytes([text[off], text[off + 1], text[off + 2], text[off + 3]]);
                let tgt = m.wrapping_add(35).wrapping_add(disp as isize as usize);
                if club_inner != 0 && tgt == club_inner {
                    out.team_is_club = m;
                }
                if fran_inner != 0 && tgt == fran_inner {
                    out.team_is_franchise = m;
                }
            }
        }
        if out.team_is_club == 0 {
            missing.push("TEAM_IS_CLUB(0)".to_string());
        }
        if out.team_is_franchise == 0 {
            missing.push("TEAM_IS_FRANCHISE(0)".to_string());
        }


        out.total_count = 94;
        out.resolved_count = (out.app_state != 0) as usize + (out.main_wnd != 0) as usize + (out.ui_base_tag != 0) as usize + (out.screen_mgr_glob != 0) as usize + (out.trophy_mgr != 0) as usize + (out.comp_name_table != 0) as usize + (out.comp_name_ovr != 0) as usize + (out.get_bat_form != 0) as usize + (out.get_bowl_form != 0) as usize + (out.player_fitness != 0) as usize + (out.trophy_add != 0) as usize + (out.player_dtor != 0) as usize + (out.player_set_keeper != 0) as usize + (out.profile_refresh != 0) as usize + (out.profile_stats != 0) as usize + (out.profile_dtor != 0) as usize + (out.player_editor_refresh != 0) as usize + (out.player_retire_0 != 0) as usize + (out.player_retire_1 != 0) as usize + (out.player_retire_2 != 0) as usize + (out.player_retire_3 != 0) as usize + (out.player_retire_4 != 0) as usize + (out.player_retire_5 != 0) as usize + (out.db_load_all != 0) as usize + (out.team_get_budget_rem != 0) as usize + (out.team_add_player != 0) as usize + (out.team_get_squad_player != 0) as usize + (out.team_get_coach_obj != 0) as usize + (out.team_get_field_obj != 0) as usize + (out.team_get_physio_obj != 0) as usize + (out.coach_set_sessions != 0) as usize + (out.coach_assign_session != 0) as usize + (out.team_max_overseas_sq != 0) as usize + (out.team_max_overseas_xi != 0) as usize + (out.team_max_overseas_t20 != 0) as usize + (out.player_max_worth != 0) as usize + (out.match_data_setup != 0) as usize + (out.cond_init != 0) as usize + (out.cond_copy != 0) as usize + (out.cond_dtor != 0) as usize + (out.toss_screen_flip != 0) as usize + (out.coin_anim != 0) as usize + (out.set_injury_ban != 0) as usize + (out.db_lookup_player != 0) as usize + (out.plist_ctor != 0) as usize + (out.plist_dtor != 0) as usize + (out.plist_populate != 0) as usize + (out.plist_placeholders != 0) as usize + (out.plist_add_row != 0) as usize + (out.str_hash != 0) as usize + (out.player_age != 0) as usize + (out.player_cur_bat != 0) as usize + (out.player_peak_bat != 0) as usize + (out.player_cur_bowl != 0) as usize + (out.player_peak_bowl != 0) as usize + (out.team_is_club != 0) as usize + (out.team_is_franchise != 0) as usize + (out.team_comp_id != 0) as usize + (out.player_is_ovs_comp != 0) as usize + (out.player_elig_id != 0) as usize + (out.sim_bowl_delivery != 0) as usize + (out.sim_commit_ball != 0) as usize + (out.sim_check_wicket != 0) as usize + (out.set_pitch_line != 0) as usize + (out.set_ball_len != 0) as usize + (out.day_buckets_len != 0) as usize + (out.day_bucket_get != 0) as usize + (out.db_team_lookup != 0) as usize + (out.ui_find_ctrl_name != 0) as usize + (out.ui_find_ctrl_hash != 0) as usize + (out.dispatch_action != 0) as usize + (out.show_ok_popup != 0) as usize + (out.show_yesno_popup != 0) as usize + (out.ai_contracts != 0) as usize + (out.ai_contracts_eng != 0) as usize + (out.ai_bid_round != 0) as usize + (out.is_human_team != 0) as usize + (out.coach_check != 0) as usize + (out.ai_coach_team != 0) as usize + (out.ai_skip_next_match != 0) as usize + (out.is_match_today != 0) as usize + (out.team_ai_select_xi != 0) as usize + (out.make_xi_mode != 0) as usize + (out.home_continue != 0) as usize + (out.home_close_new_season != 0) as usize + (out.team_sel_skip_match != 0) as usize + (out.match_continue != 0) as usize + (out.match_summary_continue != 0) as usize + (out.test_sel_ai_done != 0) as usize + (out.test_sel_continue != 0) as usize + (out.transfers_finish_renew != 0) as usize + (out.transfers_advance != 0) as usize + (out.coach_physio_continue != 0) as usize + (out.season_end_continue != 0) as usize;
        crate::diag::log_line(&format!(
            "RESOLVE: {}/{} targets resolved (text=0x{:X}..+0x{:X}, missing={})",
            out.resolved_count,
            out.total_count,
            text_va,
            text_len,
            if missing.is_empty() { "none".to_string() } else { missing.join(", ") }
        ));
        out
    })
}


#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn verify_all_signatures_on_local_exe() {
        let Ok(bytes) = std::fs::read(r"d:\CC26\CricketCaptain.exe") else {
            return; // Skip if game EXE not present at default path
        };
        // Locate .text raw data & VirtualAddress
        assert_eq!(&bytes[0..2], b"MZ");
        let e_lfanew = u32::from_le_bytes(bytes[0x3C..0x40].try_into().unwrap()) as usize;
        let nt = e_lfanew;
        assert_eq!(&bytes[nt..nt + 4], b"PE\0\0");
        let num_sec = u16::from_le_bytes(bytes[nt + 6..nt + 8].try_into().unwrap()) as usize;
        let opt_sz = u16::from_le_bytes(bytes[nt + 20..nt + 22].try_into().unwrap()) as usize;
        let sec_base = nt + 24 + opt_sz;
        let mut text_va = 0usize;
        let mut text_raw = 0usize;
        let mut text_vsize = 0usize;
        for i in 0..num_sec {
            let sh = sec_base + i * 40;
            if bytes[sh..sh + 8].starts_with(b".text") {
                text_vsize = u32::from_le_bytes(bytes[sh + 8..sh + 12].try_into().unwrap()) as usize;
                text_va = 0x14000_0000usize + u32::from_le_bytes(bytes[sh + 12..sh + 16].try_into().unwrap()) as usize;
                text_raw = u32::from_le_bytes(bytes[sh + 20..sh + 24].try_into().unwrap()) as usize;
                break;
            }
        }
        assert!(text_va != 0 && text_raw != 0);
        let text = &bytes[text_raw..text_raw + text_vsize];
        let mut missing = Vec::new();

        assert_eq!(scan_rip_data(text, text_va, "APP_STATE", "48 89 05 ?? ?? ?? ?? 83 B8 7C 06 00 00 00 75 3C C6 05", 7, 3, &mut missing), 0x1407068B0, "APP_STATE");
        assert_eq!(scan_rip_data(text, text_va, "MAIN_WND", "8B 05 ?? ?? ?? ?? 80 B8 70 03 00 00 00 75 04 32 C0 EB 02 B0 01 88", 6, 2, &mut missing), 0x140706B30, "MAIN_WND");
        assert_eq!(scan_rip_data(text, text_va, "UI_BASE_TAG", "8B 05 ?? ?? ?? ?? 3B 83 C8 00 00 00 74 1B 85 C0 89 05", 6, 2, &mut missing), 0x1407067E4, "UI_BASE_TAG");
        assert_eq!(scan_rip_data(text, text_va, "SCREEN_MGR_GLOB", "8B 05 ?? ?? ?? ?? 83 B8 54 0D 00 00 01 0F 97 C0 E9", 6, 2, &mut missing), 0x1408AFED8, "SCREEN_MGR_GLOB");
        assert_eq!(scan_rip_data(text, text_va, "TROPHY_MGR", "48 89 05 ?? ?? ?? ?? 48 89 05 ?? ?? ?? ?? 40 38 3D ?? ?? ?? ?? 75", 7, 3, &mut missing), 0x1408B0350, "TROPHY_MGR");
        assert_eq!(scan_rip_data(text, text_va, "COMP_NAME_TABLE", "48 8D 0D ?? ?? ?? ?? 4C 03 C1 48 8B D0 48 8D 4C 24 24 E8", 7, 3, &mut missing), 0x140723C20, "COMP_NAME_TABLE");
        assert_eq!(scan_rip_data(text, text_va, "COMP_NAME_OVR", "48 8D 35 ?? ?? ?? ?? 0F 1F 84 00 00 00 00 00 48 8B FB 48 C1 E7 04", 7, 3, &mut missing), 0x140723F20, "COMP_NAME_OVR");
        assert_eq!(scan_unique(text, text_va, "GET_BAT_FORM", "40 53 48 83 EC 20 44 0F B6 81 BB 05 00 00 48 8B DA 49 C1 E0", &mut missing), 0x140292130, "GET_BAT_FORM");
        assert_eq!(scan_unique(text, text_va, "GET_BOWL_FORM", "40 53 48 83 EC 20 44 0F B6 81 BC 05 00 00 48 8B DA 49 C1 E0", &mut missing), 0x140259B40, "GET_BOWL_FORM");
        assert_eq!(scan_unique(text, text_va, "PLAYER_FITNESS", "40 53 48 83 EC 30 44 8B 81 E0 02 00 00 48 8D 44 24 40 48 89 44 24 28 41 B9 0B 00 00 00 41 C1", &mut missing), 0x140292C60, "PLAYER_FITNESS");
        assert_eq!(scan_unique(text, text_va, "TROPHY_ADD", "48 89 5C 24 08 48 89 74 24 10 57 48 83 EC 20 8B 59 14 8B F2 48 8B F9 41 B8", &mut missing), 0x140012810, "TROPHY_ADD");
        assert_eq!(scan_unique(text, text_va, "PLAYER_DTOR", "48 89 4C 24 08 53 48 83 EC 20 48 8B D9 48 8D 05 ?? ?? ?? ?? 48 89 01 48 81 C1 20 43 00 00 E8", &mut missing), 0x14028E810, "PLAYER_DTOR");
        assert_eq!(scan_unique(text, text_va, "PLAYER_SET_KEEPER", "48 89 5C 24 08 57 48 83 EC 20 8B DA 48 8B F9 E8 ?? ?? ?? ?? 44 8B 87 04 03 00 00 48 8B CF", &mut missing), 0x140291CA0, "PLAYER_SET_KEEPER");
        assert_eq!(scan_unique(text, text_va, "PROFILE_REFRESH", "40 55 53 56 57 41 54 41 55 41 56 41 57 48 8D 6C 24 98 48 81 EC 68 01 00 00 48 8B 05 ?? ?? ?? ?? 48 33 C4 48 89 45 50 48 8B D9 48 8B B9 68 07 00 00", &mut missing), 0x140188B40, "PROFILE_REFRESH");
        assert_eq!(scan_unique(text, text_va, "PROFILE_STATS", "40 55 53 56 57 41 54 41 55 41 56 41 57 48 8D AC 24 28 FC FF FF 48 81 EC D8 04 00 00 0F 29 B4 24 C0 04 00", &mut missing), 0x140189840, "PROFILE_STATS");
        assert_eq!(scan_unique(text, text_va, "PROFILE_DTOR", "48 89 5C 24 10 48 89 74 24 18 48 89 4C 24 08 57 48 83 EC 20 48 8B D9 48 8D 05 ?? ?? ?? ?? 48 89 01 48 8B 89 10 08 00 00 33 FF 48 85", &mut missing), 0x1401821E0, "PROFILE_DTOR");
        assert_eq!(scan_unique(text, text_va, "PLAYER_EDITOR_REFRESH", "40 55 53 56 57 41 54 41 55 41 56 41 57 48 8D 6C 24 E1 48 81 EC D8 00 00 00 48 8B 05 ?? ?? ?? ?? 48 33 C4 48 89 45 07 48 8B F1 45 33 C0 48 8D 54", &mut missing), 0x140180B20, "PLAYER_EDITOR_REFRESH");
        assert_eq!(scan_unique(text, text_va, "PLAYER_RETIRE_0", "48 89 5C 24 08 57 48 83 EC 20 8B DA 48 8B F9 E8 ?? ?? ?? ?? 83 A7 1C 03 00 00 BF 48", &mut missing), 0x140295A40, "PLAYER_RETIRE_0");
        assert_eq!(scan_unique(text, text_va, "PLAYER_RETIRE_1", "48 89 5C 24 08 57 48 83 EC 20 8B DA 48 8B F9 E8 ?? ?? ?? ?? 81 A7 1C 03 00 00 7F FF FF FF 48 8B CF", &mut missing), 0x140295A90, "PLAYER_RETIRE_1");
        assert_eq!(scan_unique(text, text_va, "PLAYER_RETIRE_2", "48 89 5C 24 08 57 48 83 EC 20 8B DA 48 8B F9 E8 ?? ?? ?? ?? 81 A7 1C 03 00 00 FF FE FF FF 48 8B CF 83", &mut missing), 0x140295AE0, "PLAYER_RETIRE_2");
        assert_eq!(scan_unique(text, text_va, "PLAYER_RETIRE_3", "48 89 5C 24 08 57 48 83 EC 20 8B DA 48 8B F9 E8 ?? ?? ?? ?? 81 A7 1C 03 00 00 FF FD FF FF 48 8B CF 83", &mut missing), 0x140295B30, "PLAYER_RETIRE_3");
        assert_eq!(scan_unique(text, text_va, "PLAYER_RETIRE_4", "48 89 5C 24 08 57 48 83 EC 20 8B DA 48 8B F9 E8 ?? ?? ?? ?? 81 A7 1C 03 00 00 FF FB FF FF 48 8B CF 83", &mut missing), 0x140295B80, "PLAYER_RETIRE_4");
        assert_eq!(scan_unique(text, text_va, "PLAYER_RETIRE_5", "48 89 5C 24 08 57 48 83 EC 20 8B DA 48 8B F9 E8 ?? ?? ?? ?? 81 A7 1C 03 00 00 FF F7 FF FF 48 8B CF 83", &mut missing), 0x140295BD0, "PLAYER_RETIRE_5");
        assert_eq!(scan_unique(text, text_va, "DB_LOAD_ALL", "40 55 53 56 57 41 56 41 57 48 8D 6C 24 A8 48 81 EC 58 01 00", &mut missing), 0x140264E10, "DB_LOAD_ALL");
        assert_eq!(scan_unique(text, text_va, "TEAM_GET_BUDGET_REM", "48 89 5C 24 10 48 89 6C 24 18 57 41 56 41 57 48 83 EC 20 8B B9 B4 02 00 00 48", &mut missing), 0x1402D5380, "TEAM_GET_BUDGET_REM");
        assert_eq!(scan_unique(text, text_va, "TEAM_ADD_PLAYER", "48 89 5C 24 08 48 89 74 24 10 57 48 83 EC 20 48 63 59 30 0F B7 F2 48 8B F9", &mut missing), 0x1402BB070, "TEAM_ADD_PLAYER");
        assert_eq!(scan_unique(text, text_va, "TEAM_GET_COACH_OBJ", "48 89 5C 24 08 57 48 83 EC 20 48 8B D9 48 8B FA 48 8B 89 D8 02 00 00 4C 8B C7 48 81 C1 A0 01 00 00 0F B7 93 A0 02 00 00 48 C7 07", &mut missing), 0x1402BC260, "TEAM_GET_COACH_OBJ");
        assert_eq!(scan_unique(text, text_va, "TEAM_GET_FIELD_OBJ", "48 89 5C 24 08 57 48 83 EC 20 48 8B D9 48 8B FA 48 8B 89 D8 02 00 00 4C 8B C7 48 81 C1 A0 01 00 00 0F B7 93 A2 02 00 00 48 C7 07", &mut missing), 0x1402BC2D0, "TEAM_GET_FIELD_OBJ");
        assert_eq!(scan_unique(text, text_va, "TEAM_GET_PHYSIO_OBJ", "48 89 5C 24 08 57 48 83 EC 20 48 8B D9 48 8B FA 48 8B 89 D8 02 00 00 4C 8B C7 48 81 C1 A0 01 00 00 0F B7 93 A4 02 00 00 48 C7 07", &mut missing), 0x1402BC340, "TEAM_GET_PHYSIO_OBJ");
        assert_eq!(scan_unique(text, text_va, "COACH_SET_SESSIONS", "44 8B 41 10 85 D2 7F 09 41 83 E0 F0 44 89 41 10 C3 83 FA 0A", &mut missing), 0x14025E820, "COACH_SET_SESSIONS");
        assert_eq!(scan_unique(text, text_va, "COACH_ASSIGN_SESSION", "48 85 D2 0F 84 ?? ?? ?? ?? 48 89 5C 24 20 55 56 57 48 83 EC", &mut missing), 0x14025ED00, "COACH_ASSIGN_SESSION");
        assert_eq!(scan_unique(text, text_va, "TEAM_MAX_OVERSEAS_SQ", "40 53 48 83 EC 20 8B DA E8 ?? ?? ?? ?? 83 F8 16 77 7C 48 8D", &mut missing), 0x1402DB950, "TEAM_MAX_OVERSEAS_SQ");
        assert_eq!(scan_unique(text, text_va, "TEAM_MAX_OVERSEAS_XI", "48 83 EC 28 85 D2 74 27 E8 ?? ?? ?? ?? 83 F8 16 77 76 48 8D", &mut missing), 0x1402DBA50, "TEAM_MAX_OVERSEAS_XI");
        assert_eq!(scan_unique(text, text_va, "TEAM_MAX_OVERSEAS_T20", "48 83 EC 28 E8 ?? ?? ?? ?? 83 F8 16 77 29 48 8D 15", &mut missing), 0x1402DBB50, "TEAM_MAX_OVERSEAS_T20");
        assert_eq!(scan_unique(text, text_va, "PLAYER_MAX_WORTH", "48 8B C4 48 89 58 10 55 56 57 48 81 EC 90 00 00 00 0F 29 70", &mut missing), 0x1402F94B0, "PLAYER_MAX_WORTH");
        assert_eq!(scan_unique(text, text_va, "MATCH_DATA_SETUP", "48 89 5C 24 20 48 89 4C 24 08 55 56 57 41 54 41 55 41 56 41 57 48 8B EC 48 83 EC 60 0F", &mut missing), 0x140279210, "MATCH_DATA_SETUP");
        assert_eq!(scan_unique(text, text_va, "COND_INIT", "48 89 5C 24 10 44 89 44 24 18 48 89 4C 24 08 55 56 57 41 54 41 55 41 56 41 57 48 83 EC 30 4D 8B F9 41", &mut missing), 0x14033D580, "COND_INIT");
        assert_eq!(scan_unique(text, text_va, "COND_COPY", "48 89 5C 24 18 48 89 4C 24 08 56 57 41 56 48 83 EC 20 48 8B F2 48 8B F9 E8", &mut missing), 0x14033DD90, "COND_COPY");
        assert_eq!(scan_unique(text, text_va, "COND_DTOR", "48 89 5C 24 18 48 89 4C 24 08 55 56 57 48 83 EC 20 48 8B D9 48 8D 05 ?? ?? ?? ?? 48 89 01 33 ED 8B FD 39 69 18", &mut missing), 0x14033E0A0, "COND_DTOR");
        assert_eq!(scan_unique(text, text_va, "TOSS_SCREEN_FLIP", "48 89 5C 24 08 55 56 57 48 8B EC 48 83 EC 50 48 8B F9 C7 45 D0 00 00 00", &mut missing), 0x1401ADF10, "TOSS_SCREEN_FLIP");
        assert_eq!(scan_unique(text, text_va, "COIN_ANIM", "48 89 74 24 18 57 48 83 EC 50 80 B9 5C 0B 00 00 00 48 8B F9", &mut missing), 0x1400E9800, "COIN_ANIM");
        assert_eq!(scan_unique(text, text_va, "SET_INJURY_BAN", "48 89 5C 24 18 56 57 41 56 48 83 EC 20 48 63 F2 4C 8B F1 83 FE", &mut missing), 0x14033A950, "SET_INJURY_BAN");
        assert_eq!(scan_unique(text, text_va, "PLIST_CTOR", "48 89 5C 24 18 55 56 57 41 54 41 55 41 56 41 57 48 81 EC B0 00 00 00 48 8B 05 ?? ?? ?? ?? 48 33 C4 48 89 84 24 A0 00 00 00 44 88 4C 24 20 41 8B F8", &mut missing), 0x140191050, "PLIST_CTOR");
        assert_eq!(scan_unique(text, text_va, "PLIST_DTOR", "48 89 5C 24 18 48 89 74 24 20 48 89 4C 24 08 57 48 83 EC 20 48 8B D9 48 8D 05 ?? ?? ?? ?? 48 89 01 48 8B 89 E0 04 00 00 33 FF 48", &mut missing), 0x140191810, "PLIST_DTOR");
        assert_eq!(scan_unique(text, text_va, "PLIST_POPULATE", "40 55 53 56 57 41 54 41 55 41 56 41 57 48 8D 6C 24 F8 48 81 EC 08 01 00 00 48 8B 05 ?? ?? ?? ?? 48 33 C4 48 89 45 F0 48 8B D9 45 33 FF 44", &mut missing), 0x140191C90, "PLIST_POPULATE");
        assert_eq!(scan_unique(text, text_va, "PLIST_PLACEHOLDERS", "40 53 55 56 57 41 54 41 55 41 56 41 57 48 81 EC A8 00 00 00 48 8B 05 ?? ?? ?? ?? 48 33 C4 48 89 84 24 90 00 00 00 48 8B F9 BA 01 00 00", &mut missing), 0x140194000, "PLIST_PLACEHOLDERS");
        assert_eq!(scan_unique(text, text_va, "PLIST_ADD_ROW", "48 89 5C 24 18 55 56 57 41 54 41 55 41 56 41 57 48 8D 6C 24 B0 48 81 EC 50 01 00", &mut missing), 0x140194B50, "PLIST_ADD_ROW");
        assert_eq!(scan_unique(text, text_va, "STR_HASH", "40 55 41 54 48 8B EC 48 83 EC 28 8B 05 ?? ?? ?? ?? 4C 8B E1 F2 0F 10 05", &mut missing), 0x140385F80, "STR_HASH");
        assert_eq!(scan_unique(text, text_va, "PLAYER_AGE", "48 89 5C 24 08 48 89 74 24 10 57 48 81 EC A0 00 00 00 48 8B F9 48 8D 4C 24 70 E8", &mut missing), 0x14028DA60, "PLAYER_AGE");
        assert_eq!(scan_unique(text, text_va, "PLAYER_CUR_BAT", "48 89 5C 24 18 56 48 83 EC 20 F6 41 4C 08 48 8D B1 08 03 00", &mut missing), 0x140292190, "PLAYER_CUR_BAT");
        assert_eq!(scan_unique(text, text_va, "PLAYER_PEAK_BAT", "40 55 56 41 57 48 83 EC 40 4C 8B FA 41 8B E8 48 8D 54 24 70 48 8B F1 E8 ?? ?? ?? ?? 48 8B CE E8 ?? ?? ?? ?? 48 8B CE 3B C5 75 14 49 8B D7 E8 ?? ?? ?? ?? 49 8B C7 48 83 C4 40 41 5F 5E 5D C3 48 89 5C 24 60 48 89 7C 24 38 4C 89 74 24 30 E8 ?? ?? ?? ?? 48 8B CE 3B C5 7E 74 E8", &mut missing), 0x1402ED6D0, "PLAYER_PEAK_BAT");
        assert_eq!(scan_unique(text, text_va, "PLAYER_CUR_BOWL", "48 89 5C 24 08 48 89 7C 24 10 F6 41 4C 08 4C 8B C2 75 21 8B 81 30 43 00 00 3D 00 40", &mut missing), 0x140258E70, "PLAYER_CUR_BOWL");
        assert_eq!(scan_unique(text, text_va, "PLAYER_PEAK_BOWL", "40 55 56 41 57 48 83 EC 40 4C 8B FA 41 8B E8 48 8D 54 24 70 48 8B F1 E8 ?? ?? ?? ?? 48 8B CE E8 ?? ?? ?? ?? 48 8B CE 3B C5 75 14 49 8B D7 E8 ?? ?? ?? ?? 49 8B C7 48 83 C4 40 41 5F 5E 5D C3 48 89 5C 24 60 48 89 7C 24 38 4C 89 74 24 30 E8 ?? ?? ?? ?? 48 8B CE 3B C5 0F 8E ?? ?? ?? ?? E8", &mut missing), 0x1402F7740, "PLAYER_PEAK_BOWL");
        assert_eq!(scan_unique(text, text_va, "TEAM_COMP_ID", "40 53 48 83 EC 20 48 8B D9 0F B7 41 38 66 FF C8 66 83 F8 01", &mut missing), 0x140301E30, "TEAM_COMP_ID");
        assert_eq!(scan_unique(text, text_va, "PLAYER_IS_OVS_COMP", "48 89 5C 24 08 57 48 83 EC 20 F6 41 4C 08 8B FA 74 0B 8B 99", &mut missing), 0x140298630, "PLAYER_IS_OVS_COMP");
        assert_eq!(scan_unique(text, text_va, "PLAYER_ELIG_ID", "48 89 5C 24 08 48 89 74 24 10 57 48 83 EC 20 0F B7 79 48 48 8B D9 0F B7", &mut missing), 0x14028D290, "PLAYER_ELIG_ID");
        assert_eq!(scan_unique(text, text_va, "SIM_BOWL_DELIVERY", "48 89 5C 24 10 55 56 57 41 54 41 55 41 56 41 57 48 8B EC 48 83 EC 50 44 8B EA 48 8B D9 48", &mut missing), 0x1401DC6F0, "SIM_BOWL_DELIVERY");
        assert_eq!(scan_unique(text, text_va, "SIM_COMMIT_BALL", "48 89 5C 24 10 48 89 6C 24 18 56 57 41 54 41 56 41 57 48 83 EC 30 4C 8B E2 48 8B F1 8B", &mut missing), 0x1401E5C10, "SIM_COMMIT_BALL");
        assert_eq!(scan_unique(text, text_va, "SIM_CHECK_WICKET", "40 55 53 56 57 41 54 41 55 41 56 41 57 48 8D AC 24 58 FF FF FF 48 81 EC A8 01 00 00 4C 8B F1 48 8B 49 40", &mut missing), 0x1401E7210, "SIM_CHECK_WICKET");
        assert_eq!(scan_unique(text, text_va, "SET_PITCH_LINE", "40 53 57 48 83 EC 38 48 8B F9 85 D2 7F 16 C7 41 04 00 00 00", &mut missing), 0x14033C540, "SET_PITCH_LINE");
        assert_eq!(scan_unique(text, text_va, "SET_BALL_LEN", "40 53 48 83 EC 20 8B 02 41 B8 01 00 00 00 BA 09 00 00 00 48", &mut missing), 0x14033B2B0, "SET_BALL_LEN");
        assert_eq!(scan_unique(text, text_va, "DAY_BUCKETS_LEN", "40 55 57 41 56 48 83 EC 20 33 FF 33 ED 4C 8B F1 39 79 14 0F", &mut missing), 0x140224BC0, "DAY_BUCKETS_LEN");
        assert_eq!(scan_unique(text, text_va, "DAY_BUCKET_GET", "40 53 55 56 57 41 54 41 55 41 56 41 57 48 83 EC 28 33 F6 33 FF 44 8B FA 4C", &mut missing), 0x140224A40, "DAY_BUCKET_GET");
        assert_eq!(scan_unique(text, text_va, "UI_FIND_CTRL_NAME", "40 53 48 81 EC 90 00 00 00 48 8B 05 ?? ?? ?? ?? 48 33 C4 48 89 84 24", &mut missing), 0x1400C0310, "UI_FIND_CTRL_NAME");
        assert_eq!(scan_unique(text, text_va, "UI_FIND_CTRL_HASH", "89 54 24 10 48 83 EC 28 48 8B 05 ?? ?? ?? ?? 48 8B 88 68 03 00 00", &mut missing), 0x1400C03B0, "UI_FIND_CTRL_HASH");
        assert_eq!(scan_unique(text, text_va, "DISPATCH_ACTION", "40 53 55 56 57 48 83 EC 28 83 3A 00 49 8B F1 49 8B E8 48 8B", &mut missing), 0x1403D0370, "DISPATCH_ACTION");
        assert_eq!(scan_unique(text, text_va, "SHOW_OK_POPUP", "40 55 53 56 57 41 54 41 55 41 56 41 57 48 8D 6C 24 F9 48 81 EC D8 00 00 00 48 8B 05 ?? ?? ?? ?? 48 33 C4 48 89 45 EF 49 8B F1 49 8B D8 48 89 5D 87 4C 8B F2 48 89 54 24 50 4C 8B F9 4C 8B 6D 6F 4C 8B 65 77 80 7D 7F 00 74 58 33 D2 E8", &mut missing), 0x1400C0F40, "SHOW_OK_POPUP");
        assert_eq!(scan_unique(text, text_va, "SHOW_YESNO_POPUP", "40 55 53 56 57 41 54 41 55 41 56 41 57 48 8D 6C 24 F9 48 81 EC E8 00 00 00 48 8B 05", &mut missing), 0x1400C1690, "SHOW_YESNO_POPUP");
        assert_eq!(scan_unique(text, text_va, "AI_CONTRACTS", "48 89 5C 24 18 44 89 4C 24 20 55 56 57 41 54 41 55 41 56 41", &mut missing), 0x140263670, "AI_CONTRACTS");
        assert_eq!(scan_unique(text, text_va, "AI_CONTRACTS_ENG", "48 89 5C 24 18 48 89 6C 24 20 56 57 41 54 41 56 41 57 48 83 EC 30 4D 8B F1 45 8B F8 8B", &mut missing), 0x14025F810, "AI_CONTRACTS_ENG");
        assert_eq!(scan_unique(text, text_va, "AI_BID_ROUND", "44 89 4C 24 20 4C 89 44 24 18 89 54 24 10 48 89 4C 24 08 55 53 56 57 41 54 41", &mut missing), 0x14025FAA0, "AI_BID_ROUND");
        assert_eq!(scan_unique(text, text_va, "IS_HUMAN_TEAM", "40 53 55 56 57 48 83 EC 28 48 8B EA 48 8B F1 33 DB 0F 1F 40 00 66", &mut missing), 0x14024E080, "IS_HUMAN_TEAM");
        assert_eq!(scan_unique(text, text_va, "COACH_CHECK", "48 89 5C 24 08 57 48 83 EC 30 83 79 28 04 48 8B D9 74 53 8B", &mut missing), 0x14024BCB0, "COACH_CHECK");
        assert_eq!(scan_unique(text, text_va, "AI_COACH_TEAM", "48 89 54 24 10 55 53 56 57 41 54 41 55 41 56 41 57 48 8B EC 48 83 EC 58 8B 35 ?? ?? ?? ?? 45", &mut missing), 0x1402A11A0, "AI_COACH_TEAM");
        assert_eq!(scan_unique(text, text_va, "AI_SKIP_NEXT_MATCH", "40 56 48 83 EC 40 48 8B 91 F0 00 00 00 48 8B F1 48 85 D2 0F", &mut missing), 0x140249DA0, "AI_SKIP_NEXT_MATCH");
        assert_eq!(scan_unique(text, text_va, "IS_MATCH_TODAY", "48 89 5C 24 08 48 89 74 24 10 57 48 83 EC 20 48 8B F2 48 85 D2 74 3A 48 63 41", &mut missing), 0x140230CF0, "IS_MATCH_TODAY");
        assert_eq!(scan_unique(text, text_va, "TEAM_AI_SELECT_XI", "44 89 4C 24 20 44 89 44 24 18 48 89 54 24 10 55 53 56 57 41 54 41", &mut missing), 0x1402BD110, "TEAM_AI_SELECT_XI");
        assert_eq!(scan_unique(text, text_va, "MAKE_XI_MODE", "48 89 5C 24 08 57 48 83 EC 20 48 8B D9 BF 1E 00 00 00 83 FA 05 77 3A 48 63 C2 48 8D 0D ?? ?? ?? ?? 8B 94 81 18 61 34 00 48 03 D1", &mut missing), 0x140346080, "MAKE_XI_MODE");
        assert_eq!(scan_unique(text, text_va, "HOME_CONTINUE", "40 55 53 56 57 41 56 48 8B EC 48 83 EC 50 48 8B D9 48 8B 81 B0 01 00", &mut missing), 0x14013DDE0, "HOME_CONTINUE");
        assert_eq!(scan_unique(text, text_va, "HOME_CLOSE_NEW_SEASON", "40 53 48 83 EC 20 48 8B D9 C7 81 E4 00 00 00 00 00 00 00 48", &mut missing), 0x14013DC60, "HOME_CLOSE_NEW_SEASON");
        assert_eq!(scan_unique(text, text_va, "TEAM_SEL_SKIP_MATCH", "48 89 5C 24 10 56 57 41 56 48 83 EC 50 8B F2 4C 8B F1 E8", &mut missing), 0x1401A8300, "TEAM_SEL_SKIP_MATCH");
        assert_eq!(scan_unique(text, text_va, "MATCH_CONTINUE", "40 55 53 56 57 48 8B EC 48 83 EC 68 48 8B D9 48 8B 81 50 09", &mut missing), 0x1401582A0, "MATCH_CONTINUE");
        assert_eq!(scan_unique(text, text_va, "MATCH_SUMMARY_CONTINUE", "48 89 5C 24 08 57 48 83 EC 20 48 8B F9 48 8B 05 ?? ?? ?? ?? 48 85 C0 75 24 B9 18 07 00 00 E8", &mut missing), 0x140165100, "MATCH_SUMMARY_CONTINUE");
        assert_eq!(scan_unique(text, text_va, "TEST_SEL_AI_DONE", "48 89 5C 24 10 48 89 74 24 18 57 48 83 EC 30 48 8B F1 48 8B 05", &mut missing), 0x14017E0D0, "TEST_SEL_AI_DONE");
        assert_eq!(scan_unique(text, text_va, "TEST_SEL_CONTINUE", "40 55 53 56 57 41 54 41 55 41 56 41 57 48 8D 6C 24 E1 48 81 EC A8 00 00 00 48 8B D9 48 8B 89 A0 03 00", &mut missing), 0x14017D8D0, "TEST_SEL_CONTINUE");
        assert_eq!(scan_unique(text, text_va, "TRANSFERS_FINISH_RENEW", "40 53 56 41 56 48 83 EC 20 48 8B F1 C7 81 94 04 00 00 0A 00", &mut missing), 0x1401B1E20, "TRANSFERS_FINISH_RENEW");
        assert_eq!(scan_unique(text, text_va, "TRANSFERS_ADVANCE", "40 53 48 83 EC 50 48 8B D9 48 8B 81 A8 04 00 00 83 B9 80 04", &mut missing), 0x1401B40D0, "TRANSFERS_ADVANCE");
        assert_eq!(scan_unique(text, text_va, "COACH_PHYSIO_CONTINUE", "40 53 48 83 EC 20 48 8B D9 E8 ?? ?? ?? ?? 84 C0 75 7E 48 8B 05", &mut missing), 0x1400E7050, "COACH_PHYSIO_CONTINUE");
        assert_eq!(scan_unique(text, text_va, "SEASON_END_CONTINUE", "40 53 48 83 EC 20 48 8B D9 E8 ?? ?? ?? ?? 84 C0 0F 85 ?? ?? ?? ?? 48 8B 05 ?? ?? ?? ?? 48 85 C0 75 24 B9 18 07 00 00 E8 ?? ?? ?? ?? 48 89 44 24 38 48 85 C0 74 09 48 8B C8 E8 ?? ?? ?? ?? 90 48 89 05 ?? ?? ?? ?? 48 8B 88 88 06 00 00 E8 ?? ?? ?? ?? 85 C0 7E 3E 48 8B 05", &mut missing), 0x1401A24D0, "SEASON_END_CONTINUE");
        assert!(missing.is_empty(), "missing: {:?}", missing);
    }
}
