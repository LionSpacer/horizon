//! Test only, for horizon-rust/horizon#21754. Console commands (operator level 2), each step appended to
//! `skinprobe.log` in the server folder:
//! - `sprobe skin <player> <a|b>`: `player_set_profile_property` sets `textures` (unsigned) to skin a or b, then
//!   `player_apply_skin`; logs both results, the player's dimension and permission level;
//! - `sprobe perm <player>`: `player_permission_level`;
//! - `sprobe uid`: `level_world_uid` of every level.
use mod_api::{Command, CommandArgumentValue, Flow, Hooks, RegisterCommandsEvent, RunModCommandEvent, ServerHost};
use std::io::Write;

#[derive(Default)]
struct Mod;

/// Two skins on Mojang's texture server (64x64), as a `textures` property value would name them.
const SKINS: [(&str, &str); 2] = [
    ("a", "ff966d431d8d4a6473a1fe1d868f7a573a925566f2765d3d33e2439353188581"),
    ("b", "fe739a438dd99ff13f3a25b8cbe727d2152e6a102674357911e66f1814348a2e"),
];

fn note(line: String) {
    eprintln!("[skinprobe] {line}");
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open("skinprobe.log") {
        let _ = writeln!(f, "{line}");
    }
}

fn b64(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for c in data.chunks(3) {
        let n = (u32::from(c[0]) << 16) | (u32::from(*c.get(1).unwrap_or(&0)) << 8) | u32::from(*c.get(2).unwrap_or(&0));
        for i in 0..4 {
            if i <= c.len() {
                out.push(T[((n >> (18 - 6 * i)) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

fn words(event: &RunModCommandEvent<'_>) -> Vec<String> {
    event
        .command
        .arguments
        .iter()
        .filter_map(|a| match &a.value {
            CommandArgumentValue::String(s) => Some(s.clone()),
            _ => None,
        })
        .collect()
}

#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register_commands(&self, _: &mut dyn ServerHost, event: &mut RegisterCommandsEvent<'_>) {
        for usage in ["sprobe skin <who:word> <which:word>", "sprobe perm <who:word>", "sprobe uid"] {
            event.commands.push(Command::op(usage, 2));
        }
    }

    fn run_mod_command(&self, host: &mut dyn ServerHost, event: &mut RunModCommandEvent<'_>) -> Flow {
        if event.command.literals.first().map(String::as_str) != Some("sprobe") {
            return Flow::Continue;
        }
        let sub = event.command.literals.get(1).cloned().unwrap_or_default();
        let args = words(event);
        match sub.as_str() {
            "skin" | "perm" => {
                let who = args.first().cloned().unwrap_or_default();
                let Some(player) = host.players().player_by_name(&who) else {
                    note(format!("{sub}: no player {who}"));
                    return Flow::Cancel;
                };
                let dimension = player
                    .entity()
                    .level(&*host)
                    .map(|l| l.dimension_id().to_string())
                    .unwrap_or_else(|| "?".to_string());
                if sub == "skin" {
                    let which = args.get(1).cloned().unwrap_or_default();
                    let Some((_, hash)) = SKINS.iter().find(|(k, _)| *k == which) else {
                        note(format!("skin: unknown skin {which}"));
                        return Flow::Cancel;
                    };
                    let json = format!(
                        "{{\"profileName\":\"{who}\",\"textures\":{{\"SKIN\":{{\"url\":\"http://textures.minecraft.net/texture/{hash}\"}}}}}}"
                    );
                    let set = player.set_profile_property(host, "textures", &b64(json.as_bytes()), None);
                    let applied = player.apply_skin(host);
                    let level = player.permission_level(&*host);
                    note(format!("skin {who} {which} in {dimension}: set_profile_property -> {set}, apply_skin -> {applied}, permission level -> {level:?}"));
                } else {
                    note(format!("perm {who} in {dimension}: permission level -> {:?}", player.permission_level(&*host)));
                }
            }
            "uid" => {
                let levels = host.levels().list_levels();
                for level in levels {
                    let uid = level.world_uid(&*host);
                    note(format!("uid {} -> {}", level.dimension_id(), uid.map(|u| format!("{u:032x}")).unwrap_or_else(|| "None".to_string())));
                }
            }
            _ => note(format!("unknown subcommand {sub}")),
        }
        event.cancelled = true;
        Flow::Cancel
    }
}
