//! Modern Material Design 3 In-Game Studio UI for Cricket Captain 2026.

use crate::gl_ui::{theme, FontStyle, GlCanvas};
use crate::logger;
use crate::player::{self, TeamKind};
use crate::sim;
use crate::{
    apply_auto_training, assign_player_training, collect_all_my_squad_ptrs,
    ensure_unlimited_training_sessions, evaluate_scout_list, get_all_db_teams,
    get_domestic_db_prospects, get_my_teams, get_my_teams_info, get_opponent_team, get_screen_scout_lists,
    get_squad_training_plans, get_staff_session_limits, get_team_players_raw,
    load_custom_players_to_drawer, load_team_squad_players, max_team_staff_sessions,
    pick_best_balanced_squad, run_nuanced_training_session, search_all_db_players,
    set_player_keeper, unretire_all_formats, MOD_ALWAYS_WIN_TOSS, MOD_AUTO_TRAINING,
    MOD_AUTO_TRAIN_FIT_FIRST, MOD_FORCE_SUNNY, MOD_IGNORE_WORTH_CAP, MOD_LOGGER_ENABLED,
    MOD_LOGGER_MY_ONLY, MOD_NEVER_RETIRE, MOD_NO_EXTRAS_MY_BOWL, MOD_NO_INJURIES,
    MOD_SCORING_MODE, MOD_TRAINING_STYLE, MOD_UNLIMITED_BUDGET, MOD_UNLIMITED_OVERSEAS,
    MOD_UNLIMITED_TRAINING, TRAMP_GET_BUDGET_REM,
};
use std::sync::atomic::Ordering;
use std::sync::Mutex;

#[derive(Copy, Clone, PartialEq, Eq)]
pub enum PlayerScope {
    MyTeam,
    Opponent,
    AllDb,
}

#[derive(Copy, Clone, PartialEq, Eq)]
pub enum SelectionMode {
    International,
    Ipl,
}

#[derive(Copy, Clone, PartialEq, Eq)]
pub enum Tab {
    StatsForm,
    AgeRoles,
    MatchOdds,
    ScoutInvest,
    Training,
    ClubRules,
    MatchPitch,
    AiSim,
    BulkAll,
    Logger,
}

impl Tab {
    fn title(self) -> &'static str {
        match self {
            Tab::StatsForm => "Player Attributes & Form",
            Tab::AgeRoles => "Coaching, Age & Roles",
            Tab::MatchOdds => "Match Dismissal & Wicket Odds",
            Tab::ScoutInvest => "Selection & Squad Scout (Intl / IPL)",
            Tab::Training => "Auto & Unlimited Squad Training",
            Tab::ClubRules => "Board Finances & Squad Rules",
            Tab::MatchPitch => "Match Weather, Pitch & Boundaries",
            Tab::AiSim => "Multi-Year Future AI Holiday Simulator",
            Tab::BulkAll => "Bulk Squad Overhaul Actions",
            Tab::Logger => "Multi-Year Scorecards & Trophy Logger",
        }
    }
}

pub struct UiState {
    pub menu_open: bool,
    pub tab: Tab,
    pub mouse_x: f32,
    pub mouse_y: f32,
    pub mouse_down: bool,
    pub mouse_clicked: bool,
    pub scroll_delta: i32,
    pub active_slider: u32,
    pub dragging_menu: bool,
    pub drag_off_x: f32,
    pub drag_off_y: f32,
    pub user_pos: Option<(f32, f32)>,
    pub profile_show_all: bool,
    pub scope: PlayerScope,
    pub search: String,
    pub last_db_query: String,
    pub search_focused: bool,
    pub selected_player: usize,
    pub selected_team: usize,
    pub list_scroll: usize,
    pub scout_mode: SelectionMode,
    pub scout_mode_locked: bool,
    pub intl_format: u8,
    pub scout_src: u8,
    pub scout_tbl_idx: usize,
    pub last_screen_seq: u64,
    pub scout_filter: u8,
    pub scout_sort: u8,
    pub scout_scroll: usize,
    pub scout_selected: usize,
    pub scout_best_n: usize,
    pub scout_best_picks: Vec<usize>,
    pub scout_best_summary: String,
    pub scout_team_idx: usize,
    pub scout_compare_ptr: usize,
    pub sim_years: i32,
    pub train_scroll: usize,
    pub logger_scroll: usize,
    pub status_msg: String,
}

impl UiState {
    pub const fn new() -> Self {
        Self {
            menu_open: false,
            tab: Tab::StatsForm,
            mouse_x: 0.0,
            mouse_y: 0.0,
            mouse_down: false,
            mouse_clicked: false,
            scroll_delta: 0,
            active_slider: 0,
            dragging_menu: false,
            drag_off_x: 0.0,
            drag_off_y: 0.0,
            user_pos: None,
            profile_show_all: false,
            scope: PlayerScope::MyTeam,
            search: String::new(),
            last_db_query: String::new(),
            search_focused: false,
            selected_player: 0,
            selected_team: 0,
            list_scroll: 0,
            scout_mode: SelectionMode::International,
            scout_mode_locked: false,
            intl_format: 0,
            scout_src: 0,
            scout_tbl_idx: 0,
            last_screen_seq: 0,
            scout_filter: 0,
            scout_sort: 0,
            scout_scroll: 0,
            scout_selected: 0,
            scout_best_n: 0,
            scout_best_picks: Vec::new(),
            scout_best_summary: String::new(),
            scout_team_idx: 0,
            scout_compare_ptr: 0,
            sim_years: 2,
            train_scroll: 0,
            logger_scroll: 0,
            status_msg: String::new(),
        }
    }
}

pub static UI: Mutex<UiState> = Mutex::new(UiState::new());
static MENU_RECT: Mutex<(f32, f32, f32, f32)> = Mutex::new((40.0, 20.0, 1120.0, 680.0));
static HUD_RECT: Mutex<(f32, f32, f32, f32)> = Mutex::new((320.0, 10.0, 580.0, 44.0));

pub fn point_in_sim_hud(x: f32, y: f32) -> bool {
    let (hx, hy, hw, hh) = *HUD_RECT.lock().unwrap();
    x >= hx && x <= hx + hw && y >= hy && y <= hy + hh
}

pub fn point_in_menu(x: f32, y: f32) -> bool {
    let (mx, my, mw, mh) = *MENU_RECT.lock().unwrap();
    x >= mx && x <= mx + mw && y >= my && y <= my + mh
}

fn compute_menu_rect(ui: &mut UiState, win_w: f32, win_h: f32) -> (f32, f32, f32, f32) {
    let mw = (win_w * 0.92).clamp(1040.0, 1380.0).min((win_w - 16.0).max(640.0));
    let mh = (win_h * 0.90).clamp(620.0, 820.0).min((win_h - 16.0).max(480.0));
    let (mx, my) = match ui.user_pos {
        Some((px, py)) => (
            px.clamp(6.0, (win_w - mw - 6.0).max(6.0)),
            py.clamp(6.0, (win_h - mh - 6.0).max(6.0)),
        ),
        None => (((win_w - mw) * 0.5).max(6.0), ((win_h - mh) * 0.5).max(6.0)),
    };
    *MENU_RECT.lock().unwrap() = (mx, my, mw, mh);
    (mx, my, mw, mh)
}

fn initials_of(name: &str) -> String {
    let mut parts = name.split_whitespace();
    let mut out = String::new();
    if let Some(a) = parts.next() {
        if let Some(ch) = a.chars().next() {
            out.push(ch.to_ascii_uppercase());
        }
        if let Some(b) = parts.next() {
            if let Some(ch) = b.chars().next() {
                out.push(ch.to_ascii_uppercase());
            }
        } else if let Some(ch) = a.chars().nth(1) {
            out.push(ch.to_ascii_uppercase());
        }
    }
    if out.is_empty() {
        out.push_str("PL");
    }
    out
}

pub unsafe fn draw_mod_overlay(win_w: f32, win_h: f32) {
    let mut ui = UI.lock().unwrap();
    if !ui.menu_open {
        return;
    }

    let clicked = ui.mouse_clicked;
    ui.mouse_clicked = false;
    let scroll = ui.scroll_delta;
    ui.scroll_delta = 0;

    let Some(c) = GlCanvas::begin(win_w, win_h, ui.mouse_x, ui.mouse_y, clicked, ui.mouse_down) else {
        return;
    };

    let (mut mx, mut my, mw, mh) = compute_menu_rect(&mut ui, win_w, win_h);

    // Subtle Material backdrop scrim + floating container shadow
    c.rect(0.0, 0.0, win_w, win_h, theme::SCRIM);
    c.elevation_shadow(mx, my, mw, mh, 16.0);
    c.rounded_rect(mx, my, mw, mh, 16.0, theme::SURFACE);

    // Adaptive Layout A: Middle Player Drawer ONLY appears on Player editing tabs!
    let show_drawer = matches!(ui.tab, Tab::StatsForm | Tab::AgeRoles | Tab::MatchOdds);
    let rail_w = 182.0;
    let drawer_w = if show_drawer { 256.0 } else { 0.0 };
    let wx = mx + rail_w + 14.0 + if show_drawer { drawer_w + 12.0 } else { 0.0 };
    let wy = my + 12.0;
    let ww = mw - (wx - mx) - 12.0;
    let close_x = wx + ww - 98.0;

    if clicked && c.hovered(wx, wy, (close_x - wx - 8.0).max(40.0), 50.0) {
        ui.dragging_menu = true;
        ui.drag_off_x = ui.mouse_x - mx;
        ui.drag_off_y = ui.mouse_y - my;
    }
    if !ui.mouse_down {
        ui.dragging_menu = false;
    } else if ui.dragging_menu {
        let nx = (ui.mouse_x - ui.drag_off_x).clamp(6.0, (win_w - mw - 6.0).max(6.0));
        let ny = (ui.mouse_y - ui.drag_off_y).clamp(6.0, (win_h - mh - 6.0).max(6.0));
        ui.user_pos = Some((nx, ny));
        mx = nx;
        my = ny;
        *MENU_RECT.lock().unwrap() = (mx, my, mw, mh);
    }

    // Recompute pane coordinates after possible drag
    let wx = mx + rail_w + 14.0 + if show_drawer { drawer_w + 12.0 } else { 0.0 };
    let wy = my + 12.0;
    let ww = mw - (wx - mx) - 12.0;

    // ------------------------------------------------------------------
    // 1. LEFT GROUPED NAVIGATION SIDEBAR (Obsidian Telemetry Pro)
    // ------------------------------------------------------------------
    c.rounded_rect(mx, my, rail_w, mh, 14.0, theme::SURFACE_RAIL);
    c.rect(mx + rail_w - 14.0, my, 14.0, mh, theme::SURFACE_RAIL);
    c.rect(mx + rail_w, my + 1.0, 1.0, mh - 2.0, theme::OUTLINE_SUBTLE);
    c.rounded_outline(mx, my, mw, mh, 14.0, 1.0, theme::OUTLINE);

    // Brand Identity Card
    let bx = mx + 12.0;
    let by = my + 14.0;
    let bw = rail_w - 24.0;
    c.rounded_rect(bx, by, bw, 52.0, 10.0, theme::SURFACE_CARD);
    c.rounded_outline(bx, by, bw, 52.0, 10.0, 1.0, theme::OUTLINE_SUBTLE);
    c.circle(bx + 22.0, by + 26.0, 13.5, theme::PRIMARY);
    c.text_centered(bx + 8.5, by + 12.5, 27.0, 27.0, FontStyle::Label, "CC", theme::ON_PRIMARY);
    c.text(bx + 42.0, by + 10.0, FontStyle::Subtitle, "CC26 STUDIO", theme::TEXT_PRIMARY);
    c.text(bx + 42.0, by + 29.0, FontStyle::Caption, "Telemetry Pro • v1.2", theme::PRIMARY);

    let groups: [(&str, &[(Tab, &str, &str, usize)]); 4] = [
        ("PLAYERS", &[
            (Tab::StatsForm, "Stats & Form", "Attributes", 0),
            (Tab::AgeRoles, "Age & Roles", "Coach & DOB", 1),
            (Tab::MatchOdds, "Out & Wkt %", "Dismissal Odds", 2),
        ]),
        ("SQUAD", &[
            (Tab::ScoutInvest, "Scout & Editor", "Teams & Bench", 6),
            (Tab::Training, "Training", "Auto & Limits", 7),
            (Tab::BulkAll, "Bulk Overhaul", "Squad Presets", 5),
        ]),
        ("WORLD", &[
            (Tab::ClubRules, "Club & Rules", "Board & Caps", 3),
            (Tab::MatchPitch, "Match & Pitch", "Live HUD", 4),
            (Tab::AiSim, "AI Simulator", "Future Years", 4),
        ]),
        ("DATA", &[
            (Tab::Logger, "Career Logger", "Stories & CSV", 8),
        ]),
    ];

    let mut ny = by + 62.0;
    for (g_lbl, items) in &groups {
        c.draw_section_header(bx + 2.0, ny, bw - 4.0, g_lbl);
        ny += 17.0;
        for &(tab, lbl, sub, icon) in *items {
            if c.md_nav_item(bx, ny, bw, 34.0, lbl, sub, ui.tab == tab, icon) {
                ui.tab = tab;
            }
            ny += 36.0;
        }
        ny += 5.0;
    }

    // Bottom Rail Hide Button
    if c.md_button(bx, my + mh - 46.0, bw, 32.0, "Hide Menu  [F2]", false, FontStyle::Label) {
        ui.menu_open = false;
        ui.search_focused = false;
        return;
    }

    // ------------------------------------------------------------------
    // 2. MIDDLE PLAYER DRAWER (Only visible on Player tabs!)
    // ------------------------------------------------------------------
    let dx = mx + rail_w + 14.0;
    let dy = my + 12.0;
    let dh = mh - 24.0;
    if show_drawer {
        c.md_card(dx, dy, drawer_w, dh);
    }

    let my_teams = get_my_teams();
    let my_teams_info = get_my_teams_info();
    if !my_teams.is_empty() && !my_teams.contains(&ui.selected_team) {
        ui.selected_team = my_teams[0];
        if !ui.scout_mode_locked {
            if let Some(info) = my_teams_info.iter().find(|t| t.ptr == ui.selected_team) {
                ui.scout_mode = match info.kind {
                    TeamKind::Ipl | TeamKind::FranchiseT20 => SelectionMode::Ipl,
                    _ => SelectionMode::International,
                };
            }
        }
    } else if my_teams.is_empty() {
        ui.selected_team = 0;
    }

    let (prof_p, players_empty) =
        player::with_registry(|reg| (reg.active_profile_player, reg.players.is_empty()));
    if prof_p == 0 && players_empty && ui.selected_team != 0 {
        let _ = load_team_squad_players(ui.selected_team);
    }

    let profile_mode = prof_p > 0x10000 && !ui.profile_show_all;
    let sb_y = dy + 69.0;
    if show_drawer {
    if profile_mode {
        c.rounded_rect(dx + 10.0, dy + 10.0, 128.0, 26.0, 13.0, theme::TERTIARY_CONTAINER);
        c.text_centered(
            dx + 10.0,
            dy + 10.0,
            128.0,
            26.0,
            FontStyle::Label,
            "OPEN PROFILE",
            theme::ON_TERTIARY_CONTAINER,
        );
    } else {
        let scope_title = match ui.scope {
            PlayerScope::MyTeam => "My Team Squad",
            PlayerScope::Opponent => "Opponent Squad",
            PlayerScope::AllDb => "All DB Players",
        };
        c.text(dx + 12.0, dy + 13.0, FontStyle::Subtitle, scope_title, theme::TEXT_PRIMARY);
    }

    if prof_p > 0x10000 {
        if c.md_pill(
            dx + drawer_w - 86.0,
            dy + 11.0,
            76.0,
            24.0,
            if ui.profile_show_all { "PROFILE" } else { "SHOW TEAM" },
            !ui.profile_show_all,
            theme::SECONDARY_CONTAINER,
            theme::ON_SECONDARY_CONTAINER,
        ) {
            ui.profile_show_all = !ui.profile_show_all;
            ui.list_scroll = 0;
        }
    }

    // Scope Selector Pills (MY TEAM | OPPONENT | ALL DB)
    let sc_y = dy + 41.0;
    let sc_w = (drawer_w - 28.0) / 3.0;
    if c.md_pill(dx + 10.0, sc_y, sc_w, 22.0, "MY TEAM", ui.scope == PlayerScope::MyTeam && !profile_mode, theme::PRIMARY_CONTAINER, theme::ON_PRIMARY_CONTAINER) {
        ui.scope = PlayerScope::MyTeam;
        ui.profile_show_all = true;
        ui.list_scroll = 0;
        if ui.selected_team != 0 {
            let n = load_team_squad_players(ui.selected_team);
            ui.status_msg = format!("Loaded {} players from your squad", n);
        }
    }
    if c.md_pill(dx + 14.0 + sc_w, sc_y, sc_w, 22.0, "OPPONENT", ui.scope == PlayerScope::Opponent && !profile_mode, theme::SECONDARY_CONTAINER, theme::ON_SECONDARY_CONTAINER) {
        ui.scope = PlayerScope::Opponent;
        ui.profile_show_all = true;
        ui.list_scroll = 0;
        let opp = get_opponent_team();
        if opp != 0 {
            let n = load_team_squad_players(opp);
            ui.status_msg = format!("Loaded {} opponent players!", n);
        } else {
            ui.status_msg = "Start/enter a match first to detect opponent squad".into();
        }
    }
    if c.md_pill(dx + 18.0 + sc_w * 2.0, sc_y, sc_w, 22.0, "ALL DB", ui.scope == PlayerScope::AllDb && !profile_mode, theme::TERTIARY_CONTAINER, theme::ON_TERTIARY_CONTAINER) {
        ui.scope = PlayerScope::AllDb;
        ui.profile_show_all = true;
        ui.list_scroll = 0;
        ui.last_db_query = ui.search.clone();
        let n = search_all_db_players(&ui.search, 60);
        ui.status_msg = format!("Loaded {} players from world database", n);
    }

    if !profile_mode && ui.scope == PlayerScope::AllDb && ui.search != ui.last_db_query {
        ui.last_db_query = ui.search.clone();
        let _ = search_all_db_players(&ui.search, 60);
        ui.list_scroll = 0;
    }

    // Material Search Pill
    let sb_x = dx + 10.0;
    let sb_w = drawer_w - 20.0;
    let sb_h = 34.0;
    let sb_hov = c.hovered(sb_x, sb_y, sb_w, sb_h);
    let clr_hov = !ui.search.is_empty() && c.hovered(sb_x + sb_w - 28.0, sb_y + 4.0, 24.0, 26.0);
    if clicked {
        if clr_hov {
            ui.search.clear();
            ui.list_scroll = 0;
            ui.search_focused = true;
        } else {
            ui.search_focused = sb_hov;
        }
    }
    c.rounded_rect(sb_x, sb_y, sb_w, sb_h, 17.0, theme::SURFACE_CONTAINER);
    c.rounded_outline(
        sb_x,
        sb_y,
        sb_w,
        sb_h,
        17.0,
        1.0,
        if ui.search_focused { theme::PRIMARY } else { theme::OUTLINE_SUBTLE },
    );
    // Magnifying glass vector icon
    c.circle(sb_x + 16.0, sb_y + 15.5, 4.5, theme::TEXT_SECONDARY);
    c.circle(sb_x + 16.0, sb_y + 15.5, 2.5, theme::SURFACE_CONTAINER);
    c.draw_line(sb_x + 19.0, sb_y + 18.5, sb_x + 23.0, sb_y + 22.5, 1.8, theme::TEXT_SECONDARY);

    let search_txt = if ui.search.is_empty() && !ui.search_focused {
        if ui.scope == PlayerScope::AllDb { "Search ALL DB players..." } else { "Search squad player..." }
    } else if ui.search.is_empty() && ui.search_focused {
        "Type name..."
    } else {
        ui.search.as_str()
    };
    let search_col = if ui.search.is_empty() {
        theme::TEXT_MUTED
    } else {
        theme::TEXT_PRIMARY
    };
    let clipped_search = c.ellipsize(FontStyle::Body, search_txt, sb_w - 58.0);
    c.text(sb_x + 30.0, sb_y + 9.0, FontStyle::Body, &clipped_search, search_col);
    if !ui.search.is_empty() {
        c.text_centered(
            sb_x + sb_w - 26.0,
            sb_y + 5.0,
            20.0,
            24.0,
            FontStyle::Label,
            "x",
            theme::TEXT_SECONDARY,
        );
    }
    } // end show_drawer (header + search)

    // Collect & filter players
    let q = ui.search.to_lowercase();
    let (mut list, last_p, total_seen, match_ptr, cond_ptr) = player::with_registry(|reg| {
        let mut items: Vec<_> = if profile_mode {
            reg.players.values().filter(|p| p.ptr == prof_p).cloned().collect()
        } else {
            reg.players
                .values()
                .filter(|p| q.is_empty() || p.name.to_lowercase().contains(&q))
                .cloned()
                .collect()
        };
        items.sort_by(|a, b| a.name.cmp(&b.name));
        (
            items,
            reg.last_active_player,
            reg.players.len(),
            reg.active_match,
            reg.active_conditions,
        )
    });

    if profile_mode {
        ui.selected_player = prof_p;
    } else if (ui.selected_player == 0
        || !player::with_registry(|r| r.players.contains_key(&ui.selected_player)))
        && last_p != 0
    {
        ui.selected_player = last_p;
    }

    let work_scroll = if !show_drawer && c.hovered(wx, my, ww, mh) {
        scroll
    } else {
        0
    };
    let drawer_scroll = if show_drawer && !c.hovered(wx, my, ww, mh) {
        scroll
    } else if show_drawer {
        scroll
    } else {
        0
    };
    if show_drawer {
    // Column Header
    let hdr_y = sb_y + 40.0;
    c.text(dx + 14.0, hdr_y, FontStyle::Caption, &format!("PLAYER ({})", list.len()), theme::TEXT_MUTED);
    c.text(dx + drawer_w - 110.0, hdr_y, FontStyle::Caption, "OUT%", theme::SECONDARY);
    c.text(dx + drawer_w - 57.0, hdr_y, FontStyle::Caption, "WKT%", theme::TERTIARY);

    let list_y = hdr_y + 18.0;
    let footer_reserve = if !profile_mode && (ui.selected_team != 0 || ui.scope != PlayerScope::MyTeam) { 48.0 } else { 12.0 };
    let avail_h = (dy + dh - footer_reserve - list_y).max(80.0);
    let row_pitch = 38.0;
    let max_rows = (avail_h / row_pitch).floor().max(1.0) as usize;
    if drawer_scroll > 0 && ui.list_scroll > 0 {
        ui.list_scroll = ui.list_scroll.saturating_sub(drawer_scroll as usize);
    } else if drawer_scroll < 0 && ui.list_scroll + max_rows < list.len() {
        ui.list_scroll = (ui.list_scroll + (-drawer_scroll) as usize).min(list.len().saturating_sub(max_rows));
    }
    if ui.list_scroll > list.len().saturating_sub(max_rows) {
        ui.list_scroll = list.len().saturating_sub(max_rows);
    }

    if list.is_empty() {
        c.rounded_rect(dx + 12.0, list_y + 8.0, drawer_w - 24.0, 96.0, 10.0, theme::SURFACE_CONTAINER);
        c.text(dx + 24.0, list_y + 22.0, FontStyle::Subtitle, "No squad players loaded", theme::TERTIARY);
        c.text(dx + 24.0, list_y + 46.0, FontStyle::Caption, "Load a career save in-game,", theme::TEXT_SECONDARY);
        c.text(dx + 24.0, list_y + 64.0, FontStyle::Caption, "then click Reload My Team below.", theme::TEXT_SECONDARY);
    } else {
        let total = list.len();
        let end = (ui.list_scroll + max_rows).min(total);
        let row_w = drawer_w - 22.0;

        for (idx, p) in list.drain(ui.list_scroll..end).enumerate() {
            let ry = list_y + (idx as f32) * row_pitch;
            let row_h = 34.0;
            let rx = dx + 10.0;
            let active = p.ptr == ui.selected_player;
            let name_area_w = row_w - 106.0;
            let row_hov = c.hovered(rx, ry, name_area_w, row_h);

            let card_bg = if active {
                theme::PRIMARY_CONTAINER
            } else if row_hov && ui.mouse_down {
                theme::SURFACE_PRESSED
            } else if row_hov {
                theme::SURFACE_HIGH
            } else {
                theme::SURFACE_CONTAINER
            };
            c.rounded_rect(rx, ry, row_w, row_h, 9.0, card_bg);
            if active {
                c.rounded_outline(
                    rx,
                    ry,
                    row_w,
                    row_h,
                    9.0,
                    1.0,
                    [theme::PRIMARY[0], theme::PRIMARY[1], theme::PRIMARY[2], 140],
                );
            }

            // Circular initials badge
            let ini = initials_of(&p.name);
            c.circle(
                rx + 17.0,
                ry + row_h * 0.5,
                11.0,
                if active { theme::PRIMARY } else { theme::SURFACE_HIGH },
            );
            c.text_centered(
                rx + 6.0,
                ry + row_h * 0.5 - 11.0,
                22.0,
                22.0,
                FontStyle::Caption,
                &ini,
                if active { theme::ON_PRIMARY } else { theme::TEXT_SECONDARY },
            );

            let disp = c.ellipsize(FontStyle::Body, &p.name, name_area_w - 34.0);
            c.text(
                rx + 33.0,
                ry + 9.0,
                FontStyle::Body,
                &disp,
                if active { theme::ON_PRIMARY_CONTAINER } else { theme::TEXT_PRIMARY },
            );

            if row_hov && clicked {
                ui.selected_player = p.ptr;
                ui.status_msg = format!("Selected {}", p.name);
            }

            // Compact OUT% chip
            let out_lbl = match p.bat_out_pct {
                None => "--".to_string(),
                Some(v) => format!("{}%", v),
            };
            if c.md_pill(
                rx + row_w - 102.0,
                ry + 6.0,
                47.0,
                22.0,
                &out_lbl,
                p.bat_out_pct.is_some(),
                theme::SECONDARY_CONTAINER,
                theme::ON_SECONDARY_CONTAINER,
            ) {
                let next = if p.bat_out_pct.is_some() { None } else { Some(0) };
                player::set_bat_out_pct(p.ptr, next);
                ui.status_msg = match next {
                    Some(v) => format!("{} Bat Out chance set to {}% (Never Out)", p.name, v),
                    None => format!("{} Bat Out chance reset to Normal", p.name),
                };
            }

            // Compact WKT% chip
            let wkt_lbl = match p.bowl_wkt_pct {
                None => "--".to_string(),
                Some(v) => format!("{}%", v),
            };
            if c.md_pill(
                rx + row_w - 51.0,
                ry + 6.0,
                47.0,
                22.0,
                &wkt_lbl,
                p.bowl_wkt_pct.is_some(),
                theme::TERTIARY_CONTAINER,
                theme::ON_TERTIARY_CONTAINER,
            ) {
                let next = if p.bowl_wkt_pct.is_some() { None } else { Some(100) };
                player::set_bowl_wkt_pct(p.ptr, next);
                ui.status_msg = match next {
                    Some(v) => format!("{} Bowl Wicket chance set to {}%", p.name, v),
                    None => format!("{} Bowl Wicket chance reset to Normal", p.name),
                };
            }
        }

        // Subtle Material Scrollbar thumb
        if total > max_rows {
            let track_h = (max_rows as f32) * row_pitch - 4.0;
            let sb_tx = dx + drawer_w - 8.0;
            c.rounded_rect(sb_tx, list_y, 4.0, track_h, 2.0, [44, 52, 70, 140]);
            let thumb_h = ((max_rows as f32 / total as f32) * track_h).max(24.0);
            let max_scroll = (total - max_rows).max(1) as f32;
            let thumb_y = list_y + (ui.list_scroll as f32 / max_scroll) * (track_h - thumb_h);
            c.rounded_rect(sb_tx, thumb_y, 4.0, thumb_h, 2.0, theme::PRIMARY);
        }
    }

    if !profile_mode && (ui.selected_team != 0 || ui.scope != PlayerScope::MyTeam) {
        let reload_lbl = match ui.scope {
            PlayerScope::MyTeam => "Reload My Team Squad",
            PlayerScope::Opponent => "Reload Opponent Squad",
            PlayerScope::AllDb => "Refresh World DB (60)",
        };
        if c.md_button(
            dx + 10.0,
            dy + dh - 44.0,
            drawer_w - 20.0,
            34.0,
            reload_lbl,
            true,
            FontStyle::Label,
        ) {
            ui.list_scroll = 0;
            match ui.scope {
                PlayerScope::MyTeam if ui.selected_team != 0 => {
                    let loaded = load_team_squad_players(ui.selected_team);
                    ui.status_msg = format!("Loaded {} players from your squad!", loaded);
                }
                PlayerScope::Opponent => {
                    let opp = get_opponent_team();
                    if opp != 0 {
                        let loaded = load_team_squad_players(opp);
                        ui.status_msg = format!("Loaded {} opponent players!", loaded);
                    } else {
                        ui.status_msg = "Start/enter a match to reload opponent squad".into();
                    }
                }
                PlayerScope::AllDb => {
                    ui.last_db_query = ui.search.clone();
                    let loaded = search_all_db_players(&ui.search, 60);
                    ui.status_msg = format!("Refreshed {} players from world DB", loaded);
                }
                _ => {}
            }
        }
    }
    } // end show_drawer (list + footer)

    // ------------------------------------------------------------------
    // 3. TOP APP BAR & WORKSPACE CONTAINER
    // ------------------------------------------------------------------
    c.rounded_rect(wx, wy, ww, 52.0, 12.0, theme::SURFACE_HEADER);
    c.rounded_outline(wx, wy, ww, 52.0, 12.0, 1.0, theme::OUTLINE_SUBTLE);
    let hdr_title = c.ellipsize(FontStyle::Title, ui.tab.title(), (ww - 360.0).max(160.0));
    c.text(wx + 16.0, wy + 15.0, FontStyle::Title, &hdr_title, theme::TEXT_PRIMARY);

    let active_info = my_teams_info.iter().find(|t| t.ptr == ui.selected_team);
    let close_x = wx + ww - 98.0;
    let intl_team = my_teams_info.iter().find(|t| t.kind == TeamKind::International);
    let ipl_team = my_teams_info
        .iter()
        .find(|t| t.kind == TeamKind::Ipl || t.kind == TeamKind::FranchiseT20);

    // Quick INTL vs IPL mode/team pills in Top App Bar
    let mut rx = close_x - 8.0;
    let pill_w_ipl = 54.0;
    let pill_w_intl = 58.0;
    if ww >= 540.0 {
        rx -= pill_w_ipl;
        let ipl_active = ui.scout_mode == SelectionMode::Ipl;
        if c.md_pill(
            rx,
            wy + 13.0,
            pill_w_ipl,
            26.0,
            "IPL",
            ipl_active,
            theme::TERTIARY_CONTAINER,
            theme::ON_TERTIARY_CONTAINER,
        ) {
            ui.scout_mode = SelectionMode::Ipl;
            ui.scout_mode_locked = true;
            ui.scout_filter = 0;
            ui.scout_scroll = 0;
            if let Some(it) = ipl_team {
                ui.selected_team = it.ptr;
                if ui.scope == PlayerScope::MyTeam {
                    let _ = load_team_squad_players(it.ptr);
                }
            }
            ui.status_msg = "Switched to IPL / Franchise Selection Menu".into();
        }
        rx -= pill_w_intl + 5.0;
        let intl_active = ui.scout_mode == SelectionMode::International;
        if c.md_pill(
            rx,
            wy + 13.0,
            pill_w_intl,
            26.0,
            "INTL",
            intl_active,
            theme::SECONDARY_CONTAINER,
            theme::ON_SECONDARY_CONTAINER,
        ) {
            ui.scout_mode = SelectionMode::International;
            ui.scout_mode_locked = true;
            ui.scout_filter = 0;
            ui.scout_scroll = 0;
            if let Some(nt) = intl_team {
                ui.selected_team = nt.ptr;
                if ui.scope == PlayerScope::MyTeam {
                    let _ = load_team_squad_players(nt.ptr);
                }
            }
            ui.status_msg = "Switched to International Selection Menu".into();
        }
        rx -= 8.0;
    }

    let (team_badge, b_bg, b_fg) = if let Some(info) = active_info {
        let prefix = match info.kind {
            TeamKind::International => "INTL",
            TeamKind::Ipl => "IPL",
            TeamKind::FranchiseT20 => "T20",
            TeamKind::DomesticClub => "DOM",
        };
        let (bg, fg) = match info.kind {
            TeamKind::International => (theme::SECONDARY_CONTAINER, theme::ON_SECONDARY_CONTAINER),
            TeamKind::Ipl | TeamKind::FranchiseT20 => (theme::TERTIARY_CONTAINER, theme::ON_TERTIARY_CONTAINER),
            TeamKind::DomesticClub => (theme::PRIMARY_CONTAINER, theme::ON_PRIMARY_CONTAINER),
        };
        (format!("[{}] {} ({})", prefix, info.name, info.squad_count), bg, fg)
    } else {
        ("No Active Save".to_string(), theme::SURFACE_CONTAINER, theme::TEXT_MUTED)
    };
    let badge_w = (c.text_width(FontStyle::Label, &team_badge) + 20.0).min(196.0);
    let badge_x = rx - badge_w;
    if badge_x > wx + 220.0 {
        c.rounded_rect(badge_x, wy + 13.0, badge_w, 26.0, 13.0, b_bg);
        let tb = c.ellipsize(FontStyle::Label, &team_badge, badge_w - 14.0);
        c.text_centered(badge_x, wy + 13.0, badge_w, 26.0, FontStyle::Label, &tb, b_fg);
    }

    if c.md_pill(
        wx + ww - 98.0,
        wy + 11.0,
        86.0,
        30.0,
        "Close [F2]",
        false,
        theme::ERROR_CONTAINER,
        theme::ON_ERROR_CONTAINER,
    ) {
        ui.menu_open = false;
        ui.search_focused = false;
        return;
    }

    let body_y = wy + 62.0;
    let footer_h = 34.0;
    let body_h = mh - (body_y - my) - footer_h - 20.0;
    c.md_card(wx, body_y, ww, body_h);

    // Bottom Snackbar Status Bar
    let foot_y = my + mh - footer_h - 12.0;
    c.rounded_rect(wx, foot_y, ww, footer_h, 10.0, theme::SURFACE_CARD);
    c.rounded_outline(wx, foot_y, ww, footer_h, 10.0, 1.0, theme::OUTLINE_SUBTLE);
    let has_msg = !ui.status_msg.is_empty();
    c.circle(
        wx + 16.0,
        foot_y + footer_h * 0.5,
        4.5,
        if has_msg { theme::PRIMARY } else { theme::TEXT_MUTED },
    );
    let foot_txt = if has_msg {
        ui.status_msg.as_str()
    } else {
        "Ready - Drag top bar to move | Press F2 or ESC anytime to hide menu"
    };
    let clipped_foot = c.ellipsize(FontStyle::Body, foot_txt, ww - 42.0);
    c.text(
        wx + 28.0,
        foot_y + 9.0,
        FontStyle::Body,
        &clipped_foot,
        if has_msg { theme::TEXT_PRIMARY } else { theme::TEXT_SECONDARY },
    );

    // Dispatch Active Tab Content
    match ui.tab {
        Tab::ScoutInvest => draw_tab_scout_invest(&c, &mut ui, &my_teams_info, wx, body_y, ww, body_h, work_scroll),
        Tab::Training => draw_tab_training(&c, &mut ui, &my_teams_info, wx, body_y, ww, body_h, work_scroll),
        Tab::ClubRules => draw_tab_club_rules(&c, &mut ui, &my_teams_info, wx, body_y, ww, body_h),
        Tab::MatchPitch => draw_tab_match_pitch(&c, &mut ui, wx, body_y, ww, body_h, match_ptr, cond_ptr),
        Tab::AiSim => draw_tab_ai_sim(&c, &mut ui, wx, body_y, ww, body_h),
        Tab::BulkAll => draw_tab_bulk_all(&c, &mut ui, wx, body_y, ww, body_h, total_seen),
        Tab::Logger => draw_tab_logger(&c, &mut ui, wx, body_y, ww, body_h, work_scroll),
        Tab::StatsForm | Tab::AgeRoles | Tab::MatchOdds => {
            draw_player_tabs(&c, &mut ui, wx, body_y, ww, body_h);
        }
    }
}

// --------------------------------------------------------------------------
// Helper: Selected Player Hero Card + Tabs 1, 2, 3
// --------------------------------------------------------------------------
unsafe fn draw_player_hero(c: &GlCanvas, ui: &mut UiState, sel_ptr: usize, x: f32, y: f32, w: f32) -> (String, Option<u8>, Option<u8>) {
    let pname = player::read_first_name(sel_ptr);
    let inj = player::is_injured_or_banned(sel_ptr);
    let wk = player::is_keeper(sel_ptr);
    let (bat_out_pct, bowl_wkt_pct) = player::get_player_chances(sel_ptr);

    c.rounded_rect(x, y, w, 60.0, 12.0, theme::SURFACE_CONTAINER);
    c.rounded_outline(x, y, w, 60.0, 12.0, 1.0, theme::OUTLINE_SUBTLE);

    let ini = initials_of(&pname);
    c.circle(x + 30.0, y + 30.0, 19.0, if inj { theme::ERROR_CONTAINER } else { theme::PRIMARY_CONTAINER });
    c.text_centered(
        x + 11.0,
        y + 11.0,
        38.0,
        38.0,
        FontStyle::Subtitle,
        &ini,
        if inj { theme::ON_ERROR_CONTAINER } else { theme::ON_PRIMARY_CONTAINER },
    );

    let clipped = c.ellipsize(FontStyle::Title, &pname, 220.0);
    c.text(x + 58.0, y + 8.0, FontStyle::Title, &clipped, theme::TEXT_PRIMARY);

    // Status chips under name
    let mut cx = x + 58.0;
    let cy = y + 33.0;
    if inj {
        c.rounded_rect(cx, cy, 86.0, 20.0, 10.0, theme::ERROR_CONTAINER);
        c.text_centered(cx, cy, 86.0, 20.0, FontStyle::Caption, "INJURED/BAN", theme::ON_ERROR_CONTAINER);
        cx += 92.0;
    }
    if wk {
        c.rounded_rect(cx, cy, 62.0, 20.0, 10.0, theme::PRIMARY_CONTAINER);
        c.text_centered(cx, cy, 62.0, 20.0, FontStyle::Caption, "KEEPER", theme::ON_PRIMARY_CONTAINER);
        cx += 68.0;
    }
    if let Some(v) = bat_out_pct {
        let lbl = format!("OUT {}%", v);
        c.rounded_rect(cx, cy, 66.0, 20.0, 10.0, theme::SECONDARY_CONTAINER);
        c.text_centered(cx, cy, 66.0, 20.0, FontStyle::Caption, &lbl, theme::ON_SECONDARY_CONTAINER);
        cx += 72.0;
    }
    if let Some(v) = bowl_wkt_pct {
        let lbl = format!("WKT {}%", v);
        c.rounded_rect(cx, cy, 66.0, 20.0, 10.0, theme::TERTIARY_CONTAINER);
        c.text_centered(cx, cy, 66.0, 20.0, FontStyle::Caption, &lbl, theme::ON_TERTIARY_CONTAINER);
    } else if !inj && !wk && bat_out_pct.is_none() {
        c.text(cx, cy + 2.0, FontStyle::Caption, "Standard rules active", theme::TEXT_MUTED);
    }

    // Right preset action pills (with Save Snapshot & Restore Undo!)
    let px_end = x + w - 12.0;
    if c.md_pill(px_end - 88.0, y + 16.0, 88.0, 28.0, "1600% GOD", false, theme::PRIMARY_CONTAINER, theme::ON_PRIMARY_CONTAINER) {
        if !player::has_player_snapshot(sel_ptr) {
            player::save_player_snapshot(sel_ptr);
        }
        player::apply_god_mode_all_stats(sel_ptr, 1600);
        ui.status_msg = format!("Applied 1600% GOD MODE to {}! (Snapshot saved)", pname);
    }
    if c.md_pill(px_end - 176.0, y + 16.0, 82.0, 28.0, "100% FORM", false, theme::SECONDARY_CONTAINER, theme::ON_SECONDARY_CONTAINER) {
        player::set_form_pct(sel_ptr, player::OFF_BAT_FORM, 100);
        player::set_form_pct(sel_ptr, player::OFF_BOWL_FORM, 100);
        ui.status_msg = format!("Locked 100% batting & bowling form for {}", pname);
    }
    let has_snap = player::has_player_snapshot(sel_ptr);
    if c.md_pill(
        px_end - 264.0,
        y + 16.0,
        82.0,
        28.0,
        if has_snap { "Restore" } else { "Snapshot" },
        has_snap,
        if has_snap { theme::TERTIARY_CONTAINER } else { theme::SURFACE_HIGH },
        if has_snap { theme::ON_TERTIARY_CONTAINER } else { theme::TEXT_PRIMARY },
    ) {
        if has_snap {
            if player::restore_player_snapshot(sel_ptr) {
                ui.status_msg = format!("Restored {} to saved snapshot!", pname);
            }
        } else {
            player::save_player_snapshot(sel_ptr);
            ui.status_msg = format!("Saved snapshot of {} — click Restore anytime to undo!", pname);
        }
    }

    (pname, bat_out_pct, bowl_wkt_pct)
}

unsafe fn draw_stepper_row(
    c: &GlCanvas,
    x: f32,
    y: f32,
    w: f32,
    label: &str,
    val: i32,
    max_v: i32,
    suffix: &str,
    big_step: bool,
) -> Option<i32> {
    c.rounded_rect(x, y, w, 34.0, 8.0, [31, 38, 52, 215]);
    c.text(x + 12.0, y + 9.0, FontStyle::Body, label, theme::TEXT_PRIMARY);

    // Subtle visual bar meter
    let bar_x = x + 130.0;
    let bar_w = 54.0;
    let bar_y = y + 14.0;
    c.rounded_rect(bar_x, bar_y, bar_w, 6.0, 3.0, [48, 56, 74, 255]);
    let frac = if big_step {
        (val as f32 / 1600.0).clamp(0.0, 1.0)
    } else {
        (val as f32 / (max_v.max(1) as f32)).clamp(0.0, 1.0)
    };
    if val > 0 {
        let col = if val >= 500 { theme::TERTIARY } else { theme::PRIMARY };
        c.rounded_rect(bar_x, bar_y, (bar_w * frac).max(5.0), 6.0, 3.0, col);
    }

    c.text(
        x + 194.0,
        y + 9.0,
        FontStyle::Label,
        &format!("{}{}", val, suffix),
        if val >= 500 { theme::TERTIARY } else { theme::PRIMARY },
    );

    let bx = x + w - (if big_step { 354.0 } else { 196.0 });
    let mut next = None;
    if big_step {
        if c.md_button(bx, y + 4.0, 48.0, 26.0, "-100", false, FontStyle::Label) { next = Some((val - 100).clamp(0, max_v)); }
        if c.md_button(bx + 52.0, y + 4.0, 42.0, 26.0, "-10", false, FontStyle::Label) { next = Some((val - 10).clamp(0, max_v)); }
        if c.md_button(bx + 98.0, y + 4.0, 34.0, 26.0, "-1", false, FontStyle::Label) { next = Some((val - 1).clamp(0, max_v)); }
        if c.md_button(bx + 136.0, y + 4.0, 34.0, 26.0, "+1", false, FontStyle::Label) { next = Some((val + 1).clamp(0, max_v)); }
        if c.md_button(bx + 174.0, y + 4.0, 42.0, 26.0, "+10", false, FontStyle::Label) { next = Some((val + 10).clamp(0, max_v)); }
        if c.md_button(bx + 220.0, y + 4.0, 48.0, 26.0, "+100", false, FontStyle::Label) { next = Some((val + 100).clamp(0, max_v)); }
        if c.md_button(bx + 272.0, y + 4.0, 72.0, 26.0, "1600%", val == 1600, FontStyle::Label) { next = Some(1600); }
    } else {
        if c.md_button(bx, y + 4.0, 44.0, 26.0, "-10", false, FontStyle::Label) { next = Some((val - 10).clamp(0, max_v)); }
        if c.md_button(bx + 48.0, y + 4.0, 38.0, 26.0, "-1", false, FontStyle::Label) { next = Some((val - 1).clamp(0, max_v)); }
        if c.md_button(bx + 90.0, y + 4.0, 38.0, 26.0, "+1", false, FontStyle::Label) { next = Some((val + 1).clamp(0, max_v)); }
        if c.md_button(bx + 132.0, y + 4.0, 44.0, 26.0, "+10", false, FontStyle::Label) { next = Some((val + 10).clamp(0, max_v)); }
    }
    next
}

unsafe fn draw_player_tabs(c: &GlCanvas, ui: &mut UiState, wx: f32, body_y: f32, ww: f32, _body_h: f32) {
    let sel_ptr = ui.selected_player;
    let valid = sel_ptr != 0 && player::with_registry(|reg| reg.players.contains_key(&sel_ptr));
    if !valid {
        c.rounded_rect(wx + 24.0, body_y + 24.0, ww - 48.0, 110.0, 12.0, theme::SURFACE_CONTAINER);
        c.text(wx + 42.0, body_y + 46.0, FontStyle::Title, "No Player Selected", theme::TEXT_PRIMARY);
        c.text(
            wx + 42.0,
            body_y + 76.0,
            FontStyle::Body,
            "Choose a player from the left drawer, or load your career and click Reload My Team Squad.",
            theme::TEXT_SECONDARY,
        );
        return;
    }

    let ix = wx + 14.0;
    let iw = ww - 28.0;
    let (pname, bat_out_pct, bowl_wkt_pct) = draw_player_hero(c, ui, sel_ptr, ix, body_y + 12.0, iw);

    if ui.tab == Tab::StatsForm {
        let mut ry = body_y + 84.0;
        let step = 38.0;
        let show_radar = iw >= 660.0;
        let sw_rows = if show_radar { iw - 236.0 } else { iw };
        let bat_f = player::get_form_pct(sel_ptr, player::OFF_BAT_FORM);
        let bowl_f = player::get_form_pct(sel_ptr, player::OFF_BOWL_FORM);
        let bat_ab = player::get_stat_pct(sel_ptr, player::OFF_BAT_ABILITY);
        let bowl_ab = player::get_stat_pct(sel_ptr, player::OFF_BOWL_ABILITY);
        let field = player::get_stat_pct(sel_ptr, player::OFF_FIELDING);
        let catch = player::get_stat_pct(sel_ptr, player::OFF_CATCHING);
        let fit = player::get_scaled_bitfield_pct(sel_ptr, player::OFF_FITNESS_BITS, 11, 0x7FF);
        let rows: [(&str, i32, bool); 10] = [
            ("Bat Form", bat_f, true),
            ("Bowl Form", bowl_f, true),
            ("Bat Ability", bat_ab, false),
            ("Bowl Ability", bowl_ab, false),
            ("Bat Aggr FC", player::get_stat_pct(sel_ptr, player::OFF_BAT_AGGR_FC), false),
            ("Bat Aggr OD", player::get_stat_pct(sel_ptr, player::OFF_BAT_AGGR_OD), false),
            ("Bowl Aggr FC", player::get_stat_pct(sel_ptr, player::OFF_BOWL_AGGR_FC), false),
            ("Bowl Aggr OD", player::get_stat_pct(sel_ptr, player::OFF_BOWL_AGGR_OD), false),
            ("Fielding", field, false),
            ("Catching", catch, false),
        ];
        for (i, &(label, cur, is_form)) in rows.iter().enumerate() {
            if let Some(v) = draw_stepper_row(c, ix, ry, sw_rows, label, cur, 2000, "%", true) {
                if !player::has_player_snapshot(sel_ptr) {
                    player::save_player_snapshot(sel_ptr);
                }
                match i {
                    0 => player::set_form_pct(sel_ptr, player::OFF_BAT_FORM, v),
                    1 => player::set_form_pct(sel_ptr, player::OFF_BOWL_FORM, v),
                    2 => player::set_stat_pct(sel_ptr, player::OFF_BAT_ABILITY, v, 2000),
                    3 => player::set_stat_pct(sel_ptr, player::OFF_BOWL_ABILITY, v, 2000),
                    4 => player::set_stat_pct(sel_ptr, player::OFF_BAT_AGGR_FC, v, 2000),
                    5 => player::set_stat_pct(sel_ptr, player::OFF_BAT_AGGR_OD, v, 2000),
                    6 => player::set_stat_pct(sel_ptr, player::OFF_BOWL_AGGR_FC, v, 2000),
                    7 => player::set_stat_pct(sel_ptr, player::OFF_BOWL_AGGR_OD, v, 2000),
                    8 => player::set_stat_pct(sel_ptr, player::OFF_FIELDING, v, 2000),
                    _ => player::set_stat_pct(sel_ptr, player::OFF_CATCHING, v, 2000),
                }
                let kind = if is_form { "form" } else { "stat" };
                ui.status_msg = format!("Set {} {} ({}) → {}%", pname, label, kind, v);
            }
            ry += step;
        }
        if show_radar {
            let rx = ix + sw_rows + 14.0;
            let ry_card = body_y + 84.0;
            let rw = 222.0;
            let rh = 286.0;
            c.rounded_rect(rx, ry_card, rw, rh, 12.0, theme::SURFACE_CARD);
            c.rounded_outline(rx, ry_card, rw, rh, 12.0, 1.0, theme::OUTLINE_SUBTLE);
            c.text(rx + 14.0, ry_card + 12.0, FontStyle::Subtitle, "Skill Benchmark", theme::TEXT_PRIMARY);
            c.text(rx + 14.0, ry_card + 31.0, FontStyle::Caption, "Current vs 100% Max", theme::TEXT_MUTED);
            let cur_norm = [
                (bat_ab.clamp(0, 100) as f32) / 100.0,
                (bowl_ab.clamp(0, 100) as f32) / 100.0,
                (field.clamp(0, 100) as f32) / 100.0,
                (catch.clamp(0, 100) as f32) / 100.0,
                (bat_f.max(bowl_f).clamp(0, 100) as f32) / 100.0,
                (fit.clamp(0, 100) as f32) / 100.0,
            ];
            let max_norm = [1.0f32; 6];
            c.draw_radar_hex(
                rx + rw * 0.5,
                ry_card + 160.0,
                72.0,
                &["BAT", "BWL", "FLD", "CTH", "FRM", "FIT"],
                &cur_norm,
                &max_norm,
                theme::PRIMARY,
                theme::SECONDARY,
            );
            c.text_centered(
                rx + 10.0, ry_card + 258.0, rw - 20.0, 20.0, FontStyle::Caption,
                &format!("Fit {}%  •  Bat {}%  •  Bwl {}%", fit, bat_f, bowl_f),
                theme::TEXT_SECONDARY,
            );
        }
        return;
    }

    if ui.tab == Tab::AgeRoles {
        let mut ry = body_y + 80.0;
        let step = 36.0;

        if let Some(v) = draw_stepper_row(
            c, ix, ry, iw, "Bat Coach Eff",
            player::get_scaled_bitfield_pct(sel_ptr, player::OFF_BAT_COACH_EFF, 3, 0x7F),
            100, "%", false,
        ) {
            player::set_scaled_bitfield_pct(sel_ptr, player::OFF_BAT_COACH_EFF, 3, 0x7F, v);
            ui.status_msg = format!("{} Bat Coach Eff -> {}%", pname, v);
        }
        ry += step;
        if let Some(v) = draw_stepper_row(
            c, ix, ry, iw, "Bowl Coach Eff",
            player::get_scaled_bitfield_pct(sel_ptr, player::OFF_BOWL_COACH_EFF, 7, 0x7F),
            100, "%", false,
        ) {
            player::set_scaled_bitfield_pct(sel_ptr, player::OFF_BOWL_COACH_EFF, 7, 0x7F, v);
            ui.status_msg = format!("{} Bowl Coach Eff -> {}%", pname, v);
        }
        ry += step;
        if let Some(v) = draw_stepper_row(c, ix, ry, iw, "Bat Tech Days", player::get_u8(sel_ptr, player::OFF_BAT_COACH_DAYS), 255, "d", false) {
            player::set_u8(sel_ptr, player::OFF_BAT_COACH_DAYS, v);
            ui.status_msg = format!("{} Bat Tech Days -> {}d", pname, v);
        }
        ry += step;
        if let Some(v) = draw_stepper_row(c, ix, ry, iw, "Bowl Tech Days", player::get_u8(sel_ptr, player::OFF_BOWL_COACH_DAYS), 255, "d", false) {
            player::set_u8(sel_ptr, player::OFF_BOWL_COACH_DAYS, v);
            ui.status_msg = format!("{} Bowl Tech Days -> {}d", pname, v);
        }
        ry += step;
        if let Some(v) = draw_stepper_row(
            c, ix, ry, iw, "Fitness",
            player::get_scaled_bitfield_pct(sel_ptr, player::OFF_FITNESS_BITS, 11, 0x7FF),
            100, "%", false,
        ) {
            player::set_fitness_pct(sel_ptr, v);
            ui.status_msg = format!("{} Fitness -> {}%", pname, v);
        }

        // Age, Injury & Format Availability Card
        let cy = body_y + 266.0;
        c.rounded_rect(ix, cy, iw, 148.0, 12.0, theme::SURFACE_CONTAINER);
        c.rounded_outline(ix, cy, iw, 148.0, 12.0, 1.0, theme::OUTLINE_SUBTLE);
        c.text(ix + 14.0, cy + 8.0, FontStyle::Subtitle, "Age, Injury & Format Availability", theme::TEXT_PRIMARY);

        c.text(ix + 14.0, cy + 40.0, FontStyle::Body, "Shift Player Age (DOB):", theme::TEXT_SECONDARY);
        if c.md_button(ix + 210.0, cy + 34.0, 96.0, 28.0, "-5 Years", false, FontStyle::Label) {
            player::shift_dob_years(sel_ptr, 5.0);
            ui.status_msg = format!("Made {} 5 years younger!", pname);
        }
        if c.md_button(ix + 314.0, cy + 34.0, 96.0, 28.0, "-1 Year", false, FontStyle::Label) {
            player::shift_dob_years(sel_ptr, 1.0);
            ui.status_msg = format!("Made {} 1 year younger!", pname);
        }
        if c.md_button(ix + 418.0, cy + 34.0, 96.0, 28.0, "+1 Year", false, FontStyle::Label) {
            player::shift_dob_years(sel_ptr, -1.0);
            ui.status_msg = format!("Made {} 1 year older!", pname);
        }

        let wk = player::is_keeper(sel_ptr);
        if c.md_switch(ix + 14.0, cy + 68.0, (iw - 38.0) * 0.5, 38.0, wk, "Wicketkeeper Role", "Allow keeping wicket") {
            set_player_keeper(sel_ptr, !wk);
            ui.status_msg = format!("{} wicketkeeper role -> {}", pname, if !wk { "ON" } else { "OFF" });
        }
        if c.md_button(ix + 24.0 + (iw - 38.0) * 0.5, cy + 68.0, (iw - 38.0) * 0.5, 38.0, "Heal Injury & Clear Ban", false, FontStyle::Subtitle) {
            player::heal_player(sel_ptr);
            ui.status_msg = format!("Healed injury & cleared bans for {}!", pname);
        }
        if c.md_button(ix + 14.0, cy + 112.0, iw - 28.0, 28.0, "Unretire Player From All Formats (Test / ODI / T20 / Dom)", false, FontStyle::Label) {
            unretire_all_formats(sel_ptr);
            ui.status_msg = format!("Unretired {} from all international & domestic formats!", pname);
        }

        // Batting Order & Style Preferences Card
        let py = body_y + 422.0;
        c.rounded_rect(ix, py, iw, 126.0, 12.0, theme::SURFACE_CONTAINER);
        c.rounded_outline(ix, py, iw, 126.0, 12.0, 1.0, theme::OUTLINE_SUBTLE);
        c.text(ix + 14.0, py + 8.0, FontStyle::Subtitle, "Batting Order Roles & Strike Preferences", theme::TEXT_PRIMARY);

        let half_w = (iw - 38.0) * 0.5;
        let fc_role = player::get_raw_bits(sel_ptr, player::OFF_BAT_ORDER, 0, 0x7);
        let od_role = player::get_raw_bits(sel_ptr, player::OFF_BAT_ORDER, 3, 0x7);
        let role_opts: [(&str, u32); 4] = [("Open", 0), ("Top", 1), ("Mid", 2), ("Low", 3)];
        let rw = (half_w - 54.0) / 4.0;
        c.text(ix + 14.0, py + 37.0, FontStyle::Caption, "FC Order:", theme::TEXT_SECONDARY);
        for (i, &(lbl, val)) in role_opts.iter().enumerate() {
            if c.md_pill(ix + 68.0 + (i as f32) * (rw + 3.0), py + 34.0, rw, 23.0, lbl, fc_role == val, theme::PRIMARY_CONTAINER, theme::ON_PRIMARY_CONTAINER) {
                player::set_raw_bits(sel_ptr, player::OFF_BAT_ORDER, 0, 0x7, val);
                ui.status_msg = format!("{} FC Batting Role -> {}", pname, lbl);
            }
        }
        let rx2 = ix + 24.0 + half_w;
        c.text(rx2, py + 37.0, FontStyle::Caption, "OD/T20:", theme::TEXT_SECONDARY);
        for (i, &(lbl, val)) in role_opts.iter().enumerate() {
            if c.md_pill(rx2 + 52.0 + (i as f32) * (rw + 3.0), py + 34.0, rw, 23.0, lbl, od_role == val, theme::SECONDARY_CONTAINER, theme::ON_SECONDARY_CONTAINER) {
                player::set_raw_bits(sel_ptr, player::OFF_BAT_ORDER, 3, 0x7, val);
                ui.status_msg = format!("{} OD/T20 Batting Role -> {}", pname, lbl);
            }
        }

        let side_p = player::get_raw_bits(sel_ptr, player::OFF_BAT_PREFS, 7, 0x7);
        let vs_p = player::get_raw_bits(sel_ptr, player::OFF_BAT_PREFS, 10, 0x7);
        let pw3 = (half_w - 64.0) / 3.0;
        c.text(ix + 14.0, py + 66.0, FontStyle::Caption, "Side Pref:", theme::TEXT_SECONDARY);
        for (i, &(lbl, val)) in [("Leg", 0u32), ("Bal", 2), ("Off", 4)].iter().enumerate() {
            if c.md_pill(ix + 72.0 + (i as f32) * (pw3 + 3.0), py + 63.0, pw3, 23.0, lbl, side_p == val, theme::TERTIARY_CONTAINER, theme::ON_TERTIARY_CONTAINER) {
                player::set_raw_bits(sel_ptr, player::OFF_BAT_PREFS, 7, 0x7, val);
                ui.status_msg = format!("{} Side Preference -> {}", pname, lbl);
            }
        }
        c.text(rx2, py + 66.0, FontStyle::Caption, "Pace/Spin:", theme::TEXT_SECONDARY);
        for (i, &(lbl, val)) in [("Spin", 0u32), ("Bal", 2), ("Pace", 4)].iter().enumerate() {
            if c.md_pill(rx2 + 62.0 + (i as f32) * (pw3 + 3.0), py + 63.0, pw3, 23.0, lbl, vs_p == val, theme::TERTIARY_CONTAINER, theme::ON_TERTIARY_CONTAINER) {
                player::set_raw_bits(sel_ptr, player::OFF_BAT_PREFS, 10, 0x7, val);
                ui.status_msg = format!("{} Pace/Spin Preference -> {}", pname, lbl);
            }
        }

        let foot_p = player::get_raw_bits(sel_ptr, player::OFF_BAT_PREFS, 13, 0x7);
        let fw = (iw - 110.0) / 3.0;
        c.text(ix + 14.0, py + 95.0, FontStyle::Caption, "Foot Pref:", theme::TEXT_SECONDARY);
        for (i, &(lbl, val)) in [("Back Foot", 0u32), ("Balanced", 2), ("Front Foot", 4)].iter().enumerate() {
            if c.md_pill(ix + 86.0 + (i as f32) * (fw + 4.0), py + 92.0, fw, 23.0, lbl, foot_p == val, theme::PRIMARY_CONTAINER, theme::ON_PRIMARY_CONTAINER) {
                player::set_raw_bits(sel_ptr, player::OFF_BAT_PREFS, 13, 0x7, val);
                ui.status_msg = format!("{} Foot Preference -> {}", pname, lbl);
            }
        }
        return;
    }

    // Tab::MatchOdds — Dedicated Bat Out % & Bowl Wicket % Material Studio Card
    let card1_y = body_y + 84.0;
    c.rounded_rect(ix, card1_y, iw, 134.0, 12.0, theme::SURFACE_CONTAINER);
    c.rounded_outline(ix, card1_y, iw, 134.0, 12.0, 1.0, theme::OUTLINE_SUBTLE);
    c.text(ix + 14.0, card1_y + 12.0, FontStyle::Subtitle, "Batting Dismissal Chance per Ball (Out %)", theme::TEXT_PRIMARY);
    let bat_badge = match bat_out_pct {
        None => "NORMAL (DEFAULT ENGINE)".to_string(),
        Some(0) => "0%  NEVER OUT".to_string(),
        Some(v) => format!("{}% PER BALL", v),
    };
    let bw_lbl = (c.text_width(FontStyle::Label, &bat_badge) + 22.0).max(110.0);
    c.rounded_rect(ix + iw - bw_lbl - 14.0, card1_y + 10.0, bw_lbl, 24.0, 12.0, theme::SECONDARY_CONTAINER);
    c.text_centered(ix + iw - bw_lbl - 14.0, card1_y + 10.0, bw_lbl, 24.0, FontStyle::Label, &bat_badge, theme::ON_SECONDARY_CONTAINER);

    if let Some(v) = c.md_slider(1, &mut ui.active_slider, ix + 14.0, card1_y + 44.0, iw - 28.0, 32.0, 0, 100, bat_out_pct.map(|v| v as i32), theme::SECONDARY) {
        player::set_bat_out_pct(sel_ptr, Some(v as u8));
        ui.status_msg = format!("{} Bat Out chance -> {}% in all matches", pname, v);
    }
    if c.md_pill(ix + 14.0, card1_y + 88.0, 132.0, 30.0, "0% Never Out", bat_out_pct == Some(0), theme::SECONDARY_CONTAINER, theme::ON_SECONDARY_CONTAINER) {
        player::set_bat_out_pct(sel_ptr, Some(0));
        ui.status_msg = format!("{} -> NEVER OUT (0%) saved across matches", pname);
    }
    if c.md_pill(ix + 154.0, card1_y + 88.0, 100.0, 30.0, "5% Rare", bat_out_pct == Some(5), theme::SECONDARY_CONTAINER, theme::ON_SECONDARY_CONTAINER) {
        player::set_bat_out_pct(sel_ptr, Some(5));
        ui.status_msg = format!("{} Bat Out chance -> 5%", pname);
    }
    if c.md_pill(ix + 262.0, card1_y + 88.0, 108.0, 30.0, "50% Risk", bat_out_pct == Some(50), theme::SECONDARY_CONTAINER, theme::ON_SECONDARY_CONTAINER) {
        player::set_bat_out_pct(sel_ptr, Some(50));
        ui.status_msg = format!("{} Bat Out chance -> 50%", pname);
    }
    if c.md_pill(ix + iw - 142.0, card1_y + 88.0, 128.0, 30.0, "Reset Normal", bat_out_pct.is_none(), theme::PRIMARY_CONTAINER, theme::ON_PRIMARY_CONTAINER) {
        player::set_bat_out_pct(sel_ptr, None);
        ui.status_msg = format!("{} Bat Out chance reset to Normal", pname);
    }

    let card2_y = card1_y + 146.0;
    c.rounded_rect(ix, card2_y, iw, 134.0, 12.0, theme::SURFACE_CONTAINER);
    c.rounded_outline(ix, card2_y, iw, 134.0, 12.0, 1.0, theme::OUTLINE_SUBTLE);
    c.text(ix + 14.0, card2_y + 12.0, FontStyle::Subtitle, "Bowling Wicket Chance per Ball (Wkt %)", theme::TEXT_PRIMARY);
    let bowl_badge = match bowl_wkt_pct {
        None => "NORMAL (DEFAULT ENGINE)".to_string(),
        Some(100) => "100%  EVERY BALL WKT".to_string(),
        Some(v) => format!("{}% PER BALL", v),
    };
    let bwl_w = (c.text_width(FontStyle::Label, &bowl_badge) + 22.0).max(110.0);
    c.rounded_rect(ix + iw - bwl_w - 14.0, card2_y + 10.0, bwl_w, 24.0, 12.0, theme::TERTIARY_CONTAINER);
    c.text_centered(ix + iw - bwl_w - 14.0, card2_y + 10.0, bwl_w, 24.0, FontStyle::Label, &bowl_badge, theme::ON_TERTIARY_CONTAINER);

    if let Some(v) = c.md_slider(2, &mut ui.active_slider, ix + 14.0, card2_y + 44.0, iw - 28.0, 32.0, 0, 100, bowl_wkt_pct.map(|v| v as i32), theme::TERTIARY) {
        player::set_bowl_wkt_pct(sel_ptr, Some(v as u8));
        ui.status_msg = format!("{} Bowl Wicket chance -> {}% in all matches", pname, v);
    }
    if c.md_pill(ix + 14.0, card2_y + 88.0, 150.0, 30.0, "100% Every Ball", bowl_wkt_pct == Some(100), theme::TERTIARY_CONTAINER, theme::ON_TERTIARY_CONTAINER) {
        player::set_bowl_wkt_pct(sel_ptr, Some(100));
        ui.status_msg = format!("{} -> EVERY BALL WICKET (100%)", pname);
    }
    if c.md_pill(ix + 172.0, card2_y + 88.0, 110.0, 30.0, "50% Lethal", bowl_wkt_pct == Some(50), theme::TERTIARY_CONTAINER, theme::ON_TERTIARY_CONTAINER) {
        player::set_bowl_wkt_pct(sel_ptr, Some(50));
        ui.status_msg = format!("{} Bowl Wicket chance -> 50%", pname);
    }
    if c.md_pill(ix + 290.0, card2_y + 88.0, 110.0, 30.0, "20% Strong", bowl_wkt_pct == Some(20), theme::TERTIARY_CONTAINER, theme::ON_TERTIARY_CONTAINER) {
        player::set_bowl_wkt_pct(sel_ptr, Some(20));
        ui.status_msg = format!("{} Bowl Wicket chance -> 20%", pname);
    }
    if c.md_pill(ix + iw - 142.0, card2_y + 88.0, 128.0, 30.0, "Reset Normal", bowl_wkt_pct.is_none(), theme::PRIMARY_CONTAINER, theme::ON_PRIMARY_CONTAINER) {
        player::set_bowl_wkt_pct(sel_ptr, None);
        ui.status_msg = format!("{} Bowl Wicket chance reset to Normal", pname);
    }

    // Batch match-odds actions card
    let card3_y = card2_y + 146.0;
    c.rounded_rect(ix, card3_y, iw, 92.0, 12.0, theme::SURFACE_CONTAINER);
    c.rounded_outline(ix, card3_y, iw, 92.0, 12.0, 1.0, theme::OUTLINE_SUBTLE);
    c.text(ix + 14.0, card3_y + 10.0, FontStyle::Subtitle, "Squad-Wide Match Odds (Saved to cc_mod_players.txt)", theme::TEXT_PRIMARY);
    let bw3 = (iw - 44.0) / 3.0;
    if c.md_button(ix + 14.0, card3_y + 42.0, bw3, 34.0, "Squad: 0% Never Out", false, FontStyle::Label) {
        let ptrs: Vec<usize> = player::with_registry(|r| r.players.keys().copied().collect());
        for p in &ptrs { player::set_bat_out_pct(*p, Some(0)); }
        ui.status_msg = format!("Applied 0% Never Out to all {} listed players!", ptrs.len());
    }
    if c.md_button(ix + 22.0 + bw3, card3_y + 42.0, bw3, 34.0, "Squad: 100% Wicket", false, FontStyle::Label) {
        let ptrs: Vec<usize> = player::with_registry(|r| r.players.keys().copied().collect());
        for p in &ptrs { player::set_bowl_wkt_pct(*p, Some(100)); }
        ui.status_msg = format!("Applied 100% Wicket to all {} listed players!", ptrs.len());
    }
    if c.md_button(ix + 30.0 + bw3 * 2.0, card3_y + 42.0, bw3, 34.0, "Clear All Saved Odds", false, FontStyle::Label) {
        player::clear_all_match_mods();
        ui.status_msg = "Cleared all Never Out & Wicket overrides!".into();
    }
}

// --------------------------------------------------------------------------
// TAB 4: CLUB FINANCES & GLOBAL RULES
// --------------------------------------------------------------------------
unsafe fn draw_tab_club_rules(
    c: &GlCanvas,
    ui: &mut UiState,
    my_teams_info: &[player::TeamInfo],
    wx: f32,
    body_y: f32,
    ww: f32,
    _body_h: f32,
) {
    let ix = wx + 14.0;
    let iw = ww - 28.0;

    c.text(ix, body_y + 10.0, FontStyle::Subtitle, "Global Career & Contract Rules", theme::PRIMARY);
    let sw_w = (iw - 12.0) * 0.5;
    let ov_on = MOD_UNLIMITED_OVERSEAS.load(Ordering::Relaxed);
    if c.md_switch(ix, body_y + 34.0, sw_w, 46.0, ov_on, "Unlimited Overseas", "Bypass IPL & T20 XI limits (4 -> ∞)") {
        MOD_UNLIMITED_OVERSEAS.store(!ov_on, Ordering::Relaxed);
        ui.status_msg = format!("Unlimited Overseas -> {}", if !ov_on { "ON" } else { "OFF" });
    }
    let wc_on = MOD_IGNORE_WORTH_CAP.load(Ordering::Relaxed);
    if c.md_switch(ix + sw_w + 12.0, body_y + 34.0, sw_w, 46.0, wc_on, "Ignore Offer Worth Cap", "Sign players at any offer") {
        MOD_IGNORE_WORTH_CAP.store(!wc_on, Ordering::Relaxed);
        ui.status_msg = format!("Ignore Offer Worth Cap -> {}", if !wc_on { "ON" } else { "OFF" });
    }
    let ub_on = MOD_UNLIMITED_BUDGET.load(Ordering::Relaxed);
    if c.md_switch(ix, body_y + 86.0, sw_w, 46.0, ub_on, "Unlimited Purse / Budget (500M)", "Locks IPL/Club budget to 500M") {
        MOD_UNLIMITED_BUDGET.store(!ub_on, Ordering::Relaxed);
        ui.status_msg = format!("Unlimited Budget -> {}", if !ub_on { "ON" } else { "OFF" });
    }
    let inj_on = MOD_NO_INJURIES.load(Ordering::Relaxed);
    if c.md_switch(ix + sw_w + 12.0, body_y + 86.0, sw_w, 46.0, inj_on, "100% Injury Immunity", "Blocks new injuries & bans") {
        MOD_NO_INJURIES.store(!inj_on, Ordering::Relaxed);
        ui.status_msg = format!("Injury & Ban Immunity -> {}", if !inj_on { "ON" } else { "OFF" });
    }
    let ret_on = MOD_NEVER_RETIRE.load(Ordering::Relaxed);
    if c.md_switch(ix, body_y + 138.0, iw, 44.0, ret_on, "Never Retire Players", "Blocks end-of-season retirements across Test, ODI, T20 & Domestic") {
        MOD_NEVER_RETIRE.store(!ret_on, Ordering::Relaxed);
        ui.status_msg = format!("Never Retire Players -> {}", if !ret_on { "ON" } else { "OFF" });
    }

    let cy = body_y + 190.0;
    if my_teams_info.is_empty() || ui.selected_team == 0 {
        c.rounded_rect(ix, cy, iw, 96.0, 12.0, theme::SURFACE_CONTAINER);
        c.text(ix + 16.0, cy + 20.0, FontStyle::Subtitle, "No Active Team Loaded", theme::TEXT_PRIMARY);
        c.text(ix + 16.0, cy + 48.0, FontStyle::Body, "Load a career save first to manage your International, IPL or Club team.", theme::TEXT_SECONDARY);
        return;
    }

    let info = my_teams_info
        .iter()
        .find(|t| t.ptr == ui.selected_team)
        .unwrap_or(&my_teams_info[0]);
    let team_ptr = info.ptr;
    let tname = info.name.clone();
    let is_intl = info.kind == TeamKind::International;
    let is_ipl = info.kind == TeamKind::Ipl || info.kind == TeamKind::FranchiseT20;

    let rem = if let Some(orig) = TRAMP_GET_BUDGET_REM.get() { orig(team_ptr) } else { info.budget_rem };
    let basic = player::get_i32(team_ptr, player::TEAM_OFF_BASIC_BUDGET);
    let bonus = player::get_i32(team_ptr, player::TEAM_OFF_BONUS_BUDGET);
    let term = player::get_i32(team_ptr, player::TEAM_OFF_TERM_COST);
    let coach_t = player::get_i32(team_ptr, player::TEAM_OFF_COACH_TIER);
    let physio_t = player::get_i32(team_ptr, player::TEAM_OFF_PHYSIO_TIER);
    let youth_t = player::get_i32(team_ptr, player::TEAM_OFF_YOUTH_TIER);

    let card_h = 312.0;
    let card_outline = if is_intl {
        theme::SECONDARY
    } else if is_ipl {
        theme::TERTIARY
    } else {
        theme::OUTLINE_SUBTLE
    };
    c.rounded_rect(ix, cy, iw, card_h, 12.0, theme::SURFACE_CONTAINER);
    c.rounded_outline(ix, cy, iw, card_h, 12.0, 1.1, card_outline);

    // Managed Team Switcher Pills row (clearly separates INTL vs IPL vs DOM slots)
    let mut tx = ix + 12.0;
    for t in my_teams_info {
        let tag = match t.kind {
            TeamKind::International => "INTL",
            TeamKind::Ipl => "IPL",
            TeamKind::FranchiseT20 => "T20",
            TeamKind::DomesticClub => "DOM",
        };
        let label = format!("{}: {}", tag, t.name);
        let pw = (c.text_width(FontStyle::Label, &label) + 20.0).clamp(84.0, 190.0);
        if tx + pw <= ix + iw - 12.0 {
            let (bg, fg) = match t.kind {
                TeamKind::International => (theme::SECONDARY_CONTAINER, theme::ON_SECONDARY_CONTAINER),
                TeamKind::Ipl | TeamKind::FranchiseT20 => (theme::TERTIARY_CONTAINER, theme::ON_TERTIARY_CONTAINER),
                TeamKind::DomesticClub => (theme::PRIMARY_CONTAINER, theme::ON_PRIMARY_CONTAINER),
            };
            let clip_l = c.ellipsize(FontStyle::Label, &label, pw - 12.0);
            if c.md_pill(tx, cy + 10.0, pw, 26.0, &clip_l, t.ptr == team_ptr, bg, fg) {
                ui.selected_team = t.ptr;
                ui.scout_mode = match t.kind {
                    TeamKind::Ipl | TeamKind::FranchiseT20 => SelectionMode::Ipl,
                    _ => SelectionMode::International,
                };
                ui.scout_mode_locked = true;
                ui.scout_filter = 0;
                ui.scout_scroll = 0;
                if ui.scope == PlayerScope::MyTeam {
                    let _ = load_team_squad_players(t.ptr);
                }
                ui.status_msg = format!("Selected {} team: {}", tag, t.name);
            }
            tx += pw + 6.0;
        }
    }

    if is_intl {
        // INTERNATIONAL SELECTION BOARD CARD
        c.text(
            ix + 14.0,
            cy + 46.0,
            FontStyle::Title,
            &format!("International Board: {}  (Sq: {})", tname, info.squad_count),
            theme::SECONDARY,
        );
        c.rounded_rect(ix + iw - 196.0, cy + 46.0, 182.0, 24.0, 12.0, theme::SECONDARY_CONTAINER);
        c.text_centered(
            ix + iw - 196.0,
            cy + 46.0,
            182.0,
            24.0,
            FontStyle::Caption,
            "NO PURSE / NO OVS CAP",
            theme::ON_SECONDARY_CONTAINER,
        );

        c.rounded_rect(ix + 14.0, cy + 80.0, iw - 28.0, 84.0, 10.0, theme::SURFACE_CARD);
        c.rounded_outline(ix + 14.0, cy + 80.0, iw - 28.0, 84.0, 10.0, 1.0, theme::OUTLINE_SUBTLE);
        c.text(
            ix + 26.0,
            cy + 92.0,
            FontStyle::Subtitle,
            "International Selection Rules Active",
            theme::TEXT_PRIMARY,
        );
        c.text(
            ix + 26.0,
            cy + 116.0,
            FontStyle::Body,
            "No franchise purse or 4-overseas XI restrictions apply to Test / ODI / T20I selection.",
            theme::TEXT_SECONDARY,
        );
        c.text(
            ix + 26.0,
            cy + 138.0,
            FontStyle::Caption,
            "Use 'Scout & Invest -> International Selection' to scan all eligible players of your nation.",
            theme::PRIMARY,
        );

        if c.md_button(ix + 14.0, cy + 174.0, iw - 28.0, 32.0, "Open International Squad Selection Scout ->", true, FontStyle::Label) {
            ui.scout_mode = SelectionMode::International;
            ui.scout_mode_locked = true;
            ui.scout_src = 2; // National Pool
            ui.tab = Tab::ScoutInvest;
        }
    } else {
        // IPL FRANCHISE / DOMESTIC CLUB FINANCES & PURSE CARD
        let head_lbl = if info.kind == TeamKind::Ipl {
            format!("IPL Franchise: {}  (Sq: {})", tname, info.squad_count)
        } else if info.kind == TeamKind::FranchiseT20 {
            format!("T20 Franchise: {}  (Sq: {})", tname, info.squad_count)
        } else {
            format!("Club: {}  (Sq: {})", tname, info.squad_count)
        };
        c.text(
            ix + 14.0,
            cy + 46.0,
            FontStyle::Title,
            &head_lbl,
            if is_ipl { theme::TERTIARY } else { theme::PRIMARY },
        );

        let ov_txt = if ov_on {
            format!("Purse: {} | Ovs: ∞", rem)
        } else {
            format!("Purse: {} | Ovs: {}/{}", rem, info.max_ov_xi, info.max_ov_sq)
        };
        let rem_w = (c.text_width(FontStyle::Label, &ov_txt) + 22.0).clamp(150.0, 240.0);
        c.rounded_rect(ix + iw - rem_w - 14.0, cy + 46.0, rem_w, 24.0, 12.0, theme::TERTIARY_CONTAINER);
        c.text_centered(ix + iw - rem_w - 14.0, cy + 46.0, rem_w, 24.0, FontStyle::Label, &ov_txt, theme::ON_TERTIARY_CONTAINER);

        let mut draw_budget_row = |y_off: f32, lbl: &str, val: i32, field: usize| {
            let ry = cy + y_off;
            c.text(ix + 14.0, ry + 5.0, FontStyle::Body, &format!("{}:  {}", lbl, val), theme::TEXT_PRIMARY);
            let bx = ix + iw - 350.0;
            if c.md_button(bx, ry, 76.0, 26.0, "+100K", false, FontStyle::Label) {
                player::set_i32(team_ptr, field, val.saturating_add(100_000));
                ui.status_msg = format!("Added +100K to {}", lbl);
            }
            if c.md_button(bx + 84.0, ry, 76.0, 26.0, "+1M", false, FontStyle::Label) {
                player::set_i32(team_ptr, field, val.saturating_add(1_000_000));
                ui.status_msg = format!("Added +1M to {}", lbl);
            }
            if c.md_button(bx + 168.0, ry, 80.0, 26.0, "+10M", false, FontStyle::Label) {
                player::set_i32(team_ptr, field, val.saturating_add(10_000_000));
                ui.status_msg = format!("Added +10M to {}", lbl);
            }
            if c.md_button(bx + 256.0, ry, 80.0, 26.0, "+100M", false, FontStyle::Label) {
                player::set_i32(team_ptr, field, val.saturating_add(100_000_000));
                ui.status_msg = format!("Added +100M to {}", lbl);
            }
        };
        draw_budget_row(84.0, if is_ipl { "Auction Purse" } else { "Basic Budget" }, basic, player::TEAM_OFF_BASIC_BUDGET);
        draw_budget_row(118.0, if is_ipl { "Retention Pool" } else { "Bonus Budget" }, bonus, player::TEAM_OFF_BONUS_BUDGET);

        c.text(ix + 14.0, cy + 158.0, FontStyle::Body, &format!("Terminated Penalty:  {}", term), theme::TEXT_PRIMARY);
        if c.md_button(ix + iw - 344.0, cy + 153.0, 162.0, 26.0, "Clear Penalty (0)", false, FontStyle::Label) {
            player::set_i32(team_ptr, player::TEAM_OFF_TERM_COST, 0);
            ui.status_msg = "Cleared terminated contract penalty!".into();
        }
        if c.md_button(ix + iw - 174.0, cy + 153.0, 160.0, 26.0, "IPL Scout Menu ->", true, FontStyle::Label) {
            ui.scout_mode = SelectionMode::Ipl;
            ui.scout_mode_locked = true;
            ui.tab = Tab::ScoutInvest;
        }
    }

    c.text(
        ix + 14.0,
        cy + 220.0,
        FontStyle::Subtitle,
        &format!("Staff Tiers   -   Coach: {}    Physio: {}    Youth: {}", coach_t, physio_t, youth_t),
        theme::TEXT_SECONDARY,
    );

    let b3w = (iw - 44.0) / 3.0;
    if c.md_button(ix + 14.0, cy + 256.0, b3w, 40.0, "Max Staff Tiers (5/5)", false, FontStyle::Label) {
        player::set_i32(team_ptr, player::TEAM_OFF_COACH_TIER, 5);
        player::set_i32(team_ptr, player::TEAM_OFF_PHYSIO_TIER, 5);
        player::set_i32(team_ptr, player::TEAM_OFF_YOUTH_TIER, 5);
        ui.status_msg = "Set Coaching, Physio & Youth tiers to 5/5!".into();
    }
    if c.md_button(ix + 22.0 + b3w, cy + 256.0, b3w, 40.0, "Max Sessions (15/15)", false, FontStyle::Label) {
        let n = max_team_staff_sessions(team_ptr, 15);
        ui.status_msg = format!("Set 15 coaching sessions on {} staff slots!", n);
    }
    if c.md_button(ix + 30.0 + b3w * 2.0, cy + 256.0, b3w, 40.0, "Load Squad Players", false, FontStyle::Label) {
        let n = load_team_squad_players(team_ptr);
        ui.status_msg = format!("Loaded {} players from {}!", n, tname);
    }
}

// --------------------------------------------------------------------------
// TAB 5: MATCH WEATHER, PITCH & BOUNDARIES
// --------------------------------------------------------------------------
unsafe fn draw_tab_match_pitch(
    c: &GlCanvas,
    ui: &mut UiState,
    wx: f32,
    body_y: f32,
    ww: f32,
    _body_h: f32,
    match_ptr: usize,
    cond_ptr: usize,
) {
    let ix = wx + 14.0;
    let iw = ww - 28.0;

    // Live Match Quick-HUD Strip
    let (n_no, n_wkt) = player::with_registry(|reg| {
        let no = reg.persistent_bat_out.values().filter(|&&v| v == 0).count();
        let wk = reg.persistent_bowl_wkt.len();
        (no, wk)
    });
    let hud_w = (iw - 24.0) / 3.0;
    let sun_on = MOD_FORCE_SUNNY.load(Ordering::Relaxed);
    c.draw_kpi_card(ix, body_y + 10.0, hud_w, 56.0, "NEVER OUT ACTIVE", &format!("{}", n_no), theme::SECONDARY);
    c.draw_kpi_card(ix + hud_w + 12.0, body_y + 10.0, hud_w, 56.0, "BOWL WKT % MODS", &format!("{}", n_wkt), theme::TERTIARY);
    c.draw_kpi_card(ix + (hud_w + 12.0) * 2.0, body_y + 10.0, hud_w, 56.0, "WEATHER LOCK", if sun_on { "SUNNY" } else { "AUTO" }, theme::PRIMARY);

    let sw_w = (iw - 12.0) * 0.5;
    let y1 = body_y + 76.0;
    if c.md_switch(ix, y1, sw_w, 46.0, sun_on, "Force Sunny Weather", "Locks 15 slots to Very Sunny") {
        let next = !sun_on;
        MOD_FORCE_SUNNY.store(next, Ordering::Relaxed);
        if next && cond_ptr != 0 {
            player::force_sunny_conditions(cond_ptr);
        }
        ui.status_msg = format!("Force Sunny -> {}", if next { "ON" } else { "OFF" });
    }
    let toss_on = MOD_ALWAYS_WIN_TOSS.load(Ordering::Relaxed);
    if c.md_switch(ix + sw_w + 12.0, y1, sw_w, 46.0, toss_on, "Always Win Coin Toss", "Forces you to win every toss") {
        MOD_ALWAYS_WIN_TOSS.store(!toss_on, Ordering::Relaxed);
        ui.status_msg = format!("Always Win Coin Toss -> {}", if !toss_on { "ON" } else { "OFF" });
    }

    let no_ex_on = MOD_NO_EXTRAS_MY_BOWL.load(Ordering::Relaxed);
    if c.md_switch(ix, y1 + 54.0, iw, 44.0, no_ex_on, "No Wides / No-Balls (When My Team Bowls)", "Clears wide/no-ball extras & free hits on your deliveries") {
        MOD_NO_EXTRAS_MY_BOWL.store(!no_ex_on, Ordering::Relaxed);
        ui.status_msg = format!("No Wides/NB on My Bowling -> {}", if !no_ex_on { "ON" } else { "OFF" });
    }

    // Live Match Ball Scoring Mode Card
    let sm_y = y1 + 106.0;
    c.rounded_rect(ix, sm_y, iw, 74.0, 12.0, theme::SURFACE_CONTAINER);
    c.rounded_outline(ix, sm_y, iw, 74.0, 12.0, 1.0, theme::OUTLINE_SUBTLE);
    let mode = MOD_SCORING_MODE.load(Ordering::Relaxed);
    let mode_desc = match mode {
        1 => "EVERY MY NON-OUT BALL = 6 RUNS",
        2 => "EVERY MY NON-OUT BALL = 4 RUNS",
        3 => "MY BLITZ: SHOTS -> 4/6, 55% DOTS -> 4",
        4 => "OPPONENT BATTING LOCKED TO 0 RUNS",
        _ => "NORMAL ENGINE SCORING",
    };
    c.text(ix + 14.0, sm_y + 10.0, FontStyle::Subtitle, "Live Match Scoring Mode", theme::TEXT_PRIMARY);
    c.text(ix + iw - 330.0, sm_y + 12.0, FontStyle::Caption, mode_desc, if mode == 0 { theme::TEXT_MUTED } else { theme::TERTIARY });
    let mw5 = (iw - 44.0) / 5.0;
    let modes: [(&str, u8); 5] = [
        ("Normal", 0),
        ("My Balls = 6", 1),
        ("My Balls = 4", 2),
        ("My Blitz 4/6", 3),
        ("Opp Dots (0)", 4),
    ];
    for (i, &(lbl, val)) in modes.iter().enumerate() {
        if c.md_pill(
            ix + 14.0 + (i as f32) * (mw5 + 4.0),
            sm_y + 38.0,
            mw5,
            26.0,
            lbl,
            mode == val,
            if val == 4 { theme::ERROR_CONTAINER } else { theme::PRIMARY_CONTAINER },
            if val == 4 { theme::ON_ERROR_CONTAINER } else { theme::ON_PRIMARY_CONTAINER },
        ) {
            MOD_SCORING_MODE.store(val, Ordering::Relaxed);
            ui.status_msg = format!("Live Match Scoring Mode -> {}", lbl);
        }
    }

    if cond_ptr == 0 && match_ptr == 0 {
        let cy = body_y + 200.0;
        c.rounded_rect(ix, cy, iw, 110.0, 12.0, theme::SURFACE_CONTAINER);
        c.text(ix + 16.0, cy + 24.0, FontStyle::Subtitle, "No Live Match Active", theme::TEXT_PRIMARY);
        c.text(ix + 16.0, cy + 54.0, FontStyle::Body, "Start or resume a match to edit live Pitch Bounce, Pitch Spin & Boundary sizes.", theme::TEXT_SECONDARY);
        return;
    }

    if cond_ptr != 0 {
        let cy = body_y + 200.0;
        c.rounded_rect(ix, cy, iw, 226.0, 12.0, theme::SURFACE_CONTAINER);
        c.rounded_outline(ix, cy, iw, 226.0, 12.0, 1.0, theme::OUTLINE_SUBTLE);

        let bounce = player::get_i32(cond_ptr, player::COND_OFF_PITCH_BOUNCE);
        let spin = player::get_i32(cond_ptr, player::COND_OFF_PITCH_SPIN);

        c.text(ix + 14.0, cy + 10.0, FontStyle::Subtitle, &format!("Pitch Bounce / Evenness: {}  (10=Green Top .. 90=Flat Road)", bounce), theme::TEXT_PRIMARY);
        if let Some(v) = c.md_slider(3, &mut ui.active_slider, ix + 14.0, cy + 36.0, iw - 28.0, 26.0, 10, 90, Some(bounce.clamp(10, 90)), theme::PRIMARY) {
            player::set_i32(cond_ptr, player::COND_OFF_PITCH_BOUNCE, v);
        }
        if c.md_pill(ix + 14.0, cy + 68.0, 130.0, 26.0, "Green Top (10)", bounce == 10, theme::PRIMARY_CONTAINER, theme::ON_PRIMARY_CONTAINER) {
            player::set_i32(cond_ptr, player::COND_OFF_PITCH_BOUNCE, 10);
        }
        if c.md_pill(ix + 152.0, cy + 68.0, 126.0, 26.0, "Balanced (50)", bounce == 50, theme::PRIMARY_CONTAINER, theme::ON_PRIMARY_CONTAINER) {
            player::set_i32(cond_ptr, player::COND_OFF_PITCH_BOUNCE, 50);
        }
        if c.md_pill(ix + 286.0, cy + 68.0, 126.0, 26.0, "Flat Road (90)", bounce == 90, theme::PRIMARY_CONTAINER, theme::ON_PRIMARY_CONTAINER) {
            player::set_i32(cond_ptr, player::COND_OFF_PITCH_BOUNCE, 90);
        }

        c.text(ix + 14.0, cy + 108.0, FontStyle::Subtitle, &format!("Pitch Spin: {}  (10=Dust Bowl .. 90=No Turn)", spin), theme::TEXT_PRIMARY);
        if let Some(v) = c.md_slider(4, &mut ui.active_slider, ix + 14.0, cy + 134.0, iw - 28.0, 26.0, 10, 90, Some(spin.clamp(10, 90)), theme::TERTIARY) {
            player::set_i32(cond_ptr, player::COND_OFF_PITCH_SPIN, v);
        }
        if c.md_pill(ix + 14.0, cy + 166.0, 130.0, 26.0, "Dust Bowl (10)", spin == 10, theme::TERTIARY_CONTAINER, theme::ON_TERTIARY_CONTAINER) {
            player::set_i32(cond_ptr, player::COND_OFF_PITCH_SPIN, 10);
        }
        if c.md_pill(ix + 152.0, cy + 166.0, 126.0, 26.0, "Balanced (50)", spin == 50, theme::TERTIARY_CONTAINER, theme::ON_TERTIARY_CONTAINER) {
            player::set_i32(cond_ptr, player::COND_OFF_PITCH_SPIN, 50);
        }
        if c.md_pill(ix + 286.0, cy + 166.0, 126.0, 26.0, "No Turn (90)", spin == 90, theme::TERTIARY_CONTAINER, theme::ON_TERTIARY_CONTAINER) {
            player::set_i32(cond_ptr, player::COND_OFF_PITCH_SPIN, 90);
        }
        if c.md_button(ix + iw - 214.0, cy + 164.0, 200.0, 28.0, "Apply Sunny Weather Now", false, FontStyle::Label) {
            player::force_sunny_conditions(cond_ptr);
            ui.status_msg = "Forced all 15 forecast slots to Very Sunny!".into();
        }
    }

    if match_ptr != 0 {
        let by2 = body_y + 436.0;
        let bx = player::get_f32(match_ptr, player::MATCH_OFF_BOUNDARY_X);
        let by = player::get_f32(match_ptr, player::MATCH_OFF_BOUNDARY_Y);
        c.rounded_rect(ix, by2, iw, 92.0, 12.0, theme::SURFACE_CONTAINER);
        c.rounded_outline(ix, by2, iw, 92.0, 12.0, 1.0, theme::OUTLINE_SUBTLE);
        c.text(ix + 14.0, by2 + 12.0, FontStyle::Subtitle, &format!("Boundary Dimensions:  {:.1}m  x  {:.1}m", bx, by), theme::TEXT_PRIMARY);
        let b3w = (iw - 44.0) / 3.0;
        if c.md_button(ix + 14.0, by2 + 44.0, b3w, 34.0, "Tiny Sixes (45m)", false, FontStyle::Label) {
            player::set_f32(match_ptr, player::MATCH_OFF_BOUNDARY_X, 45.0);
            player::set_f32(match_ptr, player::MATCH_OFF_BOUNDARY_Y, 45.0);
            ui.status_msg = "Set tiny 45m boundaries!".into();
        }
        if c.md_button(ix + 22.0 + b3w, by2 + 44.0, b3w, 34.0, "Normal (64m x 59m)", false, FontStyle::Label) {
            player::set_f32(match_ptr, player::MATCH_OFF_BOUNDARY_X, 64.0);
            player::set_f32(match_ptr, player::MATCH_OFF_BOUNDARY_Y, 58.98);
            ui.status_msg = "Reset normal stadium boundaries!".into();
        }
        if c.md_button(ix + 30.0 + b3w * 2.0, by2 + 44.0, b3w, 34.0, "Huge MCG (90m)", false, FontStyle::Label) {
            player::set_f32(match_ptr, player::MATCH_OFF_BOUNDARY_X, 90.0);
            player::set_f32(match_ptr, player::MATCH_OFF_BOUNDARY_Y, 85.0);
            ui.status_msg = "Set huge 90m boundaries!".into();
        }
    }
}

// --------------------------------------------------------------------------
// TAB 6: BULK SQUAD OVERHAUL GRID
// --------------------------------------------------------------------------
unsafe fn draw_tab_bulk_all(c: &GlCanvas, ui: &mut UiState, wx: f32, body_y: f32, ww: f32, _body_h: f32, _total_seen: usize) {
    let ix = wx + 14.0;
    let iw = ww - 28.0;
    let all_ptrs = collect_all_my_squad_ptrs();
    c.text(ix, body_y + 10.0, FontStyle::Subtitle, &format!("Bulk Overhaul Across {} Squad & Loaded Players", all_ptrs.len()), theme::PRIMARY);
    c.text(ix, body_y + 32.0, FontStyle::Caption, "Applies immediately across all your managed squad(s) plus any extra players loaded in the drawer.", theme::TEXT_SECONDARY);

    let cards: [(&str, &str, [u8; 4]); 10] = [
        ("100% Fitness (Locked)", "Restore & lock 100% match fitness on every player", theme::PRIMARY),
        ("Max Form 100% (Locked)", "Lock batting & bowling form at 100% (no decay)", theme::PRIMARY),
        ("Heal Injuries & Bans", "Clear injury/ban flags, days out & restore fitness", theme::PRIMARY),
        ("Full Match Ready", "Heal all injuries + lock 100% Fit & 100% Form", theme::PRIMARY),
        ("All-Star Squad (90%)", "Balanced elite 90% Bat/Bowl/Field across squad", theme::SECONDARY),
        ("Superstar 200% (All)", "Strong 200% boost across all ratings & form", theme::SECONDARY),
        ("God Mode 1600% (All)", "Max out all 10 batting, bowling & fielding stats", theme::TERTIARY),
        ("Unretire All Formats", "Clear retirement flags across Test/ODI/T20/Dom", theme::SECONDARY),
        ("Reset Form 50%", "Restore baseline 50% decayable batting & bowling", theme::TEXT_SECONDARY),
        ("Clear Out & Wkt Odds", "Reset saved Bat Out % & Bowl Wkt % overrides", theme::ERROR),
    ];

    let cw = (iw - 14.0) * 0.5;
    let ch = 64.0;
    let draw_card = |idx: usize, x: f32, y: f32, title: &str, desc: &str, dot_col: [u8; 4]| -> bool {
        let hov = c.hovered(x, y, cw, ch);
        let bg = if hov && ui.mouse_down {
            theme::SURFACE_PRESSED
        } else if hov {
            theme::SURFACE_HIGH
        } else {
            theme::SURFACE_CONTAINER
        };
        c.rounded_rect(x, y, cw, ch, 10.0, bg);
        c.rounded_outline(x, y, cw, ch, 10.0, 1.0, if hov { dot_col } else { theme::OUTLINE_SUBTLE });
        c.rounded_rect(x + 12.0, y + 14.0, 3.5, ch - 28.0, 1.75, dot_col);
        c.text(x + 24.0, y + 10.0, FontStyle::Subtitle, title, theme::TEXT_PRIMARY);
        let d_clipped = c.ellipsize(FontStyle::Caption, desc, cw - 36.0);
        c.text(x + 24.0, y + 34.0, FontStyle::Caption, &d_clipped, theme::TEXT_SECONDARY);
        let _ = idx;
        hov && ui.mouse_clicked
    };

    let mut sy = body_y + 60.0;
    let mut fired: Option<usize> = None;

    c.draw_section_header(ix, sy, iw, "MATCH READINESS");
    sy += 20.0;
    for idx in 0..4 {
        let col = (idx % 2) as f32;
        let row = (idx / 2) as f32;
        if draw_card(idx, ix + col * (cw + 14.0), sy + row * (ch + 10.0), cards[idx].0, cards[idx].1, cards[idx].2) {
            fired = Some(idx);
        }
    }
    sy += 2.0 * (ch + 10.0) + 12.0;

    c.draw_section_header(ix, sy, iw, "POWER & CAREER PRESETS");
    sy += 20.0;
    for i in 0..4 {
        let idx = 4 + i;
        let col = (i % 2) as f32;
        let row = (i / 2) as f32;
        if draw_card(idx, ix + col * (cw + 14.0), sy + row * (ch + 10.0), cards[idx].0, cards[idx].1, cards[idx].2) {
            fired = Some(idx);
        }
    }
    sy += 2.0 * (ch + 10.0) + 12.0;

    c.draw_section_header(ix, sy, iw, "RESET & CLEANUP");
    sy += 20.0;
    for i in 0..2 {
        let idx = 8 + i;
        if draw_card(idx, ix + (i as f32) * (cw + 14.0), sy, cards[idx].0, cards[idx].1, cards[idx].2) {
            fired = Some(idx);
        }
    }

    if let Some(idx) = fired {
        if all_ptrs.is_empty() {
            ui.status_msg = "No squad players found yet — load a career save first!".into();
        } else {
            match idx {
                0 => {
                    for p in &all_ptrs { player::set_fitness_pct(*p, 100); }
                    ui.status_msg = format!("Locked 100% fitness on {} players!", all_ptrs.len());
                }
                1 => {
                    for p in &all_ptrs {
                        player::set_form_pct(*p, player::OFF_BAT_FORM, 100);
                        player::set_form_pct(*p, player::OFF_BOWL_FORM, 100);
                    }
                    ui.status_msg = format!("Locked 100% Bat & Bowl form on {} players!", all_ptrs.len());
                }
                2 => {
                    for p in &all_ptrs { player::heal_player(*p); }
                    ui.status_msg = format!("Healed injuries, cleared bans & set 100% fitness on {} players!", all_ptrs.len());
                }
                3 => {
                    for p in &all_ptrs {
                        player::heal_player(*p);
                        player::set_form_pct(*p, player::OFF_BAT_FORM, 100);
                        player::set_form_pct(*p, player::OFF_BOWL_FORM, 100);
                    }
                    ui.status_msg = format!("Full Match Ready (100% Fit/Form + Healed) on {} players!", all_ptrs.len());
                }
                4 => {
                    for p in &all_ptrs { player::apply_team_preset_pct(*p, 90); }
                    ui.status_msg = format!("Set All-Star 90% skill preset on {} players!", all_ptrs.len());
                }
                5 => {
                    for p in &all_ptrs { player::apply_god_mode_all_stats(*p, 200); }
                    ui.status_msg = format!("Applied 200% Superstar to {} players!", all_ptrs.len());
                }
                6 => {
                    for p in &all_ptrs { player::apply_god_mode_all_stats(*p, 1600); }
                    ui.status_msg = format!("Applied 1600% GOD MODE to {} players!", all_ptrs.len());
                }
                7 => {
                    for p in &all_ptrs { unretire_all_formats(*p); }
                    ui.status_msg = format!("Unretired {} players across all formats!", all_ptrs.len());
                }
                8 => {
                    for p in &all_ptrs {
                        player::set_form_pct(*p, player::OFF_BAT_FORM, 50);
                        player::set_form_pct(*p, player::OFF_BOWL_FORM, 50);
                    }
                    ui.status_msg = format!("Reset form to 50% on {} players!", all_ptrs.len());
                }
                _ => {
                    player::clear_all_match_mods();
                    ui.status_msg = "Cleared all Never Out & Every Ball Wicket overrides!".into();
                }
            }
        }
    }
}

// --------------------------------------------------------------------------
// Tab 4: Clean, Spacious International vs IPL Selection & Scout Menu
// --------------------------------------------------------------------------
unsafe fn draw_tab_scout_invest(
    c: &GlCanvas,
    ui: &mut UiState,
    my_teams_info: &[player::TeamInfo],
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    scroll: i32,
) {
    let px = x + 18.0;
    let pw = w - 36.0;
    let py = y + 14.0;

    let intl_team = my_teams_info.iter().find(|t| t.kind == TeamKind::International);
    let ipl_team = my_teams_info
        .iter()
        .find(|t| t.kind == TeamKind::Ipl || t.kind == TeamKind::FranchiseT20);
    let dom_team = my_teams_info.iter().find(|t| t.kind == TeamKind::DomesticClub);

    let ipl_mode = ui.scout_mode == SelectionMode::Ipl;
    let mode_team = if ipl_mode {
        ipl_team.or(dom_team).or_else(|| my_teams_info.first())
    } else {
        intl_team.or_else(|| my_teams_info.first())
    };
    let mode_team_ptr = mode_team.map(|t| t.ptr).unwrap_or(ui.selected_team);

    let (screen_seq, screen_lists) = get_screen_scout_lists();
    if screen_seq != ui.last_screen_seq {
        ui.last_screen_seq = screen_seq;
        ui.scout_tbl_idx = 0;
        ui.scout_scroll = 0;
        if ui.scout_src == 0 {
            ui.scout_best_n = 0;
            ui.scout_best_picks.clear();
        }
    }
    let active_screen = if screen_lists.is_empty() {
        None
    } else {
        Some(&screen_lists[ui.scout_tbl_idx % screen_lists.len()])
    };
    let total_screen_players = active_screen.map(|s| s.players.len()).unwrap_or(0);
    let mode_squad_ptrs = get_team_players_raw(mode_team_ptr);

    let all_db_teams = if ui.scout_src == 3 {
        get_all_db_teams(ipl_mode)
    } else {
        Vec::new()
    };
    let loaded_team_name = if ui.scout_src == 3 && !all_db_teams.is_empty() {
        ui.scout_team_idx %= all_db_teams.len();
        all_db_teams[ui.scout_team_idx].name.clone()
    } else {
        String::new()
    };

    let raw_ptrs: Vec<usize> = match ui.scout_src {
        0 => match active_screen {
            Some(s) => {
                ui.scout_tbl_idx %= screen_lists.len();
                s.players.clone()
            }
            None => Vec::new(),
        },
        1 => mode_squad_ptrs.clone(),
        2 => get_domestic_db_prospects(ipl_mode, mode_team_ptr, 450),
        _ => {
            if all_db_teams.is_empty() {
                Vec::new()
            } else {
                get_team_players_raw(all_db_teams[ui.scout_team_idx].ptr)
            }
        }
    };

    // ------------------------------------------------------------------
    // Row 1: Mode (Intl | IPL)  +  Source (On-Screen | Squad | Pool DB)
    // ------------------------------------------------------------------
    let mut rx1 = px;
    if c.md_pill(
        rx1,
        py,
        96.0,
        32.0,
        "International",
        !ipl_mode,
        theme::SECONDARY_CONTAINER,
        theme::ON_SECONDARY_CONTAINER,
    ) {
        ui.scout_mode = SelectionMode::International;
        ui.scout_mode_locked = true;
        ui.scout_filter = 0;
        ui.scout_scroll = 0;
        if let Some(t) = intl_team {
            ui.selected_team = t.ptr;
        }
    }
    rx1 += 102.0;

    if c.md_pill(
        rx1,
        py,
        56.0,
        32.0,
        "IPL",
        ipl_mode,
        theme::TERTIARY_CONTAINER,
        theme::ON_TERTIARY_CONTAINER,
    ) {
        ui.scout_mode = SelectionMode::Ipl;
        ui.scout_mode_locked = true;
        ui.scout_filter = 0;
        ui.scout_scroll = 0;
        if let Some(t) = ipl_team {
            ui.selected_team = t.ptr;
        }
    }
    rx1 += 72.0;

    let src_specs: [(u8, String, f32); 4] = [
        (0, format!("On-Screen ({})", total_screen_players), 104.0),
        (1, format!("My Squad ({})", mode_squad_ptrs.len()), 96.0),
        (2, if ipl_mode { "IPL Pool".into() } else { "Nation Pool".into() }, 82.0),
        (3, "Load Team".into(), 78.0),
    ];
    for (idx, lbl, bw) in &src_specs {
        if c.md_pill(
            rx1,
            py,
            *bw,
            32.0,
            lbl,
            ui.scout_src == *idx,
            theme::PRIMARY_CONTAINER,
            theme::ON_PRIMARY_CONTAINER,
        ) {
            ui.scout_src = *idx;
            ui.scout_scroll = 0;
        }
        rx1 += bw + 6.0;
    }

    // Evaluate & filter players (excluding retired players for the active format)
    let ipl_needs = if ipl_mode {
        Some(crate::analyze_ipl_team_needs(mode_team_ptr))
    } else {
        None
    };
    let retain_view = ipl_mode && ui.scout_filter == 5;
    let target_view = ipl_mode && ui.scout_filter == 6;

    let is_auction_pool_screen = ui.scout_src == 0
        && active_screen.map_or(false, |s| {
            if s.tag == "dtClubInfoSquad" || s.tag == "dtTeamSelectionTeam" || s.tag == "dtTeamSelectionReserves" {
                false
            } else if s.tag == "dtTransferSquad" {
                s.mode == 6 || s.mode == 9 || s.mode == 10 || (s.team_ptr > 0x10000 && s.team_ptr != mode_team_ptr)
            } else {
                s.team_ptr > 0x10000 && s.team_ptr != mode_team_ptr
            }
        });

    // Smart source for Retain?: if user has a Contracts/On-Screen list containing any squad players, use those;
    // otherwise automatically fall back to My Squad so Retain? always works immediately.
    let eval_raw_ptrs: Vec<usize> = if retain_view {
        let on_screen_mine: Vec<usize> = if let Some(ref needs) = ipl_needs {
            raw_ptrs.iter().copied().filter(|p| needs.squad_ptrs.contains(p)).collect()
        } else {
            Vec::new()
        };
        if !on_screen_mine.is_empty() {
            on_screen_mine
        } else {
            mode_squad_ptrs.clone()
        }
    } else if ipl_mode && is_auction_pool_screen {
        // Strictly hide players already in your squad when scouting an IPL Auction / Pool screen!
        if let Some(ref needs) = ipl_needs {
            raw_ptrs.iter().copied().filter(|p| !needs.squad_ptrs.contains(p)).collect()
        } else {
            raw_ptrs.clone()
        }
    } else {
        raw_ptrs.clone()
    };

    let reports: Vec<player::ScoutReport> = evaluate_scout_list(&eval_raw_ptrs, ipl_mode, ui.intl_format, mode_team_ptr)
        .into_iter()
        .filter(|r| !player::is_retired_for_format(r.ptr, ipl_mode, ui.intl_format))
        .collect();

    let advice_map: std::collections::HashMap<usize, crate::IplAdvice> = if let Some(ref needs) = ipl_needs {
        let advs = crate::build_ipl_advice_list(&reports, needs, retain_view);
        advs.into_iter().map(|a| (a.report.ptr, a)).collect()
    } else {
        std::collections::HashMap::new()
    };

    let (retain_cnt, rtm_cnt, letgo_cnt, mustbuy_cnt) = if ipl_mode {
        let mut rc = 0usize;
        let mut mc = 0usize;
        let mut lc = 0usize;
        let mut mb = 0usize;
        for a in advice_map.values() {
            match a.action {
                "RETAIN" => rc += 1,
                "RTM / BID" => mc += 1,
                "LET GO" => lc += 1,
                "MUST BUY" => mb += 1,
                _ => {}
            }
        }
        (rc, mc, lc, mb)
    } else {
        (0, 0, 0, 0)
    };

    let filtered: Vec<player::ScoutReport> = if ui.scout_best_n != 0 && !ui.scout_best_picks.is_empty() {
        let mut sel: Vec<player::ScoutReport> = evaluate_scout_list(&ui.scout_best_picks, ipl_mode, ui.intl_format, mode_team_ptr)
            .into_iter()
            .filter(|r| !player::is_retired_for_format(r.ptr, ipl_mode, ui.intl_format))
            .collect();
        sel.sort_by(|a, b| b.cur_ovr.cmp(&a.cur_ovr).then_with(|| b.invest_score.cmp(&a.invest_score)));
        sel
    } else {
        let mut f: Vec<player::ScoutReport> = reports
            .into_iter()
            .filter(|r| match ui.scout_filter {
                1 => {
                    if ipl_mode {
                        r.verdict == "MARQUEE" || r.verdict == "LOCAL GEM" || r.verdict == "STEAL BUY"
                    } else {
                        !r.is_overseas && (r.verdict == "WONDERKID" || r.verdict == "XI LOCK" || r.verdict == "CALL UP!")
                    }
                }
                2 => r.is_bat && !r.is_bowl,
                3 => r.is_bowl || r.is_ar,
                4 => {
                    if ipl_mode {
                        !r.is_overseas
                    } else {
                        r.age <= 23 || r.is_keeper
                    }
                }
                5 => ipl_mode, // Retain? already narrowed to your players above
                6 => {
                    if let Some(ref needs) = ipl_needs {
                        !needs.squad_ptrs.contains(&r.ptr)
                    } else {
                        true
                    }
                }
                _ => true,
            })
            .collect();

        if ui.scout_sort == 0 {
            // Preserve exact row-by-row order as shown by the game screen!
        } else if retain_view {
            let r_rank = |p: usize| -> u8 {
                match advice_map.get(&p).map(|a| a.action).unwrap_or("") {
                    "RETAIN" => 0,
                    "RTM / BID" => 1,
                    "LET GO" => 2,
                    _ => 3,
                }
            };
            f.sort_by(|a, b| {
                r_rank(a.ptr)
                    .cmp(&r_rank(b.ptr))
                    .then_with(|| b.cur_ovr.cmp(&a.cur_ovr))
                    .then_with(|| b.peak_ovr.cmp(&a.peak_ovr))
            });
        } else if target_view {
            let t_score = |p: usize| -> i32 {
                advice_map.get(&p).map(|a| a.fit_score).unwrap_or(0)
            };
            let t_rank = |p: usize| -> u8 {
                match advice_map.get(&p).map(|a| a.action).unwrap_or("") {
                    "MUST BUY" => 0,
                    "TARGET" => 1,
                    "VALUE" => 2,
                    _ => 3,
                }
            };
            f.sort_by(|a, b| {
                t_rank(a.ptr)
                    .cmp(&t_rank(b.ptr))
                    .then_with(|| t_score(b.ptr).cmp(&t_score(a.ptr)))
                    .then_with(|| b.peak_ovr.cmp(&a.peak_ovr))
            });
        } else {
            match ui.scout_sort {
                2 => f.sort_by(|a, b| b.peak_ovr.cmp(&a.peak_ovr).then_with(|| b.invest_score.cmp(&a.invest_score))),
                3 => f.sort_by(|a, b| b.cur_ovr.cmp(&a.cur_ovr).then_with(|| b.peak_ovr.cmp(&a.peak_ovr))),
                4 => f.sort_by(|a, b| a.age.cmp(&b.age).then_with(|| b.peak_ovr.cmp(&a.peak_ovr))),
                _ => f.sort_by(|a, b| b.invest_score.cmp(&a.invest_score).then_with(|| b.peak_ovr.cmp(&a.peak_ovr))),
            }
        }
        f
    };

    let filtered_ptrs: Vec<usize> = filtered.iter().map(|r| r.ptr).collect();
    let drawer_w = 110.0;
    if px + pw - drawer_w > rx1 + 4.0 {
        if c.md_pill(
            px + pw - drawer_w,
            py,
            drawer_w,
            32.0,
            "To Drawer ->",
            !filtered_ptrs.is_empty(),
            theme::SURFACE_HIGH,
            theme::TEXT_PRIMARY,
        ) {
            if !filtered_ptrs.is_empty() {
                let n = load_custom_players_to_drawer(&filtered_ptrs);
                ui.list_scroll = 0;
                if let Some(&first) = filtered_ptrs.first() {
                    ui.selected_player = first;
                }
                ui.status_msg = format!("Loaded {} players into left Player Drawer", n);
            }
        }
    }

    // ------------------------------------------------------------------
    // Row 2: Simple Filters + 1 Quick Rule/Format Pill + Sort
    // ------------------------------------------------------------------
    let ry = py + 40.0;
    let filters: Vec<(u8, &str, f32)> = if ipl_mode {
        vec![
            (0, "All", 42.0),
            (5, "Retain?", 68.0),
            (6, "Targets", 68.0),
            (2, "Batsmen", 70.0),
            (3, "Bowlers/AR", 86.0),
            (4, "Local IND", 76.0),
        ]
    } else {
        vec![
            (0, "All", 46.0),
            (1, "Best Picks", 82.0),
            (2, "Batsmen", 74.0),
            (3, "Bowlers & AR", 98.0),
            (4, "U-23 & WK", 82.0),
        ]
    };
    let mut fx = px;
    for &(fid, flbl, fw) in &filters {
        if c.md_pill(
            fx,
            ry,
            fw,
            28.0,
            flbl,
            ui.scout_best_n == 0 && ui.scout_filter == fid,
            if fid == 5 || fid == 6 {
                theme::PRIMARY
            } else if ipl_mode {
                theme::TERTIARY_CONTAINER
            } else {
                theme::SECONDARY_CONTAINER
            },
            if fid == 5 || fid == 6 {
                theme::ON_PRIMARY
            } else if ipl_mode {
                theme::ON_TERTIARY_CONTAINER
            } else {
                theme::ON_SECONDARY_CONTAINER
            },
        ) {
            ui.scout_best_n = 0;
            ui.scout_best_picks.clear();
            ui.scout_filter = fid;
            ui.scout_scroll = 0;
        }
        fx += fw + 6.0;
    }

    // On-Screen table switcher pill when multiple lists are captured (e.g. Contracts + Auction + Reserves)
    if ui.scout_src == 0 && screen_lists.len() > 1 {
        let tbl_lbl = c.ellipsize(FontStyle::Caption, &format!("List: {}", screen_lists[ui.scout_tbl_idx].label), 120.0);
        if c.md_pill(fx, ry, 134.0, 28.0, &tbl_lbl, false, theme::SURFACE_HIGH, theme::SECONDARY) {
            ui.scout_tbl_idx = (ui.scout_tbl_idx + 1) % screen_lists.len();
            ui.scout_scroll = 0;
        }
        fx += 140.0;
    }

    let sort_lbl = match ui.scout_sort {
        1 => "Sort: Best",
        2 => "Sort: Peak",
        3 => "Sort: Ready Now",
        4 => "Sort: Youngest",
        _ => "Sort: Game Order",
    };
    let sort_w = 118.0;
    if c.md_pill(
        px + pw - sort_w,
        ry,
        sort_w,
        28.0,
        sort_lbl,
        ui.scout_sort == 0,
        theme::SURFACE_HIGH,
        theme::TEXT_PRIMARY,
    ) {
        ui.scout_sort = (ui.scout_sort + 1) % 5;
        ui.scout_scroll = 0;
    }

    // Quick context pill beside Sort (Format in Intl | Unlim Ovs in IPL | Table switch)
    let ctx_w = 104.0;
    let ctx_x = px + pw - sort_w - ctx_w - 6.0;
    if ctx_x > fx + 4.0 {
        if ipl_mode {
            let ov_on = MOD_UNLIMITED_OVERSEAS.load(Ordering::Relaxed);
            if c.md_pill(
                ctx_x,
                ry,
                ctx_w,
                28.0,
                if ov_on { "Ovs: Unlimited" } else { "Ovs Cap: 4" },
                ov_on,
                theme::PRIMARY,
                theme::ON_PRIMARY,
            ) {
                MOD_UNLIMITED_OVERSEAS.store(!ov_on, Ordering::Relaxed);
                ui.status_msg = format!("IPL Unlimited Overseas -> {}", if !ov_on { "ON" } else { "OFF" });
            }
        } else {
            let fmt_lbl = match ui.intl_format {
                1 => "Format: Test",
                2 => "Format: ODI",
                3 => "Format: T20I",
                _ => "Format: All",
            };
            if c.md_pill(
                ctx_x,
                ry,
                ctx_w,
                28.0,
                fmt_lbl,
                ui.intl_format != 0,
                theme::SECONDARY,
                theme::ON_PRIMARY,
            ) {
                ui.intl_format = (ui.intl_format + 1) % 4;
                ui.scout_scroll = 0;
            }
        }
    }

    // ------------------------------------------------------------------
    // Row 3: Auto-Select Best Balanced 13 / 15 / 18 Member Squad
    // ------------------------------------------------------------------
    let r3y = ry + 34.0;
    c.text(px + 2.0, r3y + 6.0, FontStyle::Caption, "AUTO SQUAD:", theme::PRIMARY);
    let mut bx_sq = px + 88.0;
    for &(n, blbl) in &[(13usize, "Best 13"), (15usize, "Best 15"), (18usize, "Best 18")] {
        if c.md_pill(
            bx_sq,
            r3y,
            66.0,
            26.0,
            blbl,
            ui.scout_best_n == n,
            theme::PRIMARY,
            theme::ON_PRIMARY,
        ) {
            let (picked, summary) = pick_best_balanced_squad(
                &eval_raw_ptrs,
                n,
                ipl_mode,
                ui.intl_format,
                mode_team_ptr,
                ui.scout_src != 0,
            );
            let ptrs_picked: Vec<usize> = picked.iter().map(|r| r.ptr).collect();
            let loaded = load_custom_players_to_drawer(&ptrs_picked);
            ui.list_scroll = 0;
            if let Some(&first) = ptrs_picked.first() {
                ui.selected_player = first;
                ui.scout_selected = first;
            }
            ui.scout_best_n = n;
            ui.scout_best_picks = ptrs_picked;
            ui.scout_best_summary = summary.clone();
            ui.scout_scroll = 0;
            ui.status_msg = format!("Selected Best {} ({}) -> Loaded {} into Drawer", n, summary, loaded);
        }
        bx_sq += 72.0;
    }
    if ui.scout_best_n != 0 {
        if c.md_pill(bx_sq, r3y, 76.0, 26.0, "Show Pool", false, theme::SURFACE_HIGH, theme::TEXT_PRIMARY) {
            ui.scout_best_n = 0;
            ui.scout_best_picks.clear();
            ui.scout_scroll = 0;
        }
        bx_sq += 84.0;
        if !ui.scout_best_picks.is_empty() && mode_team_ptr > 0x10000 {
            if c.md_pill(bx_sq, r3y, 114.0, 26.0, "Pickup to Team", true, theme::SECONDARY, theme::ON_PRIMARY) {
                let added = crate::pickup_players_to_team(mode_team_ptr, &ui.scout_best_picks);
                let _ = load_team_squad_players(mode_team_ptr);
                let tname = my_teams_info
                    .iter()
                    .find(|t| t.ptr == mode_team_ptr)
                    .map(|t| t.name.as_str())
                    .unwrap_or("team");
                ui.status_msg = format!(
                    "Picked up +{} new players into {} ({} total in Best {})",
                    added,
                    tname,
                    ui.scout_best_picks.len(),
                    ui.scout_best_n
                );
            }
            bx_sq += 122.0;
        }
        let rem_w = (px + pw - bx_sq).max(60.0);
        let sum_clip = c.ellipsize(FontStyle::Caption, &ui.scout_best_summary, rem_w);
        c.text(bx_sq, r3y + 6.0, FontStyle::Caption, &sum_clip, theme::SECONDARY);
    } else if ui.scout_src == 3 && !all_db_teams.is_empty() {
        if c.md_pill(bx_sq, r3y, 38.0, 26.0, "<", false, theme::SURFACE_HIGH, theme::TEXT_PRIMARY) {
            ui.scout_team_idx = (ui.scout_team_idx + all_db_teams.len() - 1) % all_db_teams.len();
            ui.scout_scroll = 0;
        }
        let tlbl = c.ellipsize(FontStyle::Caption, &format!("{} ({} players)", loaded_team_name, raw_ptrs.len()), 204.0);
        c.text(bx_sq + 44.0, r3y + 6.0, FontStyle::Caption, &tlbl, theme::SECONDARY);
        if c.md_pill(bx_sq + 252.0, r3y, 38.0, 26.0, ">", false, theme::SURFACE_HIGH, theme::TEXT_PRIMARY) {
            ui.scout_team_idx = (ui.scout_team_idx + 1) % all_db_teams.len();
            ui.scout_scroll = 0;
        }
        // Team Skill Presets (rebalance any loaded team in 1 click!)
        let mut px_pre = bx_sq + 300.0;
        if px + pw > px_pre + 236.0 {
            for &(lbl, pct, bg, fg) in &[
                ("Team 90%", 90i32, theme::PRIMARY_CONTAINER, theme::ON_PRIMARY_CONTAINER),
                ("Team 75%", 75i32, theme::SECONDARY_CONTAINER, theme::ON_SECONDARY_CONTAINER),
                ("Weak 25%", 25i32, theme::ERROR_CONTAINER, theme::ON_ERROR_CONTAINER),
            ] {
                if c.md_pill(px_pre, r3y, 74.0, 26.0, lbl, false, bg, fg) {
                    for &p in &raw_ptrs {
                        if !player::has_player_snapshot(p) { player::save_player_snapshot(p); }
                        player::apply_team_preset_pct(p, pct);
                    }
                    ui.status_msg = format!("Applied {} skill preset to {} ({} players)", lbl, loaded_team_name, raw_ptrs.len());
                }
                px_pre += 80.0;
            }
        }
    } else if ipl_mode {
        let hint_w = (px + pw - bx_sq).max(80.0);
        let msg = if let Some(ref needs) = ipl_needs {
            if retain_view {
                format!("Retain {} • RTM {} • Go {}  |  {}", retain_cnt, rtm_cnt, letgo_cnt, needs.summary)
            } else if target_view {
                format!("Must Buy {}  |  {}", mustbuy_cnt, needs.summary)
            } else {
                needs.summary.clone()
            }
        } else {
            "IPL Retention & Auction Round Advisor".to_string()
        };
        let hclip = c.ellipsize(FontStyle::Caption, &msg, hint_w);
        c.text(bx_sq, r3y + 6.0, FontStyle::Caption, &hclip, if retain_view || target_view { theme::PRIMARY } else { theme::SECONDARY });
    } else {
        let hint_w = (px + pw - bx_sq).max(80.0);
        let hclip = c.ellipsize(FontStyle::Caption, "Auto-picks balanced WK, Bat, AR, Pace & Spin squad & loads to Drawer", hint_w);
        c.text(bx_sq, r3y + 6.0, FontStyle::Caption, &hclip, theme::TEXT_MUTED);
    }

    // ------------------------------------------------------------------
    // Table Header (Only 4 spacious columns!)
    // ------------------------------------------------------------------
    let hdr_y = r3y + 34.0;
    let col_verdict_w = 98.0;
    let col_verdict = px + pw - col_verdict_w - 10.0;
    let col_score = col_verdict - 54.0;
    let col_rating = col_score - 134.0;
    let col_name_w = (col_rating - px - 18.0).max(120.0);

    let list_hdr = if ui.scout_src == 0 && !screen_lists.is_empty() {
        format!("PLAYER ({})  •  {}", filtered.len(), screen_lists[ui.scout_tbl_idx].label)
    } else {
        format!("PLAYER ({})", filtered.len())
    };
    c.text(px + 10.0, hdr_y, FontStyle::Caption, &list_hdr, theme::TEXT_MUTED);
    c.text(col_rating, hdr_y, FontStyle::Caption, "SKILL (NOW -> PEAK)", theme::SECONDARY);
    c.text(col_score, hdr_y, FontStyle::Caption, if retain_view || target_view { "FIT" } else { "SCORE" }, theme::PRIMARY);
    c.text(col_verdict, hdr_y, FontStyle::Caption, if retain_view { "RETAIN?" } else if target_view { "TARGET" } else { "PICK" }, theme::TEXT_MUTED);

    let detail_h = 108.0;
    let detail_y = y + h - detail_h - 10.0;
    let list_top = hdr_y + 20.0;
    let list_h = (detail_y - 10.0 - list_top).max(80.0);
    let row_pitch = 42.0;
    let max_rows = (list_h / row_pitch).floor().max(1.0) as usize;

    if scroll > 0 && ui.scout_scroll > 0 {
        ui.scout_scroll = ui.scout_scroll.saturating_sub(scroll as usize);
    } else if scroll < 0 && ui.scout_scroll + max_rows < filtered.len() {
        ui.scout_scroll = (ui.scout_scroll + (-scroll) as usize).min(filtered.len().saturating_sub(max_rows));
    }
    if ui.scout_scroll > filtered.len().saturating_sub(max_rows) {
        ui.scout_scroll = filtered.len().saturating_sub(max_rows);
    }

    if !filtered.is_empty() && !filtered.iter().any(|r| r.ptr == ui.scout_selected) {
        ui.scout_selected = filtered[0].ptr;
    }

    if filtered.is_empty() {
        c.rounded_rect(px, list_top + 6.0, pw, 128.0, 12.0, theme::SURFACE_CONTAINER);
        c.rounded_outline(px, list_top + 6.0, pw, 128.0, 12.0, 1.0, theme::OUTLINE_SUBTLE);
        if ui.scout_src == 0 && total_screen_players == 0 {
            c.text(
                px + 18.0,
                list_top + 22.0,
                FontStyle::Subtitle,
                "Open your Squad or Selection screen in-game once",
                if ipl_mode { theme::TERTIARY } else { theme::SECONDARY },
            );
            c.text(
                px + 18.0,
                list_top + 52.0,
                FontStyle::Body,
                "Any players shown on that screen will appear here automatically.",
                theme::TEXT_PRIMARY,
            );
            c.text(
                px + 18.0,
                list_top + 82.0,
                FontStyle::Body,
                if ipl_mode {
                    "Or click 'IPL Pool' above to browse Indian & Overseas players right now."
                } else {
                    "Or click 'Nation Pool' above to browse all eligible national players right now."
                },
                theme::PRIMARY,
            );
        } else {
            c.text(px + 18.0, list_top + 28.0, FontStyle::Subtitle, "No players match this filter", theme::TEXT_PRIMARY);
            c.text(px + 18.0, list_top + 58.0, FontStyle::Body, "Click 'All' above to see every player.", theme::TEXT_SECONDARY);
        }
    } else {
        for (idx, r) in filtered.iter().skip(ui.scout_scroll).take(max_rows).enumerate() {
            let ry_row = list_top + (idx as f32) * row_pitch;
            let row_h = row_pitch - 5.0;
            let selected = r.ptr == ui.scout_selected;
            let hov = c.hovered(px, ry_row, pw - 10.0, row_h);

            let bg = if selected {
                if ipl_mode { theme::TERTIARY_CONTAINER } else { theme::SECONDARY_CONTAINER }
            } else if hov {
                theme::SURFACE_HIGH
            } else {
                theme::SURFACE_CONTAINER
            };
            c.rounded_rect(px, ry_row, pw - 10.0, row_h, 9.0, bg);
            if selected {
                c.rounded_outline(
                    px,
                    ry_row,
                    pw - 10.0,
                    row_h,
                    9.0,
                    1.2,
                    if ipl_mode { theme::TERTIARY } else { theme::SECONDARY },
                );
            }
            if c.mouse_clicked && hov {
                ui.scout_selected = r.ptr;
            }

            let adv = advice_map.get(&r.ptr);
            let disp_name = if ipl_mode {
                let mine = if adv.map_or(false, |a| a.in_my_squad) { " • MINE" } else { "" };
                format!("{}  [{}]{}", r.name, if r.is_overseas { "OVS" } else { "IND" }, mine)
            } else {
                r.name.clone()
            };
            let name_col = if selected {
                if ipl_mode { theme::ON_TERTIARY_CONTAINER } else { theme::ON_SECONDARY_CONTAINER }
            } else if r.injured {
                theme::ERROR
            } else {
                theme::TEXT_PRIMARY
            };
            let nm = c.ellipsize(FontStyle::Body, &disp_name, col_name_w);
            c.text(px + 12.0, ry_row + 3.0, FontStyle::Body, &nm, name_col);

            let sub = if let Some(a) = adv {
                if retain_view || target_view {
                    format!("{}y • {} • {}", r.age, a.role_bucket, a.reason)
                } else {
                    format!("Age {}  •  {}", r.age, r.role_label)
                }
            } else {
                format!("Age {}  •  {}", r.age, r.role_label)
            };
            let sub_clip = c.ellipsize(FontStyle::Caption, &sub, col_name_w);
            c.text(px + 12.0, ry_row + 20.0, FontStyle::Caption, &sub_clip, theme::TEXT_SECONDARY);

            // Clean single skill readout relevant to role
            let skill_txt = if r.is_ar {
                format!("Bat {}  •  Bowl {}", r.bat_peak, r.bowl_peak)
            } else if r.is_bowl {
                format!("Bowl {} -> {}", r.bowl_cur, r.bowl_peak)
            } else {
                format!("Bat {} -> {}", r.bat_cur, r.bat_peak)
            };
            c.text(col_rating, ry_row + 10.0, FontStyle::Label, &skill_txt, theme::TEXT_PRIMARY);

            let score_val = if let Some(a) = adv {
                if retain_view || target_view { a.fit_score } else { r.invest_score }
            } else {
                r.invest_score
            };
            c.text(col_score, ry_row + 9.0, FontStyle::Subtitle, &format!("{}", score_val), theme::PRIMARY);

            let badge_txt = if let Some(a) = adv {
                if retain_view || target_view { a.action } else { r.verdict }
            } else {
                r.verdict
            };
            let (v_bg, v_fg) = match badge_txt {
                "RETAIN" | "MUST BUY" | "WONDERKID" | "LOCAL GEM" | "MARQUEE" => (theme::PRIMARY, theme::ON_PRIMARY),
                "TARGET" | "XI LOCK" | "STEAL BUY" => (theme::SECONDARY_CONTAINER, theme::ON_SECONDARY_CONTAINER),
                "RTM / BID" | "VALUE" | "CALL UP!" | "XI STARTER" => (theme::TERTIARY_CONTAINER, theme::ON_TERTIARY_CONTAINER),
                "LET GO" | "SKIP" | "DROP" | "SKIP OVS" | "INELIG" => (theme::ERROR_CONTAINER, theme::ON_ERROR_CONTAINER),
                _ => (theme::SURFACE_HIGH, theme::TEXT_SECONDARY),
            };
            c.rounded_rect(col_verdict, ry_row + 6.0, col_verdict_w, row_h - 12.0, 7.0, v_bg);
            c.text_centered(col_verdict, ry_row + 6.0, col_verdict_w, row_h - 12.0, FontStyle::Caption, badge_txt, v_fg);
        }

        // Scrollbar indicator
        if filtered.len() > max_rows {
            let track_x = px + pw - 5.0;
            let track_h = list_h - 2.0;
            c.rounded_rect(track_x, list_top, 4.0, track_h, 2.0, theme::SURFACE_CONTAINER);
            let thumb_h = ((max_rows as f32 / filtered.len() as f32) * track_h).clamp(24.0, track_h);
            let max_scr = filtered.len().saturating_sub(max_rows).max(1) as f32;
            let thumb_y = list_top + (ui.scout_scroll as f32 / max_scr) * (track_h - thumb_h);
            c.rounded_rect(track_x, thumb_y, 4.0, thumb_h, 2.0, if ipl_mode { theme::TERTIARY } else { theme::SECONDARY });
        }
    }

    // ------------------------------------------------------------------
    // Obsidian Player Benchmark & Compare Card
    // ------------------------------------------------------------------
    c.rounded_rect(px, detail_y, pw, detail_h, 12.0, theme::SURFACE_CARD);
    c.rounded_outline(
        px,
        detail_y,
        pw,
        detail_h,
        12.0,
        1.1,
        if ipl_mode { theme::TERTIARY } else { theme::PRIMARY },
    );

    if let Some(sel) = filtered.iter().find(|r| r.ptr == ui.scout_selected) {
        let cmp_rep = if ui.scout_compare_ptr != 0 && ui.scout_compare_ptr != sel.ptr {
            evaluate_scout_list(&[ui.scout_compare_ptr], ipl_mode, ui.intl_format, mode_team_ptr)
                .into_iter()
                .next()
        } else {
            None
        };
        let head = if let Some(ref cp) = cmp_rep {
            format!(
                "{} ({}y, Bat {} / Bwl {})   vs   {} ({}y, Bat {} / Bwl {})",
                sel.name, sel.age, sel.bat_cur, sel.bowl_cur,
                cp.name, cp.age, cp.bat_cur, cp.bowl_cur
            )
        } else {
            let worth_str = if ipl_mode {
                let w_val = advice_map.get(&sel.ptr).map(|a| a.worth).unwrap_or(0);
                if w_val >= 1_000_000 {
                    format!("  •  Worth {:.2}M", w_val as f32 / 1_000_000.0)
                } else if w_val >= 1_000 {
                    format!("  •  Worth {}k", w_val / 1_000)
                } else if w_val > 0 {
                    format!("  •  Worth {}", w_val)
                } else {
                    String::new()
                }
            } else {
                String::new()
            };
            format!(
                "{}  •  {} ({} yrs)  •  Fit {}%  •  Form {}/{}%{}{}",
                sel.name, sel.role_label, sel.age, sel.fit_pct, sel.bat_form, sel.bowl_form,
                worth_str,
                if sel.injured { "  •  INJURED" } else { "" }
            )
        };
        let h_clip = c.ellipsize(FontStyle::Subtitle, &head, pw - 28.0);
        c.text(px + 14.0, detail_y + 9.0, FontStyle::Subtitle, &h_clip, theme::TEXT_PRIMARY);

        // Dual-layer Starting → Peak vs 100% Max Benchmark bars (3 clean columns!)
        let bar_y = detail_y + 36.0;
        let field_pct = player::get_stat_pct(sel.ptr, player::OFF_FIELDING);
        let bw3 = (pw - 56.0) / 3.0;
        c.draw_benchmark_bar(px + 14.0, bar_y, bw3, "Bat Skill", sel.bat_cur, sel.bat_peak, 100, theme::PRIMARY);
        c.draw_benchmark_bar(px + 28.0 + bw3, bar_y, bw3, "Bowl Skill", sel.bowl_cur, sel.bowl_peak, 100, theme::SECONDARY);
        c.draw_benchmark_bar(px + 42.0 + bw3 * 2.0, bar_y, bw3, "Fielding", field_pct, field_pct, 100, theme::TERTIARY);

        // Inline Quick-Tweak + Compare + Snapshot Pills
        let ty = detail_y + 70.0;
        let mut tx = px + 14.0;
        if c.md_pill(tx, ty, 74.0, 26.0, "Bat +10%", false, theme::PRIMARY_CONTAINER, theme::ON_PRIMARY_CONTAINER) {
            if !player::has_player_snapshot(sel.ptr) { player::save_player_snapshot(sel.ptr); }
            let cur = player::get_stat_pct(sel.ptr, player::OFF_BAT_ABILITY);
            player::set_stat_pct(sel.ptr, player::OFF_BAT_ABILITY, (cur + 10).min(1600), 1600);
            ui.status_msg = format!("{} Bat Skill → {}%", sel.name, (cur + 10).min(1600));
        }
        tx += 80.0;
        if c.md_pill(tx, ty, 74.0, 26.0, "Bat 100%", false, theme::PRIMARY_CONTAINER, theme::ON_PRIMARY_CONTAINER) {
            if !player::has_player_snapshot(sel.ptr) { player::save_player_snapshot(sel.ptr); }
            player::set_stat_pct(sel.ptr, player::OFF_BAT_ABILITY, 100, 1600);
            ui.status_msg = format!("{} Bat Skill → 100%", sel.name);
        }
        tx += 80.0;
        if c.md_pill(tx, ty, 80.0, 26.0, "Bowl +10%", false, theme::SECONDARY_CONTAINER, theme::ON_SECONDARY_CONTAINER) {
            if !player::has_player_snapshot(sel.ptr) { player::save_player_snapshot(sel.ptr); }
            let cur = player::get_stat_pct(sel.ptr, player::OFF_BOWL_ABILITY);
            player::set_stat_pct(sel.ptr, player::OFF_BOWL_ABILITY, (cur + 10).min(1600), 1600);
            ui.status_msg = format!("{} Bowl Skill → {}%", sel.name, (cur + 10).min(1600));
        }
        tx += 86.0;
        if c.md_pill(tx, ty, 80.0, 26.0, "Bowl 100%", false, theme::SECONDARY_CONTAINER, theme::ON_SECONDARY_CONTAINER) {
            if !player::has_player_snapshot(sel.ptr) { player::save_player_snapshot(sel.ptr); }
            player::set_stat_pct(sel.ptr, player::OFF_BOWL_ABILITY, 100, 1600);
            ui.status_msg = format!("{} Bowl Skill → 100%", sel.name);
        }
        tx += 86.0;
        let is_pinned = ui.scout_compare_ptr == sel.ptr;
        if c.md_pill(
            tx, ty, 84.0, 26.0,
            if is_pinned { "Unpin Cmp" } else { "Pin Compare" },
            is_pinned,
            theme::SURFACE_HIGH, theme::TEXT_PRIMARY,
        ) {
            ui.scout_compare_ptr = if is_pinned { 0 } else { sel.ptr };
            ui.status_msg = if is_pinned { "Cleared compare slot".into() } else { format!("Pinned {} — click another player to compare!", sel.name) };
        }
        tx += 90.0;
        let has_snap = player::has_player_snapshot(sel.ptr);
        if c.md_pill(
            tx, ty, 78.0, 26.0,
            if has_snap { "Restore" } else { "Max Form" },
            has_snap,
            if has_snap { theme::TERTIARY_CONTAINER } else { theme::PRIMARY_CONTAINER },
            if has_snap { theme::ON_TERTIARY_CONTAINER } else { theme::ON_PRIMARY_CONTAINER },
        ) {
            if has_snap {
                player::restore_player_snapshot(sel.ptr);
                ui.status_msg = format!("Restored {} to pre-edit snapshot!", sel.name);
            } else {
                player::set_form_pct(sel.ptr, player::OFF_BAT_FORM, 100);
                player::set_form_pct(sel.ptr, player::OFF_BOWL_FORM, 100);
                player::heal_player(sel.ptr);
                ui.status_msg = format!("Set 100% Form & Healed {}", sel.name);
            }
        }
        if c.md_pill(px + pw - 108.0, ty, 94.0, 26.0, "Full Edit →", true, theme::PRIMARY, theme::ON_PRIMARY) {
            player::with_registry(|reg| {
                reg.record_player(sel.ptr, Some(sel.name.clone()));
            });
            ui.selected_player = sel.ptr;
            ui.tab = Tab::StatsForm;
            ui.status_msg = format!("Selected {} in Editor", sel.name);
        }
    } else {
        c.text(
            px + 14.0,
            detail_y + 18.0,
            FontStyle::Subtitle,
            "Click any player above to see their details",
            theme::TEXT_PRIMARY,
        );
        c.text(
            px + 14.0,
            detail_y + 46.0,
            FontStyle::Body,
            "Higher Score = better young talent & peak potential for your team.",
            theme::TEXT_SECONDARY,
        );
    }
}

// --------------------------------------------------------------------------
// Tab 5: Auto Training Mode, Unlimited Sessions & Nuanced Player Planner
// --------------------------------------------------------------------------
unsafe fn draw_tab_training(
    c: &GlCanvas,
    ui: &mut UiState,
    my_teams_info: &[player::TeamInfo],
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    scroll: i32,
) {
    let px = x + 18.0;
    let pw = w - 36.0;
    let py = y + 14.0;

    let team_ptr = if ui.selected_team != 0 {
        ui.selected_team
    } else {
        my_teams_info.first().map(|t| t.ptr).unwrap_or(0)
    };
    let team_name = my_teams_info
        .iter()
        .find(|t| t.ptr == team_ptr)
        .map(|t| t.name.as_str())
        .unwrap_or("No Active Team");

    // Row 1: Two clean switches — Auto Training Mode & Unlimited Training
    let sw_w = (pw - 12.0) * 0.5;
    let auto_on = MOD_AUTO_TRAINING.load(Ordering::Relaxed);
    if c.md_switch(
        px,
        py,
        sw_w,
        48.0,
        auto_on,
        "Auto Training Mode",
        "Respects game limits unless Unlimited is ON",
    ) {
        let next = !auto_on;
        MOD_AUTO_TRAINING.store(next, Ordering::Relaxed);
        if next && team_ptr != 0 {
            let st = MOD_TRAINING_STYLE.load(Ordering::Relaxed);
            let n = apply_auto_training(team_ptr, st);
            ui.status_msg = format!("Auto Training ON — assigned nuanced plans to {} players!", n);
        } else {
            ui.status_msg = format!("Auto Training Mode -> {}", if next { "ON" } else { "OFF" });
        }
    }

    let unlim_on = MOD_UNLIMITED_TRAINING.load(Ordering::Relaxed);
    if c.md_switch(
        px + sw_w + 12.0,
        py,
        sw_w,
        48.0,
        unlim_on,
        "Unlimited Training Sessions",
        "Train all players (OFF = follow game session caps)",
    ) {
        let next = !unlim_on;
        MOD_UNLIMITED_TRAINING.store(next, Ordering::Relaxed);
        if next && team_ptr != 0 {
            ensure_unlimited_training_sessions(team_ptr);
        } else if team_ptr != 0 && MOD_AUTO_TRAINING.load(Ordering::Relaxed) {
            let st = MOD_TRAINING_STYLE.load(Ordering::Relaxed);
            let _ = apply_auto_training(team_ptr, st);
        }
        ui.status_msg = format!("Unlimited Training -> {}", if next { "ON" } else { "OFF (Game Limits)" });
    }

    // Row 2: Nuanced Training Style Pills + Fit-First Toggle + Apply + Run Session Now
    let sy = py + 58.0;
    let style = MOD_TRAINING_STYLE.load(Ordering::Relaxed);
    let styles: [(u8, &str, f32); 4] = [
        (0, "Balanced", 76.0),
        (1, "Youth Pot", 80.0),
        (2, "Match Prep", 82.0),
        (3, "T20 / IPL", 74.0),
    ];
    let mut sx = px;
    for (sid, slbl, sw) in &styles {
        if c.md_pill(
            sx,
            sy,
            *sw,
            28.0,
            slbl,
            style == *sid,
            theme::SECONDARY_CONTAINER,
            theme::ON_SECONDARY_CONTAINER,
        ) {
            MOD_TRAINING_STYLE.store(*sid, Ordering::Relaxed);
            if MOD_AUTO_TRAINING.load(Ordering::Relaxed) && team_ptr != 0 {
                let n = apply_auto_training(team_ptr, *sid);
                ui.status_msg = format!("Updated {} players to '{}' training style!", n, slbl);
            }
        }
        sx += sw + 5.0;
    }

    let fit_first = MOD_AUTO_TRAIN_FIT_FIRST.load(Ordering::Relaxed);
    if c.md_pill(
        sx + 2.0,
        sy,
        96.0,
        28.0,
        if fit_first { "Fit First: ON" } else { "Fit First: OFF" },
        fit_first,
        theme::PRIMARY_CONTAINER,
        theme::ON_PRIMARY_CONTAINER,
    ) {
        MOD_AUTO_TRAIN_FIT_FIRST.store(!fit_first, Ordering::Relaxed);
        if MOD_AUTO_TRAINING.load(Ordering::Relaxed) && team_ptr != 0 {
            let n = apply_auto_training(team_ptr, style);
            ui.status_msg = format!("Best-Fitness priority -> {} ({} assigned)", if !fit_first { "ON" } else { "OFF" }, n);
        }
    }

    if c.md_pill(
        px + pw - 208.0,
        sy,
        90.0,
        28.0,
        "Apply Auto",
        false,
        theme::TERTIARY_CONTAINER,
        theme::ON_TERTIARY_CONTAINER,
    ) {
        if team_ptr != 0 {
            let n = apply_auto_training(team_ptr, style);
            ui.status_msg = format!("Assigned nuanced training plans to {} players!", n);
        }
    }
    if c.md_pill(
        px + pw - 112.0,
        sy,
        112.0,
        28.0,
        "Train Now (+Step)",
        true,
        theme::PRIMARY,
        theme::ON_PRIMARY,
    ) {
        if team_ptr != 0 {
            let n = run_nuanced_training_session(team_ptr, style);
            ui.status_msg = format!("Trained {} players according to their nuanced plans!", n);
        }
    }

    // Squad Training Plan List
    let hdr_y = sy + 38.0;
    let plans = if team_ptr != 0 {
        get_squad_training_plans(team_ptr, style)
    } else {
        Vec::new()
    };
    let (rem_c, rem_f, rem_p) = get_staff_session_limits(team_ptr);
    let lim_str = if unlim_on {
        "UNLIMITED".to_string()
    } else {
        format!("Slots Left: Coach {} • Field {} • Physio {}", rem_c, rem_f, rem_p)
    };

    let col_act_w = 104.0;
    let col_act = px + pw - col_act_w - 10.0;
    let col_reason = col_act - 178.0;
    let col_name_w = (col_reason - px - 16.0).max(120.0);

    c.text(
        px + 10.0,
        hdr_y,
        FontStyle::Caption,
        &format!("SQUAD ({})  •  {}  •  {}", team_name, plans.len(), lim_str),
        theme::TEXT_MUTED,
    );
    c.text(col_reason, hdr_y, FontStyle::Caption, "NUANCED REASON", theme::SECONDARY);
    c.text(col_act, hdr_y, FontStyle::Caption, "ASSIGNED (CLICK)", theme::PRIMARY);

    let list_top = hdr_y + 20.0;
    let list_h = (y + h - 14.0 - list_top).max(80.0);
    let row_pitch = 40.0;
    let max_rows = (list_h / row_pitch).floor().max(1.0) as usize;

    if scroll > 0 && ui.train_scroll > 0 {
        ui.train_scroll = ui.train_scroll.saturating_sub(scroll as usize);
    } else if scroll < 0 && ui.train_scroll + max_rows < plans.len() {
        ui.train_scroll = (ui.train_scroll + (-scroll) as usize).min(plans.len().saturating_sub(max_rows));
    }
    if ui.train_scroll > plans.len().saturating_sub(max_rows) {
        ui.train_scroll = plans.len().saturating_sub(max_rows);
    }

    if plans.is_empty() {
        c.rounded_rect(px, list_top + 6.0, pw, 110.0, 12.0, theme::SURFACE_CONTAINER);
        c.rounded_outline(px, list_top + 6.0, pw, 110.0, 12.0, 1.0, theme::OUTLINE_SUBTLE);
        c.text(px + 18.0, list_top + 26.0, FontStyle::Subtitle, "No Squad Loaded", theme::TEXT_PRIMARY);
        c.text(
            px + 18.0,
            list_top + 56.0,
            FontStyle::Body,
            "Load a career save first, then turn on Auto Training or Unlimited Training above.",
            theme::TEXT_SECONDARY,
        );
    } else {
        for (idx, p) in plans.iter().skip(ui.train_scroll).take(max_rows).enumerate() {
            let ry_row = list_top + (idx as f32) * row_pitch;
            let row_h = row_pitch - 4.0;
            c.rounded_rect(px, ry_row, pw - 10.0, row_h, 8.0, theme::SURFACE_CONTAINER);

            let nm = c.ellipsize(FontStyle::Body, &p.name, col_name_w);
            c.text(px + 12.0, ry_row + 3.0, FontStyle::Body, &nm, theme::TEXT_PRIMARY);
            let sub = format!("{}y {}  •  Bat {} Bwl {} Fit {}%", p.age, p.role_label, p.bat_cur, p.bowl_cur, p.fit_pct);
            let sub_clip = c.ellipsize(FontStyle::Caption, &sub, col_name_w);
            c.text(px + 12.0, ry_row + 19.0, FontStyle::Caption, &sub_clip, theme::TEXT_SECONDARY);

            let r_clip = c.ellipsize(FontStyle::Caption, &p.reason, 166.0);
            c.text(col_reason, ry_row + 11.0, FontStyle::Caption, &r_clip, theme::SECONDARY);

            let eff = if p.active_kind != player::TrainingKind::None {
                p.active_kind
            } else {
                player::TrainingKind::None
            };
            let (p_bg, p_fg) = match eff {
                player::TrainingKind::None => (theme::SURFACE_HIGH, theme::TEXT_MUTED),
                player::TrainingKind::Physio => (theme::ERROR_CONTAINER, theme::ON_ERROR_CONTAINER),
                player::TrainingKind::Fielding | player::TrainingKind::Wicketkeeping => {
                    (theme::TERTIARY_CONTAINER, theme::ON_TERTIARY_CONTAINER)
                }
                player::TrainingKind::BatGeneral | player::TrainingKind::BatTechnique => {
                    (theme::PRIMARY_CONTAINER, theme::ON_PRIMARY_CONTAINER)
                }
                player::TrainingKind::BowlGeneral | player::TrainingKind::BowlTechnique => {
                    (theme::SECONDARY_CONTAINER, theme::ON_SECONDARY_CONTAINER)
                }
            };
            if c.md_pill(
                col_act,
                ry_row + 5.0,
                col_act_w,
                row_h - 10.0,
                eff.label(),
                true,
                p_bg,
                p_fg,
            ) {
                let next_k = eff.next();
                assign_player_training(team_ptr, p.ptr, next_k);
                ui.status_msg = format!("{} training -> {}", p.name, next_k.label());
            }
        }

        if plans.len() > max_rows {
            let track_x = px + pw - 5.0;
            let track_h = list_h - 2.0;
            c.rounded_rect(track_x, list_top, 4.0, track_h, 2.0, theme::SURFACE_CONTAINER);
            let thumb_h = ((max_rows as f32 / plans.len() as f32) * track_h).clamp(24.0, track_h);
            let max_scr = plans.len().saturating_sub(max_rows).max(1) as f32;
            let thumb_y = list_top + (ui.train_scroll as f32 / max_scr) * (track_h - thumb_h);
            c.rounded_rect(track_x, thumb_y, 4.0, thumb_h, 2.0, theme::PRIMARY);
        }
    }
}

// --------------------------------------------------------------------------
// Tab 9: Multi-Year Scorecard, Tournament & Trophy Logger
// --------------------------------------------------------------------------
unsafe fn draw_tab_logger(
    c: &GlCanvas,
    ui: &mut UiState,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    scroll: i32,
) {
    let px = x + 18.0;
    let pw = w - 36.0;
    let py = y + 14.0;

    let sw_w = (pw - 12.0) * 0.5;
    let log_on = MOD_LOGGER_ENABLED.load(Ordering::Relaxed);
    if c.md_switch(
        px,
        py,
        sw_w,
        48.0,
        log_on,
        "Auto-Log Matches & Trophies",
        "Saves multi-year JSON, CSV & Markdown scorecards",
    ) {
        let next = !log_on;
        MOD_LOGGER_ENABLED.store(next, Ordering::Relaxed);
        let my_only_now = MOD_LOGGER_MY_ONLY.load(Ordering::Relaxed);
        logger::save_config_flags(next, my_only_now);
        if next {
            let (nm, nt) = logger::scan_and_log_all(my_only_now);
            ui.status_msg = format!("Career Logger ON (saved) — synced +{} matches & +{} trophies", nm, nt);
        } else {
            ui.status_msg = "Career Logger -> OFF (saved)".into();
        }
    }

    let my_only = MOD_LOGGER_MY_ONLY.load(Ordering::Relaxed);
    if c.md_switch(
        px + sw_w + 12.0,
        py,
        sw_w,
        48.0,
        my_only,
        "My Managed Teams Only",
        "OFF = log major tournaments & all series matches too",
    ) {
        let next = !my_only;
        MOD_LOGGER_MY_ONLY.store(next, Ordering::Relaxed);
        logger::save_config_flags(MOD_LOGGER_ENABLED.load(Ordering::Relaxed), next);
        ui.status_msg = format!(
            "Logger Scope -> {} (saved)",
            if next { "My Teams Only" } else { "All Matches & Major Tournaments" }
        );
    }

    // Action Bar
    let ay = py + 58.0;
    if c.md_pill(px, ay, 174.0, 30.0, "Scan & Log Season Now", true, theme::PRIMARY, theme::ON_PRIMARY) {
        let (nm, nt) = logger::scan_and_log_all(MOD_LOGGER_MY_ONLY.load(Ordering::Relaxed));
        ui.status_msg = format!("Logged +{} new matches & +{} trophies to cc26_logs/", nm, nt);
    }

    let summary = logger::get_summary();
    if c.md_pill(px + 184.0, ay, 138.0, 30.0, "Open Log Folder", false, theme::SECONDARY_CONTAINER, theme::ON_SECONDARY_CONTAINER) {
        let _ = std::fs::create_dir_all(&summary.log_dir);
        let _ = std::process::Command::new("explorer").arg(&summary.log_dir).spawn();
        ui.status_msg = format!("Opened {}", summary.log_dir);
    }

    let stat_txt = c.ellipsize(FontStyle::Caption, &summary.last_status, (pw - 336.0).max(80.0));
    c.text(px + 334.0, ay + 8.0, FontStyle::Caption, &stat_txt, theme::SECONDARY);

    // 4 Hero KPI Cards (Obsidian Telemetry Pro)
    let my_y = ay + 40.0;
    let tw = (pw - 36.0) / 4.0;
    c.draw_kpi_card(px, my_y, tw, 60.0, "MATCHES LOGGED", &format!("{}", summary.matches_logged), theme::PRIMARY);
    c.draw_kpi_card(px + tw + 12.0, my_y, tw, 60.0, "PLAYERS TRACKED", &format!("{}", summary.players_tracked), theme::SECONDARY);
    c.draw_kpi_card(px + (tw + 12.0) * 2.0, my_y, tw, 60.0, "YEARS TRACKED", &format!("{}", summary.years_count), theme::PRIMARY);
    c.draw_kpi_card(px + (tw + 12.0) * 3.0, my_y, tw, 60.0, "TROPHIES / CUPS", &format!("{}", summary.trophies_logged), theme::TERTIARY);

    // Folder Structure Overview Card
    let fy = my_y + 66.0;
    c.rounded_rect(px, fy, pw, 88.0, 10.0, theme::SURFACE_CONTAINER);
    c.rounded_outline(px, fy, pw, 88.0, 10.0, 1.0, theme::OUTLINE_SUBTLE);
    let path_clip = c.ellipsize(FontStyle::Caption, &format!("Folder: {}", summary.log_dir), pw - 24.0);
    c.text(px + 12.0, fy + 8.0, FontStyle::Caption, &path_clip, theme::PRIMARY);
    let line1 = c.ellipsize(
        FontStyle::Caption,
        "Datasets: matches_master.csv • matches_my_team.csv • players_career_master.csv • trophies_master.json",
        pw - 24.0,
    );
    c.text(px + 12.0, fy + 30.0, FontStyle::Caption, &line1, theme::TEXT_PRIMARY);
    let line2 = c.ellipsize(
        FontStyle::Caption,
        "Stories: players/<id_name>/story.md + match_log.csv (Dom/Fran/Intl, Growth/Drops, Dismissals & Wkts)",
        pw - 24.0,
    );
    c.text(px + 12.0, fy + 52.0, FontStyle::Caption, &line2, theme::TEXT_SECONDARY);

    // Recent Logged Matches Preview
    let list_hdr = fy + 94.0;
    let recent: Vec<(String, String, String, String, bool)> = logger::with_logger(|st| {
        st.matches
            .iter()
            .rev()
            .take(60)
            .map(|m| {
                (
                    m.date_str.clone(),
                    m.competition.clone(),
                    m.result_summary.clone(),
                    m.top_scorer.clone(),
                    m.my_team_involved,
                )
            })
            .collect()
    });
    c.text(
        px + 6.0,
        list_hdr,
        FontStyle::Caption,
        &format!("RECENT SCORECARDS LOGGED THIS SESSION ({})", recent.len()),
        theme::TEXT_MUTED,
    );

    let list_top = list_hdr + 20.0;
    let list_h = (y + h - 14.0 - list_top).max(60.0);
    let row_pitch = 38.0;
    let max_rows = (list_h / row_pitch).floor().max(1.0) as usize;

    if scroll > 0 && ui.logger_scroll > 0 {
        ui.logger_scroll = ui.logger_scroll.saturating_sub(scroll as usize);
    } else if scroll < 0 && ui.logger_scroll + max_rows < recent.len() {
        ui.logger_scroll = (ui.logger_scroll + (-scroll) as usize).min(recent.len().saturating_sub(max_rows));
    }
    if ui.logger_scroll > recent.len().saturating_sub(max_rows) {
        ui.logger_scroll = recent.len().saturating_sub(max_rows);
    }

    if recent.is_empty() {
        c.rounded_rect(px, list_top + 4.0, pw, 72.0, 10.0, theme::SURFACE_CONTAINER);
        c.text(px + 14.0, list_top + 16.0, FontStyle::Body, "No new matches logged yet in this session.", theme::TEXT_PRIMARY);
        c.text(px + 14.0, list_top + 42.0, FontStyle::Caption, "Turn ON Auto-Log above or click 'Scan & Log Season Now' after playing any match.", theme::TEXT_SECONDARY);
    } else {
        for (idx, (dt, comp, res_str, top_bat, is_mine)) in recent.iter().skip(ui.logger_scroll).take(max_rows).enumerate() {
            let ry_row = list_top + (idx as f32) * row_pitch;
            let rh = row_pitch - 4.0;
            c.rounded_rect(px, ry_row, pw - 8.0, rh, 8.0, theme::SURFACE_CONTAINER);
            let title_line = format!("{}  •  {}  {}", dt, comp, if *is_mine { "[MY TEAM]" } else { "" });
            let t_clip = c.ellipsize(FontStyle::Caption, &title_line, pw * 0.55);
            c.text(px + 10.0, ry_row + 3.0, FontStyle::Caption, &t_clip, if *is_mine { theme::PRIMARY } else { theme::SECONDARY });
            let r_clip = c.ellipsize(FontStyle::Caption, res_str, pw - 24.0);
            c.text(px + 10.0, ry_row + 18.0, FontStyle::Caption, &r_clip, theme::TEXT_PRIMARY);
            if !top_bat.is_empty() {
                let tb = c.ellipsize(FontStyle::Caption, top_bat, pw * 0.38);
                c.text(px + pw * 0.60, ry_row + 3.0, FontStyle::Caption, &tb, theme::TEXT_MUTED);
            }
        }
    }
}

// --------------------------------------------------------------------------
// Tab 10: Multi-Year Future AI Holiday Simulator + Compact Live HUD
// --------------------------------------------------------------------------
unsafe fn draw_tab_ai_sim(
    c: &GlCanvas,
    ui: &mut UiState,
    x: f32,
    y: f32,
    w: f32,
    _h: f32,
) {
    let snap = sim::get_snapshot();
    let px = x + 18.0;
    let pw = w - 36.0;
    let py = y + 14.0;

    // 4 Hero KPI Cards
    let kw = (pw - 36.0) / 4.0;
    c.draw_kpi_card(px, py, kw, 62.0, "CURRENT SEASON", &format!("{}", snap.current_year), theme::PRIMARY);
    c.draw_kpi_card(
        px + kw + 12.0,
        py,
        kw,
        62.0,
        "TARGET SEASON",
        &format!("{}", if snap.active { snap.target_year } else { snap.current_year + ui.sim_years }),
        if snap.active { theme::TERTIARY } else { theme::SECONDARY },
    );
    c.draw_kpi_card(
        px + (kw + 12.0) * 2.0,
        py,
        kw,
        62.0,
        "GAME DATE / DAY",
        &format!("Day {}", snap.current_day),
        theme::PRIMARY,
    );
    c.draw_kpi_card(
        px + (kw + 12.0) * 3.0,
        py,
        kw,
        62.0,
        "MATCHES AI-PLAYED",
        &format!("{}", snap.matches_skipped),
        theme::TERTIARY,
    );

    // Horizon Picker Bar (+1, +2, +3, +5, +10, -1, +1)
    let hy = py + 76.0;
    c.rounded_rect(px, hy, pw, 72.0, 12.0, theme::SURFACE_CONTAINER);
    c.rounded_outline(px, hy, pw, 72.0, 12.0, 1.0, theme::OUTLINE_SUBTLE);
    c.text(
        px + 14.0,
        hy + 8.0,
        FontStyle::Subtitle,
        &format!("Simulate Future Years: +{} Season{} (Until {})", ui.sim_years, if ui.sim_years == 1 { "" } else { "s" }, snap.current_year + ui.sim_years),
        theme::TEXT_PRIMARY,
    );

    let mut bx = px + 14.0;
    let by_p = hy + 34.0;
    for &(yrs, lbl) in &[(1, "+1 Yr"), (2, "+2 Yrs"), (3, "+3 Yrs"), (5, "+5 Yrs"), (10, "+10 Yrs"), (20, "+20 Yrs")] {
        let act = ui.sim_years == yrs;
        if c.md_pill(bx, by_p, 68.0, 28.0, lbl, act, theme::PRIMARY_CONTAINER, theme::ON_PRIMARY_CONTAINER) && !snap.active {
            ui.sim_years = yrs;
        }
        bx += 74.0;
    }
    if c.md_pill(bx + 6.0, by_p, 42.0, 28.0, "-1", false, theme::SECONDARY_CONTAINER, theme::ON_SECONDARY_CONTAINER) && !snap.active {
        ui.sim_years = (ui.sim_years - 1).max(1);
    }
    if c.md_pill(bx + 54.0, by_p, 42.0, 28.0, "+1", false, theme::SECONDARY_CONTAINER, theme::ON_SECONDARY_CONTAINER) && !snap.active {
        ui.sim_years = (ui.sim_years + 1).min(50);
    }

    // Start / Stop Big Action CTA on right of Horizon card
    let cta_w = (px + pw - 14.0 - (bx + 112.0)).clamp(150.0, 230.0);
    let cta_x = px + pw - 14.0 - cta_w;
    if snap.active {
        if c.md_pill(cta_x, hy + 18.0, cta_w, 36.0, "STOP SIMULATION", true, theme::ERROR_CONTAINER, theme::ON_ERROR_CONTAINER) {
            sim::stop_simulation("Stopped manually by user");
            ui.status_msg = "AI Future Simulation stopped".into();
        }
    } else {
        let lbl = format!("START SIM -> {}", snap.current_year + ui.sim_years);
        if c.md_pill(cta_x, hy + 18.0, cta_w, 36.0, &lbl, true, theme::PRIMARY, theme::ON_PRIMARY) {
            match sim::start_simulation(ui.sim_years) {
                Ok(msg) => {
                    ui.status_msg = msg;
                    if sim::SIM_HIDE_MENU_ON_START.load(Ordering::Relaxed) {
                        ui.menu_open = false;
                    }
                }
                Err(err) => {
                    ui.status_msg = err;
                }
            }
        }
    }

    // AI Control Switches (2 columns)
    let sy = hy + 84.0;
    let sw_w = (pw - 12.0) * 0.5;
    let ai_mine = sim::SIM_AI_MY_TEAM.load(Ordering::Relaxed);
    if c.md_switch(
        px,
        sy,
        sw_w,
        54.0,
        ai_mine,
        "Full Game AI Control on My Teams",
        "Contracts, renewals, auctions, XIs & match play handled by AI",
    ) {
        let next = !ai_mine;
        sim::SIM_AI_MY_TEAM.store(next, Ordering::Relaxed);
        ui.status_msg = format!("AI control on user teams -> {}", if next { "ON" } else { "OFF" });
    }

    let auto_tr = sim::SIM_AUTO_TRAIN_DURING_SIM.load(Ordering::Relaxed);
    if c.md_switch(
        px + sw_w + 12.0,
        sy,
        sw_w,
        54.0,
        auto_tr,
        "Auto-Assign Squad Training Each Year",
        "Applies balanced fitness & skill training automatically",
    ) {
        let next = !auto_tr;
        sim::SIM_AUTO_TRAIN_DURING_SIM.store(next, Ordering::Relaxed);
        ui.status_msg = format!("Sim auto-training -> {}", if next { "ON" } else { "OFF" });
    }

    let sy2 = sy + 64.0;
    let hide_on_start = sim::SIM_HIDE_MENU_ON_START.load(Ordering::Relaxed);
    if c.md_switch(
        px,
        sy2,
        sw_w,
        52.0,
        hide_on_start,
        "Auto-Hide F2 Menu on Start (HUD Pill)",
        "Shows compact live HUD bar at top so you can watch screens fly",
    ) {
        sim::SIM_HIDE_MENU_ON_START.store(!hide_on_start, Ordering::Relaxed);
    }

    // Simulation Speed Card
    c.rounded_rect(px + sw_w + 12.0, sy2, sw_w, 52.0, 12.0, theme::SURFACE_CONTAINER);
    c.rounded_outline(px + sw_w + 12.0, sy2, sw_w, 52.0, 12.0, 1.0, theme::OUTLINE_SUBTLE);
    c.text(px + sw_w + 24.0, sy2 + 6.0, FontStyle::Caption, "SIMULATION STEP PACING", theme::TEXT_MUTED);
    let cur_delay = sim::SIM_SPEED_DELAY_FRAMES.load(Ordering::Relaxed);
    let mut spx = px + sw_w + 24.0;
    for &(d_val, lbl) in &[(1u32, "Turbo (1f)"), (2u32, "Fast (2f)"), (5u32, "Smooth (5f)"), (10u32, "Safe (10f)")] {
        let sw_p = (sw_w - 42.0) / 4.0;
        if c.md_pill(spx, sy2 + 21.0, sw_p, 24.0, lbl, cur_delay == d_val, theme::TERTIARY_CONTAINER, theme::ON_TERTIARY_CONTAINER) {
            sim::SIM_SPEED_DELAY_FRAMES.store(d_val, Ordering::Relaxed);
        }
        spx += sw_p + 6.0;
    }

    // Live Telemetry & Safety Info Card
    let ty = sy2 + 66.0;
    c.rounded_rect(px, ty, pw, 152.0, 12.0, theme::SURFACE_CONTAINER);
    c.rounded_outline(
        px,
        ty,
        pw,
        152.0,
        12.0,
        1.0,
        if snap.active { theme::PRIMARY } else { theme::OUTLINE_SUBTLE },
    );
    let hdr_col = if snap.active { theme::PRIMARY } else { theme::TEXT_PRIMARY };
    let hdr_txt = if snap.active {
        format!("ACTIVE SIMULATION  •  {}  ->  Season {}", snap.date_str, snap.target_year)
    } else {
        format!("SIMULATOR STATUS  •  {}", snap.date_str)
    };
    c.text(px + 14.0, ty + 12.0, FontStyle::Subtitle, &c.ellipsize(FontStyle::Subtitle, &hdr_txt, pw - 28.0), hdr_col);
    c.text(
        px + 14.0,
        ty + 38.0,
        FontStyle::Body,
        &c.ellipsize(FontStyle::Body, &format!("Screen: {}   |   Steps: {}   |   Status: {}", snap.screen_name, snap.steps, snap.status), pw - 28.0),
        theme::SECONDARY,
    );
    c.text(
        px + 14.0,
        ty + 66.0,
        FontStyle::Caption,
        "How Game AI Handles Your Teams:",
        theme::TEXT_PRIMARY,
    );
    c.text(
        px + 14.0,
        ty + 86.0,
        FontStyle::Caption,
        "• Transfers & Contracts: Hooks AI renewal & bidding passes so the game's AI renews & bids for your Domestic/IPL squad too.",
        theme::TEXT_SECONDARY,
    );
    c.text(
        px + 14.0,
        ty + 105.0,
        FontStyle::Caption,
        "• Matches & XIs: Uses the game's AI selector to pick optimal pitch/format XIs, skips play with AI control, and logs results if Logger is ON.",
        theme::TEXT_SECONDARY,
    );
    c.text(
        px + 14.0,
        ty + 124.0,
        FontStyle::Caption,
        "• Watchdog Safety: Automatically pauses if an unknown prompt/screen stalls >20s, and never accepts captaincy resignation or team switches.",
        theme::TEXT_SECONDARY,
    );
}

pub unsafe fn draw_sim_floating_hud(win_w: f32, _win_h: f32) {
    let mut ui = UI.lock().unwrap();
    let clicked = ui.mouse_clicked;
    ui.mouse_clicked = false;
    let _ = ui.scroll_delta;
    ui.scroll_delta = 0;

    let Some(c) = GlCanvas::begin(win_w, _win_h, ui.mouse_x, ui.mouse_y, clicked, ui.mouse_down) else {
        return;
    };

    let snap = sim::get_snapshot();
    let hw = 590.0_f32.min(win_w - 24.0);
    let hh = 44.0;
    let hx = ((win_w - hw) * 0.5).max(12.0);
    let hy = 10.0;
    *HUD_RECT.lock().unwrap() = (hx, hy, hw, hh);

    c.elevation_shadow(hx, hy, hw, hh, 12.0);
    c.rounded_rect(hx, hy, hw, hh, 12.0, theme::SURFACE_HEADER);
    c.rounded_outline(hx, hy, hw, hh, 12.0, 1.2, theme::PRIMARY);

    c.circle(hx + 18.0, hy + 22.0, 5.0, theme::PRIMARY);
    let prog_txt = format!(
        "AI SIM {} -> {}  •  Day {}  •  Skip {}  ({})",
        snap.current_year, snap.target_year, snap.current_day, snap.matches_skipped, snap.screen_name
    );
    let txt_w = (hw - 224.0).max(120.0);
    let clipped = c.ellipsize(FontStyle::Label, &prog_txt, txt_w);
    c.text(hx + 30.0, hy + 14.0, FontStyle::Label, &clipped, theme::TEXT_PRIMARY);

    let menu_x = hx + hw - 186.0;
    if c.md_pill(menu_x, hy + 8.0, 82.0, 28.0, "Menu [F2]", false, theme::SECONDARY_CONTAINER, theme::ON_SECONDARY_CONTAINER) {
        ui.menu_open = true;
        ui.tab = Tab::AiSim;
    }
    let stop_x = hx + hw - 96.0;
    if c.md_pill(stop_x, hy + 8.0, 84.0, 28.0, "STOP SIM", true, theme::ERROR_CONTAINER, theme::ON_ERROR_CONTAINER) {
        sim::stop_simulation("Stopped from HUD");
        ui.status_msg = "AI Future Simulation stopped".into();
        ui.menu_open = true;
        ui.tab = Tab::AiSim;
    }
}
