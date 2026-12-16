//! Test only, for horizon-rust/horizon#21753. Console commands (operator level 2):
//! - `dprobe cam <player>`: `player_set_camera_entity` points that player's view at the probe pig;
//! - `dprobe disguise <type|none>`: `entity_set_disguise` shows the probe pig as `<type>`, or as itself;
//! - `dprobe camoff <player>`: the view back at the player.
//! The probe pig is the first `minecraft:pig` in the box 120..140 / 40..60 / 90..110 of that player's level (or of
//! the first online player's level for `disguise`). Every step is appended to `disguiseprobe.log` in the server folder.
use mod_api::{
    Command, CommandArgumentValue, EntityRef, Flow, Hooks, PlayerRef, RegisterCommandsEvent,
    RunModCommandEvent, ServerHost,
};
use std::io::Write;

#[derive(Default)]
struct Mod;

fn note(event: &mut RunModCommandEvent<'_>, line: String) {
    eprintln!("[disguiseprobe] {line}");
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open("disguiseprobe.log") {
        let _ = writeln!(f, "{line}");
    }
    let _ = event;
}

fn probe_pig(host: &mut dyn ServerHost, player: PlayerRef) -> Option<EntityRef> {
    let level = player.entity().level(&*host)?;
    let found = level.entities_in(&*host, [120.0, 40.0, 90.0], [140.0, 60.0, 110.0])?;
    found
        .into_iter()
        .find(|e| e.kind(&*host).is_some_and(|k| k.id(&*host).to_string() == "minecraft:pig"))
}

fn word(event: &RunModCommandEvent<'_>) -> String {
    event
        .command
        .arguments
        .iter()
        .find_map(|a| match &a.value {
            CommandArgumentValue::String(s) => Some(s.clone()),
            _ => None,
        })
        .unwrap_or_default()
}

#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register_commands(&self, _: &mut dyn ServerHost, event: &mut RegisterCommandsEvent<'_>) {
        for usage in ["dprobe cam <who:word>", "dprobe camoff <who:word>", "dprobe disguise <kind:word>"] {
            event.commands.push(Command::op(usage, 2));
        }
    }

    fn run_mod_command(&self, host: &mut dyn ServerHost, event: &mut RunModCommandEvent<'_>) -> Flow {
        if event.command.literals.first().map(String::as_str) != Some("dprobe") {
            return Flow::Continue;
        }
        let sub = event.command.literals.get(1).cloned().unwrap_or_default();
        let arg = word(event);
        match sub.as_str() {
            "cam" | "camoff" => {
                let Some(player) = host.players().player_by_name(&arg) else {
                    note(event, format!("{sub}: no player {arg}"));
                    return Flow::Cancel;
                };
                let target = if sub == "cam" { probe_pig(host, player) } else { None };
                if sub == "cam" && target.is_none() {
                    note(event, "cam: no pig in the probe box".to_string());
                    return Flow::Cancel;
                }
                let result = player.set_camera_entity(host, target);
                note(event, format!("{sub} {arg}: set_camera_entity -> {result:?}"));
            }
            "disguise" => {
                let Some(player) = host.players().server_players().into_iter().next() else {
                    note(event, "disguise: nobody online".to_string());
                    return Flow::Cancel;
                };
                let Some(pig) = probe_pig(host, player) else {
                    note(event, "disguise: no pig in the probe box".to_string());
                    return Flow::Cancel;
                };
                let key = if arg == "none" {
                    None
                } else {
                    let id = if arg.contains(':') { arg.clone() } else { format!("minecraft:{arg}") };
                    match host.entity_type_keys().into_iter().find(|k| k.id(&*host).to_string() == id) {
                        Some(k) => Some(k),
                        None => {
                            note(event, format!("disguise: unknown type {id}"));
                            return Flow::Cancel;
                        }
                    }
                };
                let result = pig.set_disguise(host, key);
                note(event, format!("disguise {arg}: set_disguise -> {result:?}"));
            }
            _ => note(event, format!("unknown subcommand {sub}")),
        }
        event.cancelled = true;
        Flow::Cancel
    }
}
