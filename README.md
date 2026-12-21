# Minecraft Mod Menu & World Editor (v2.0 — Rust Native)

[![CI](https://github.com/lunizura/minecraft-mod-menu/actions/workflows/ci.yml/badge.svg)](https://github.com/lunizura/minecraft-mod-menu/actions)
[![Release](https://img.shields.io/github/v/release/lunizura/minecraft-mod-menu?color=brightgreen&label=release)](https://github.com/lunizura/minecraft-mod-menu/releases)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/rust-stable-orange.svg)](https://www.rust-lang.org/)

A fast, lightweight external desktop Mod Menu, lossless Big-Endian NBT save editor, and God-item forge for Minecraft Java Edition — completely rewritten in **Rust** (`eframe`/`egui` GPU-accelerated UI, native CLI, and self-contained one-click Windows installer).

Works with both modern **Minecraft 26.x** worlds (multi-file save layout: `players/data`, `game_rules.dat`, `weather.dat`) and legacy **1.20 / 1.21** worlds (`playerdata` plus embedded `level.dat` structures) — layout is auto-detected from the save.

## v1 (Python) → v2 (Rust)

| Metric | v1.0.0 (Python / PyInstaller) | v2.0.0 (Rust Native) |
| :--- | :---: | :---: |
| GUI Executable | `25.81 MB` | **`3.25 MB`** (~8× smaller) |
| Headless CLI | Python runtime required | **`0.72 MB`** standalone |
| One-Click Installer (GUI + CLI + Uninstaller) | — | **`2.43 MB`** (no admin required) |
| Startup | Slow PyInstaller unpack | Instant native launch |

![Minecraft Mod Menu feature showcase](docs/showcase.png)

*Feature showcase illustration generated from the project's real feature set — not a screenshot of the GUI.*

---

## Install & Run

### Method 1: One-Click Windows Installer (Recommended)
Download **`Minecraft_Mod_Menu_Setup.exe`** (`2.43 MB`) from [GitHub Releases](https://github.com/lunizura/minecraft-mod-menu/releases) and double-click it:
- Installs to `%LOCALAPPDATA%\MinecraftModMenu` (no admin/UAC prompt required)
- Adds `mc-cli` to your user `PATH`
- Creates Start Menu & Desktop shortcuts
- Registers a clean uninstaller in Windows **Apps & features** (never touches your worlds or backups)

### Method 2: One-Line PowerShell Install
Open PowerShell and run:
```powershell
irm https://raw.githubusercontent.com/lunizura/minecraft-mod-menu/main/install.ps1 | iex
```

To uninstall later, use Windows **Settings → Apps → Minecraft Mod Menu → Uninstall**, or run:
```powershell
& "$env:LOCALAPPDATA\MinecraftModMenu\uninstall.exe" --uninstall
```

### Method 3: Portable Executables
Grab **`Minecraft_Mod_Menu.exe`** (`3.25 MB`) and/or **`mc-cli.exe`** (`0.72 MB`) directly from [GitHub Releases](https://github.com/lunizura/minecraft-mod-menu/releases) — zero installation required. Verify checksums with `SHA256SUMS.txt`.

### Method 4: Headless CLI (`mc-cli`)
```bash
# Scan and list all worlds across Vanilla, Modrinth, CurseForge, and Prism
mc-cli scan

# Inspect player coordinates, vitals, inventory, and rules
mc-cli inspect "My World"

# Enable god mode and survival flight (add --disable to turn off)
mc-cli god "My World"

# Give yourself a full 32k Netherite kit or builder megakit
mc-cli kit "My World" god_netherite
mc-cli kit "My World" builder

# Revive a dead player or hardcore save
mc-cli revive "My World"
mc-cli hardcore-revive "My World"

# Turn commands / cheats on or off
mc-cli cheats "My World" on
mc-cli cheats "My World" off

# Change weather
mc-cli weather "My World" clear

# Teleport to last death or custom coordinates
mc-cli tp-death "My World"
mc-cli tp "My World" 100 80 -200 --dim minecraft:overworld

# Manage waypoints & export ZIP backups
mc-cli waypoint "My World" add base
mc-cli waypoint "My World" list
mc-cli waypoint "My World" tp base
mc-cli export "My World"
```

---

## Features

### Player Hacks & Vitals
- **God Mode:** Total invulnerability (`Invulnerable` + `abilities.invulnerable`).
- **Survival Creative Flight:** `mayfly`, `flying`, and `instabuild` toggles.
- **Vitals & XP Cheats:** Max health/hunger refill, `+40` Absorption golden hearts, reset death/fire/air/fall timers, and instant XP level presets (`30`, `100`, `1,000`, `10,000`, or custom).
- **Teleport & Waypoints:** One-click teleport to last death coordinates or world spawn, custom `X/Y/Z` + dimension teleport, and saved per-world waypoints (`.mc_waypoints.json`).

### Attribute Matrix
- Full sliders and presets (**Super Soldier**, **Giant Morph 3.5x**, **Ant Morph 0.2x**, **Reset to Defaults**) across all 16 Minecraft attributes including scale, reach, speed, attack damage/speed, mining speed, jump strength, safe fall distance, step height, armor, luck, oxygen bonus, and gravity.

### God-Item Forge & Ender Chest Editor
- Switch between **Player Inventory** and **Ender Chest**.
- Live item search across 54 weapons, tools, armor, valuables, and technical blocks.
- Level 255 enchantments, `Unbreakable`, custom display name, multi-line lore (`|`-separated), 5 quick item presets, **Full God Netherite Kit**, **Builder Megakit**, and one-click **Repair All Items**.

### Infinite Potion Buffs
- Permanent (`duration: -1`), particle-free status effects across 17 potions, plus one-click **Inject All God Buffs** (12 buffs) and **Clear All Effects**.

### World Controller, Hardcore Revive & Backups
- Game mode & difficulty selectors, **Cheats Unlocker**, **Hardcore Revive**, **Weather Controller** (`Clear`, `Rain`, `Thunder`), **Export World ZIP**, and **Game Rules Switchboard** with **Safe Exploration Preset** and sleeping percentage slider.
- **Automatic Backups:** Every save writes a timestamped `.bak` copy inside `.mc_mod_backups/` before performing an atomic temp-file rename, with a built-in **Backups** restore modal.

---

## Building from Source

```bash
git clone https://github.com/lunizura/minecraft-mod-menu.git
cd minecraft-mod-menu

# Run formatting, clippy, and unit/integration tests
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

To build all optimized release binaries and the self-contained Windows installer into `dist/`:
```powershell
.\scripts\build-release.ps1
```

### Workspace Layout
- `crates/mc-core` — Lossless Big-Endian NBT engine (all 13 tag types, Gzip/Zlib/raw, 256 MiB decompression cap & depth guard), catalog, world scanner, controller, backups, waypoints, ZIP export.
- `crates/mc-cli` — Headless CLI (`mc-cli.exe`).
- `crates/mc-gui` — Native dark-obsidian desktop GUI (`Minecraft_Mod_Menu.exe`).
- `crates/mc-installer` — Self-contained one-click Windows installer & uninstaller (`Minecraft_Mod_Menu_Setup.exe`).
- `install.ps1` — One-line PowerShell web installer.

---

## License

MIT License. Have fun with it!
