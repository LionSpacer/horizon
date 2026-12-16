//! Test only, for horizon-rust/horizon#21748. Console commands (operator level 2), each step appended to
//! `menuprobe.log` in the server folder:
//! - `mprobe hopper <player>`: `open_hopper_menu` with a diamond, two emeralds and three gold ingots;
//! - `mprobe dispenser <player>`: `open_dispenser_menu` with an arrow in every slot (1 to 9);
//! - `mprobe toss on|off`: while on, `item_toss` asks `item_entity_return_on_cancel` and cancels every toss.
//! `menu_clicked` and `menu_closed` of the probe's windows are logged too.
use mod_api::{
    Command, CommandArgumentValue, Flow, Hooks, Identifier, ItemStack, ItemTossEvent, MenuClickedEvent, MenuClosedEvent,
    MenuReplace, RegisterCommandsEvent, RunModCommandEvent, ServerHost, Text,
};
use std::io::Write;
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Default)]
struct Mod;

static CANCEL_TOSS: AtomicBool = AtomicBool::new(false);

fn note(line: String) {
    eprintln!("[menuprobe] {line}");
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open("menuprobe.log") {
        let _ = writeln!(f, "{line}");
    }
}

fn stack(host: &dyn ServerHost, id: &str, count: u32) -> Option<ItemStack> {
    let key = Identifier::parse(id).ok().and_then(|i| host.item_key(&i))?;
    ItemStack::new(key, count)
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
        for usage in ["mprobe hopper <who:word>", "mprobe dispenser <who:word>", "mprobe toss <mode:word>"] {
            event.commands.push(Command::op(usage, 2));
        }
    }

    fn run_mod_command(&self, host: &mut dyn ServerHost, event: &mut RunModCommandEvent<'_>) -> Flow {
        if event.command.literals.first().map(String::as_str) != Some("mprobe") {
            return Flow::Continue;
        }
        let sub = event.command.literals.get(1).cloned().unwrap_or_default();
        let arg = words(event).first().cloned().unwrap_or_default();
        match sub.as_str() {
            "hopper" | "dispenser" => {
                let Some(player) = host.players().player_by_name(&arg) else {
                    note(format!("{sub}: no player {arg}"));
                    return Flow::Cancel;
                };
                let uuid = player.uuid();
                let result = if sub == "hopper" {
                    let items = vec![
                        stack(&*host, "minecraft:diamond", 1),
                        stack(&*host, "minecraft:emerald", 2),
                        None,
                        stack(&*host, "minecraft:gold_ingot", 3),
                        None,
                    ];
                    host.open_hopper_menu(uuid, Text::literal("Probe hopper"), items, MenuReplace::CloseFirst)
                } else {
                    let items = (1..=9).map(|n| stack(&*host, "minecraft:arrow", n)).collect();
                    host.open_dispenser_menu(uuid, Text::literal("Probe dispenser"), items, MenuReplace::CloseFirst)
                };
                note(format!("{sub} {arg}: -> {result:?}"));
            }
            "toss" => {
                CANCEL_TOSS.store(arg == "on", Ordering::SeqCst);
                note(format!("toss cancel {}", if arg == "on" { "on" } else { "off" }));
            }
            _ => note(format!("unknown subcommand {sub}")),
        }
        event.cancelled = true;
        Flow::Cancel
    }

    fn menu_clicked(&self, _: &mut dyn ServerHost, event: &mut MenuClickedEvent) {
        note(format!("menu_clicked window {} by {:032x}", event.window, event.uuid));
    }

    fn menu_closed(&self, _: &mut dyn ServerHost, event: &mut MenuClosedEvent) {
        note(format!("menu_closed window {} by {:032x}", event.window, event.uuid));
    }

    fn item_toss(&self, host: &mut dyn ServerHost, event: &mut ItemTossEvent) -> Flow {
        let what = event
            .item
            .stack(&*host)
            .map(|s| format!("{} x{}", s.item().id(&*host), s.count()))
            .unwrap_or_else(|| "?".to_string());
        if !CANCEL_TOSS.load(Ordering::SeqCst) {
            note(format!("toss {what}: let through"));
            return Flow::Continue;
        }
        let asked = event.item.return_on_cancel(host);
        event.cancelled = true;
        note(format!("toss {what}: return_on_cancel -> {asked}, canceled"));
        Flow::Cancel
    }
}
