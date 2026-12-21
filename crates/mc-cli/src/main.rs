//! Headless CLI for Minecraft Mod Menu & World Editor.
//! Full parity with the legacy Python `mc_cli.py` interface.

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand, ValueEnum};
use mc_core::{find_world, scan_all_worlds, WorldSave};

#[derive(Parser)]
#[command(
    name = "mc-cli",
    version,
    about = "Minecraft Mod Menu & World Editor CLI (Rust Native)"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Scan and list all discovered Minecraft worlds across launchers
    Scan,
    /// Inspect player vitals, coordinates, inventory, and world rules
    Inspect { world: String },
    /// Enable or disable God Mode & Survival Flight
    God {
        world: String,
        #[arg(long)]
        disable: bool,
    },
    /// Revive dead player with full health and hunger
    Revive { world: String },
    /// Revive a dead Hardcore world back to Survival mode
    HardcoreRevive {
        world: String,
        #[arg(long)]
        remove_hardcore: bool,
    },
    /// Set world weather (clear, rain, thunder)
    Weather {
        world: String,
        #[arg(value_enum)]
        weather: WeatherArg,
    },
    /// Enable or disable in-game commands/cheats
    Cheats {
        world: String,
        /// Optional state ("on" or "off"); defaults to enabling unless --disable is passed
        state: Option<CheatsState>,
        #[arg(long)]
        disable: bool,
    },
    /// Inject a god loadout kit into player inventory
    Kit {
        world: String,
        #[arg(value_enum)]
        kit: KitArg,
    },
    /// Teleport player to last death coordinates
    TpDeath { world: String },
    /// Teleport player to custom (X, Y, Z) coordinates
    Tp {
        world: String,
        x: f64,
        y: f64,
        z: f64,
        #[arg(long)]
        dim: Option<String>,
    },
    /// Manage named coordinate waypoints
    Waypoint {
        world: String,
        #[arg(value_enum)]
        action: WaypointAction,
        name: Option<String>,
        #[arg(long)]
        x: Option<f64>,
        #[arg(long)]
        y: Option<f64>,
        #[arg(long)]
        z: Option<f64>,
        #[arg(long)]
        dim: Option<String>,
    },
    /// Export world folder to a standalone ZIP archive
    Export {
        world: String,
        #[arg(long)]
        out: Option<PathBuf>,
    },
}

#[derive(Clone, ValueEnum)]
enum WeatherArg {
    Clear,
    Rain,
    Thunder,
}

#[derive(Clone, ValueEnum)]
enum CheatsState {
    On,
    Off,
}

#[derive(Clone, ValueEnum)]
enum KitArg {
    #[value(name = "god_netherite")]
    GodNetherite,
    Builder,
}

#[derive(Clone, ValueEnum)]
enum WaypointAction {
    List,
    Add,
    Tp,
    Delete,
}

fn require_world(identifier: &str) -> Result<WorldSave, String> {
    find_world(identifier)
        .ok_or_else(|| format!("Error: Could not find world matching '{identifier}'"))
}

fn run(cli: Cli) -> Result<(), String> {
    match cli.command {
        Commands::Scan => {
            let worlds = scan_all_worlds();
            println!("\nDiscovered {} Minecraft Worlds:\n", worlds.len());
            println!(
                "{:<25} | {:<18} | {:<15} | {:<10} | Ver",
                "World Name", "Folder", "Profile", "Mode"
            );
            println!("{}", "-".repeat(85));
            for w in worlds {
                let mode = match w.get_gamemode() {
                    0 => "Survival",
                    1 => "Creative",
                    2 => "Adventure",
                    3 => "Spectator",
                    _ => "Unknown",
                };
                let ver = if w.is_26x { "26.x" } else { "1.21" };
                println!(
                    "{:<25} | {:<18} | {:<15} | {:<10} | {}",
                    w.world_name, w.folder_name, w.profile_name, mode, ver
                );
            }
            println!();
        }
        Commands::Inspect { world } => {
            let w = require_world(&world)?;
            println!("\n==========================================");
            println!(" World:   {} [{}]", w.world_name, w.folder_name);
            println!(
                " Profile: {} ({})",
                w.profile_name,
                if w.is_26x {
                    "Minecraft 26.x"
                } else {
                    "Legacy 1.20/1.21"
                }
            );
            println!(" Path:    {}", w.world_dir.display());
            println!(" Version: DataVersion {}", w.data_version);
            println!("==========================================");
            println!(" Cheats (allowCommands):  {}", w.get_cheats_enabled());
            println!(
                " Difficulty:              {} (Hardcore: {})",
                w.get_difficulty(),
                w.get_hardcore()
            );
            println!(" Weather:                 {}", w.get_weather());
            let (px, py, pz) = w.get_player_pos();
            println!(" Player Position:         X: {px:.2}, Y: {py:.2}, Z: {pz:.2}");
            let v = w.get_vitals();
            println!(
                " Player Vitals:           Health: {:.1}, Food: {}, XP Level: {}",
                v.health, v.food, v.xp_level
            );
            println!(" God Mode (Invulnerable): {}", w.get_god_mode());
            println!(" Survival Flight (mayfly):{}", w.get_mayfly());
            match w.get_last_death_location() {
                Some(ldl) => println!(
                    " Last Death Location:     X: {}, Y: {}, Z: {} in {}",
                    ldl.x, ldl.y, ldl.z, ldl.dimension
                ),
                None => println!(" Last Death Location:     None"),
            }
            println!(
                " Inventory Items:         {} slots occupied",
                w.get_items(false).len()
            );
            println!(
                " Ender Chest Items:       {} slots occupied",
                w.get_items(true).len()
            );
            println!(" Active Potion Effects:   {}", w.get_effects().len());
            println!(
                " Keep Inventory Rule:     {}",
                w.get_game_rule_bool("keep_inventory")
            );
            println!(
                " Daylight Cycle Rule:     {}",
                w.get_game_rule_bool("do_daylight_cycle")
            );
            println!(
                " Weather Cycle Rule:      {}\n",
                w.get_game_rule_bool("do_weather_cycle")
            );
        }
        Commands::God { world, disable } => {
            let mut w = require_world(&world)?;
            let enable = !disable;
            w.set_god_mode(enable);
            w.set_mayfly(enable);
            if enable {
                w.refill_vitals(200.0, 20, 20.0, 40.0);
            }
            w.save_all().map_err(|e| e.to_string())?;
            println!(
                "God Mode & Survival Flight {} for world '{}'",
                if enable { "ENABLED" } else { "DISABLED" },
                w.world_name
            );
        }
        Commands::Revive { world } => {
            let mut w = require_world(&world)?;
            w.refill_vitals(20.0, 20, 20.0, 0.0);
            w.save_all().map_err(|e| e.to_string())?;
            println!(
                "Player revived in world '{}' with full health & hunger.",
                w.world_name
            );
        }
        Commands::HardcoreRevive {
            world,
            remove_hardcore,
        } => {
            let mut w = require_world(&world)?;
            if w.hardcore_revive(true, remove_hardcore) {
                w.save_all().map_err(|e| e.to_string())?;
                println!(
                    "Hardcore world '{}' revived! Restored to Survival mode with full health & god protection.",
                    w.world_name
                );
            } else {
                return Err(format!("Error: Failed to revive world '{}'.", w.world_name));
            }
        }
        Commands::Weather { world, weather } => {
            let mut w = require_world(&world)?;
            let w_str = match weather {
                WeatherArg::Clear => "clear",
                WeatherArg::Rain => "rain",
                WeatherArg::Thunder => "thunder",
            };
            w.set_weather(w_str);
            w.save_all().map_err(|e| e.to_string())?;
            println!("Weather set to '{w_str}' for world '{}'.", w.world_name);
        }
        Commands::Cheats {
            world,
            state,
            disable,
        } => {
            let mut w = require_world(&world)?;
            let enable = !matches!((state, disable), (Some(CheatsState::Off), _) | (_, true));
            w.set_cheats_enabled(enable);
            w.save_all().map_err(|e| e.to_string())?;
            println!(
                "Commands & cheats {} for world '{}'.",
                if enable { "ENABLED" } else { "DISABLED" },
                w.world_name
            );
        }
        Commands::Kit { world, kit } => {
            let mut w = require_world(&world)?;
            let kit_str = match kit {
                KitArg::GodNetherite => "god_netherite",
                KitArg::Builder => "builder",
            };
            w.inject_kit(kit_str);
            w.save_all().map_err(|e| e.to_string())?;
            println!(
                "Kit '{kit_str}' successfully injected into world '{}'",
                w.world_name
            );
        }
        Commands::TpDeath { world } => {
            let mut w = require_world(&world)?;
            if w.teleport_to_last_death() {
                w.save_all().map_err(|e| e.to_string())?;
                if let Some(ldl) = w.get_last_death_location() {
                    println!(
                        "Player teleported to last death location: ({}, {}, {}) in {} for '{}'",
                        ldl.x, ldl.y, ldl.z, ldl.dimension, w.world_name
                    );
                }
            } else {
                println!("No LastDeathLocation found on this player.");
            }
        }
        Commands::Tp {
            world,
            x,
            y,
            z,
            dim,
        } => {
            let mut w = require_world(&world)?;
            let target_dim = dim.unwrap_or_else(|| w.get_player_dimension());
            w.teleport_player(x, y, z, Some(&target_dim));
            w.save_all().map_err(|e| e.to_string())?;
            println!(
                "Teleported player in '{}' to ({x}, {y}, {z}) in {target_dim}",
                w.world_name
            );
        }
        Commands::Waypoint {
            world,
            action,
            name,
            x,
            y,
            z,
            dim,
        } => {
            let mut w = require_world(&world)?;
            match action {
                WaypointAction::List => {
                    let wps = w.get_waypoints();
                    if wps.is_empty() {
                        println!("No saved waypoints in '{}'.", w.world_name);
                    } else {
                        println!("\nSaved Waypoints in '{}':", w.world_name);
                        println!(
                            "{:<20} | {:<8} | {:<8} | {:<8} | Dimension",
                            "Name", "X", "Y", "Z"
                        );
                        println!("{}", "-".repeat(65));
                        for (k, wp) in wps {
                            println!(
                                "{k:<20} | {:<8} | {:<8} | {:<8} | {}",
                                wp.x, wp.y, wp.z, wp.dimension
                            );
                        }
                        println!();
                    }
                }
                WaypointAction::Add => {
                    let wp_name =
                        name.ok_or_else(|| "Error: Waypoint name required.".to_string())?;
                    let (wx, wy, wz) = match (x, y, z) {
                        (Some(x), Some(y), Some(z)) => (x, y, z),
                        _ => w.get_player_pos(),
                    };
                    let target_dim = dim.unwrap_or_else(|| w.get_player_dimension());
                    w.set_waypoint(&wp_name, wx, wy, wz, Some(&target_dim))
                        .map_err(|e| e.to_string())?;
                    println!(
                        "Saved waypoint '{wp_name}' at ({wx:.1}, {wy:.1}, {wz:.1}) in {target_dim}"
                    );
                }
                WaypointAction::Tp => {
                    let wp_name =
                        name.ok_or_else(|| "Error: Waypoint name required.".to_string())?;
                    if w.teleport_to_waypoint(&wp_name) {
                        w.save_all().map_err(|e| e.to_string())?;
                        println!(
                            "Teleported player to waypoint '{wp_name}' in world '{}'",
                            w.world_name
                        );
                    } else {
                        return Err(format!("Error: Waypoint '{wp_name}' not found."));
                    }
                }
                WaypointAction::Delete => {
                    let wp_name =
                        name.ok_or_else(|| "Error: Waypoint name required.".to_string())?;
                    if w.delete_waypoint(&wp_name).map_err(|e| e.to_string())? {
                        println!("Deleted waypoint '{wp_name}' from world '{}'", w.world_name);
                    } else {
                        return Err(format!("Error: Waypoint '{wp_name}' not found."));
                    }
                }
            }
        }
        Commands::Export { world, out } => {
            let w = require_world(&world)?;
            let out_path = w
                .export_world_zip(out.as_deref())
                .map_err(|e| e.to_string())?;
            println!(
                "World '{}' successfully exported to:\n  {}",
                w.world_name,
                out_path.display()
            );
        }
    }
    Ok(())
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(msg) => {
            eprintln!("{msg}");
            ExitCode::FAILURE
        }
    }
}
