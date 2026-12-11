# CC26 Studio — Cricket Captain 2026 Overhaul & Mod Menu

An open-source Rust `SDL2.dll` proxy & in-game Material Design 3 mod studio for **Cricket Captain 2026** (Windows x64).

> **Legal / Ownership Notice:** This repository contains **only** the original open-source Rust mod layer. No copyrighted game binaries or assets are included. Every user must own and run their own legitimate copy of Cricket Captain 2026.

---

## Features

Press **`F2`** anytime in-game to toggle the Studio overlay (`ESC` or `Close [F2]` hides it; hidden by default on startup).

- **Player Stats & Form (`Player Stats`)**: Edit Batting, Bowling, Fielding, Catching, Fitness, and Bat/Bowl Form up to **1600%**, heal injuries/bans, and search your squad, opponent, or the full database.
- **Age & Roles (`Age & Roles`)**: Shift player DOBs (younger/older), toggle Wicketkeeper status, unretire players across Test/ODI/T20/Domestic, and edit batting/bowling aggression & coaching efficiency.
- **Match Dismissal & Wicket Odds (`Out & Wkt %`)**: Per-player **Never Out (0%)**, **Every Ball Wicket (100%)**, or custom **0%–100%** slider per ball, persisted across matches.
- **Scout & Invest (`Scout & Invest`)**:
  - Separate **International Selection** (`All / Test / ODI / T20I` + National Pool) and **IPL / Franchise Selection** (`Local IND` vs `Overseas` tags + 4-Overseas XI cap tracker).
  - **Auto-Select Best 13 / 15 / 18 Squad**: One-click balanced squad builder (WK, Batsmen, All-Rounders, Pace & Spin, respecting IPL Overseas ratios) that loads the picked squad into the Drawer.
  - Live captures players shown on Selection Squad, Reserves, Transfers, Contracts, and Averages screens.
  - Evaluates true hidden current ability, projected peak ability at age 27, and hidden prodigy growth multipliers.
- **Auto & Unlimited Training (`Training`)**:
  - **Auto Training Mode**: Respects real in-game Coach/Fielding/Physio session limits (with **Fit First** priority allocating Physio to injured/low-fitness players before Fielding & Coaching), OR pair with **Unlimited Sessions** to train your whole squad simultaneously.
  - **Unlimited Training Sessions**: Keeps Batting, Bowling, Fielding, and Physio sessions unlimited when toggled ON.
  - **4 Nuanced Styles**: `Balanced`, `Youth Pot`, `Match Prep`, and `T20 / IPL`, plus **`Train Now (+Step)`**.
- **Club & Rules (`Club & Rules`)**: Adaptive board for International vs IPL/Domestic teams — Unlimited Overseas (`4 -> ∞`), Ignore Offer Worth Cap, Unlimited Budget/Purse (`500M`), 100% Injury Immunity, Never Retire, Budget/Purse editors, and Staff 5/5 tiers.
- **Match & Pitch (`Match & Pitch`)**: Always Win Toss, Force Very Sunny Weather, No Extras (My Bowling), Live Scoring Modes (`My Balls = 6/4`, `My Blitz`, `Opp Dots`), Pitch Bounce/Spin sliders, and Boundary sizes.
- **Bulk Actions (`Bulk Actions`)**: One-click batch actions across your full managed squad(s) & loaded players — 1600% God Mode, 200% Superstar, Locked 100% Fitness, Locked 100% Form, Heal Injuries & Clear Bans, Full Match Ready, Unretire All, and 3 Years Younger.
- **Career Logger (`Career Logger`)**: Structured multi-year exporter saving every completed match scorecard (`.json` + `.md`), `matches_master.csv`, `matches_my_team.csv`, `trophies_master.json/.csv`, per-year `season_summary.json`, and per-competition `series_matches.csv` under `cc26_logs/` for analysis and graphing.

---

## How to Use in Your Game (Windows x64)

1. Open your **Cricket Captain 2026** installation folder (the folder containing `CricketCaptain.exe` and the original `SDL2.dll`).
2. **Rename** the original `SDL2.dll` to **`SDL2_orig.dll`** *(do not delete it — the mod forwards all SDL2 calls to `SDL2_orig.dll`)*.
3. Copy the modded **`SDL2.dll`** (from `dist/SDL2.dll` or `target/release/SDL2.dll` after building) into your Cricket Captain 2026 folder next to `CricketCaptain.exe`.
4. Launch `CricketCaptain.exe` normally.
5. Press **`F2`** in-game to open/hide the mod menu.

### Easy Batch Installer (Optional)

You can also copy `scripts/install_mod.bat` and `dist/SDL2.dll` into your game folder (or pass the game folder path as an argument) and run `install_mod.bat`:

```bat
scripts\install_mod.bat "C:\Path\To\Cricket Captain 2026"
```

To restore the original game DLL at any time, run `scripts\uninstall_mod.bat "C:\Path\To\Cricket Captain 2026"` (or delete `SDL2.dll` and rename `SDL2_orig.dll` back to `SDL2.dll`).

---

## How to Build from Source

### Prerequisites
- Windows x64
- [Rust](https://rustup.rs/) (`stable-x86_64-pc-windows-msvc`)
- Visual Studio Build Tools (MSVC C++ linker)

### Build Command

```powershell
cargo build --release
```

The compiled proxy DLL will be output at:
`target\release\SDL2.dll`

---

## Repository Structure

```text
cc26-studio-mod/
├── Cargo.toml
├── Cargo.lock
├── build.rs              # Exports all 654+ SDL2 symbols from sdl2_proxy.def
├── sdl2_proxy.def        # SDL2_orig forwarder table
├── LICENSE               # Apache License 2.0
├── README.md
├── .gitignore
├── dist/
│   └── SDL2.dll          # Ready-to-use release build (Windows x64)
├── scripts/
│   ├── install_mod.bat   # Backs up SDL2.dll -> SDL2_orig.dll and installs mod
│   └── uninstall_mod.bat # Restores SDL2_orig.dll -> SDL2.dll
└── src/
    ├── lib.rs            # Detours, game hooks, scout/training engines, SDL2 entrypoints
    ├── logger.rs         # Multi-year structured scorecard, series & trophy exporter
    ├── player.rs         # CrPlayer / CrTeam / CrMatch memory layouts & bitfield helpers
    ├── gl_ui.rs          # Pure-Rust OpenGL 2D Material Design 3 renderer & GDI font atlas
    ├── ui.rs             # In-game Studio tabs, drawer, sliders, scout & training views
    └── forwards.rs       # Generated SDL2 export forwarders
```

---

## License

Licensed under the **Apache License, Version 2.0**. See [LICENSE](LICENSE) for the full license text.
