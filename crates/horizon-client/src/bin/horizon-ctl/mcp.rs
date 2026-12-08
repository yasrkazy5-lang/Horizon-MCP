//! `horizon-ctl mcp`: the Model Context Protocol over stdin and stdout
//! (JSON-RPC 2.0, one message per line, like the launcher's `mcp`), so AI
//! agents can play Horizon. Each tool is a horizon-ctl command from the
//! shared table, run through the same `Session` as the CLI.
use crate::{Session, commands};
use serde_json::{Value, json};

/// What an agent reads before its first call.
const INSTRUCTIONS: &str = "Play Horizon, a Rust reimplementation of Minecraft Java Edition. Start with launch (it finds the game installed by the Horizon launcher and opens or creates a world), then read the world with state, inventory, screen, entities and find_block, and act with goto, look_at_block, break, place, interact, click_slot and click_button. Actions block until they finish and report what happened. Coordinates are block coordinates; yaw 0 faces south (+Z).";

/// The revisions this server advertises: `horizon_mcp` serves them (`2026-07-28` stateless,
/// `2025-06-18` for the clients that still open with `initialize`).
fn server() -> horizon_mcp::Server<'static> {
    horizon_mcp::Server::new("horizon-ctl", horizon_core::release::VERSION, INSTRUCTIONS)
}

fn extra_tools() -> Vec<Value> {
    vec![
        json!({"name":"survival_assessment","description":"Combine player health, food, inventory and nearby entities into one survival snapshot.","inputSchema":{"type":"object","properties":{"radius":{"type":"number","description":"Nearby entity radius in blocks; defaults to 16"}}}}),
        json!({"name":"combat_assessment","description":"Inspect player combat condition and nearby entities before engaging.","inputSchema":{"type":"object","properties":{"radius":{"type":"number","description":"Entity scan radius; defaults to 24"}}}}),
        json!({"name":"exploration_assessment","description":"Summarize player location, dimension, environment and nearby entities for exploration.","inputSchema":{"type":"object","properties":{"radius":{"type":"number","description":"Entity scan radius; defaults to 32"}}}}),
        json!({"name":"building_area_inspection","description":"Inspect a cuboid's non-air blocks and stored light values; requires two opposite block corners.","inputSchema":{"type":"object","properties":{"x1":{"type":"integer"},"y1":{"type":"integer"},"z1":{"type":"integer"},"x2":{"type":"integer"},"y2":{"type":"integer"},"z2":{"type":"integer"}},"required":["x1","y1","z1","x2","y2","z2"]}}),
        json!({"name":"world_performance_report","description":"Combine game status, memory census and performance statistics into one diagnostic report.","inputSchema":{"type":"object","properties":{}}}),
        json!({"name":"recent_activity_report","description":"Combine recent game events and chat/system messages into one activity report.","inputSchema":{"type":"object","properties":{"limit":{"type":"integer","minimum":1,"maximum":100}}}}),
        json!({"name":"target_context_report","description":"Inspect the crosshair target and player state together to give the AI interaction context.","inputSchema":{"type":"object","properties":{}}}),
        json!({"name":"resource_finder","description":"Find the nearest loaded blocks of a requested block type within a chosen radius.","inputSchema":{"type":"object","properties":{"block":{"type":"string","description":"Block ID, such as diamond_ore or oak_log"},"radius":{"type":"integer","minimum":1,"maximum":64}},"required":["block"]}}),
        json!({"name":"inventory_audit","description":"Combine inventory contents and player state to help decide what to keep, equip or gather.","inputSchema":{"type":"object","properties":{}}}),
        json!({"name":"screen_context_report","description":"Combine the active screen, visible buttons, slots and menu details for UI automation.","inputSchema":{"type":"object","properties":{}}}),
        json!({"name":"mine_block_workflow","description":"Inspect a specific block, walk within mining reach, mine it, collect nearby drops, and inspect the position again. Stops before mining if the target is air or cannot be identified.","inputSchema":{"type":"object","properties":{"x":{"type":"integer","description":"Target block X coordinate"},"y":{"type":"integer","description":"Target block Y coordinate"},"z":{"type":"integer","description":"Target block Z coordinate"}},"required":["x","y","z"]}}),
        json!({"name":"place_block_workflow","description":"Inspect a target position, refuse to overwrite a non-air block, place the held item or a requested hotbar item, then inspect the result to verify placement.","inputSchema":{"type":"object","properties":{"x":{"type":"integer","description":"Target block X coordinate"},"y":{"type":"integer","description":"Target block Y coordinate"},"z":{"type":"integer","description":"Target block Z coordinate"},"item":{"type":"string","description":"Optional item ID to select from the hotbar before placement"}},"required":["x","y","z"]}}),
        json!({"name":"world_checkpoint","description":"Save the open world, then capture player state, inventory and recent events as one checkpoint.","inputSchema":{"type":"object","properties":{}}}),
        json!({"name":"travel_and_verify","description":"Navigate to exact coordinates, then return the resulting player state and target context.","inputSchema":{"type":"object","properties":{"x":{"type":"integer"},"y":{"type":"integer"},"z":{"type":"integer"},"sprint":{"type":"boolean"}},"required":["x","y","z"]}}),
        json!({"name":"region_survey","description":"Inspect non-air blocks and light values across a bounded cuboid. Maximum volume is 32768 blocks.","inputSchema":{"type":"object","properties":{"x1":{"type":"integer"},"y1":{"type":"integer"},"z1":{"type":"integer"},"x2":{"type":"integer"},"y2":{"type":"integer"},"z2":{"type":"integer"}},"required":["x1","y1","z1","x2","y2","z2"]}}),
        json!({"name":"loot_collection_report","description":"Record inventory, collect dropped items in a radius, then report inventory changes.","inputSchema":{"type":"object","properties":{"radius":{"type":"integer","minimum":1,"maximum":32}}}}),
        json!({"name":"combat_engagement_report","description":"Record player condition and nearby entities, hunt the specified entity, then report player and inventory state.","inputSchema":{"type":"object","properties":{"id":{"type":"integer"},"timeout":{"type":"integer","minimum":1,"maximum":120}},"required":["id"]}}),
        json!({"name":"interact_and_inspect","description":"Interact with a block and return the resulting screen and menu state.","inputSchema":{"type":"object","properties":{"x":{"type":"integer"},"y":{"type":"integer"},"z":{"type":"integer"},"sneak":{"type":"boolean"}},"required":["x","y","z"]}}),
        json!({"name":"container_audit","description":"Read a container's contents and compare them with the player's current inventory.","inputSchema":{"type":"object","properties":{"x":{"type":"integer"},"y":{"type":"integer"},"z":{"type":"integer"}},"required":["x","y","z"]}}),
        json!({"name":"equip_and_audit","description":"Select a hotbar slot or item and return the resulting inventory and player state.","inputSchema":{"type":"object","properties":{"item":{"type":"string"}},"required":["item"]}}),
        json!({"name":"consume_held_item","description":"Use the currently held item, then report player state and inventory after use.","inputSchema":{"type":"object","properties":{}}}),
        json!({"name":"world_backup_report","description":"Create a backup of the named saved world and return the updated world list.","inputSchema":{"type":"object","properties":{"folder":{"type":"string"}},"required":["folder"]}}),
        json!({"name":"safe_world_exit","description":"Save the current world, then quit the game cleanly.","inputSchema":{"type":"object","properties":{}}}),
        json!({"name":"effect_setup_report","description":"Apply a status effect and report active effects plus player state.","inputSchema":{"type":"object","properties":{"effect":{"type":"string"},"seconds":{"type":"integer","minimum":1,"maximum":3600},"amplifier":{"type":"integer","minimum":0,"maximum":255}},"required":["effect"]}}),
        json!({"name":"bulk_build_report","description":"Fill a cuboid with a block, then inspect the resulting non-air block counts.","inputSchema":{"type":"object","properties":{"x1":{"type":"integer"},"y1":{"type":"integer"},"z1":{"type":"integer"},"x2":{"type":"integer"},"y2":{"type":"integer"},"z2":{"type":"integer"},"block":{"type":"string"}},"required":["x1","y1","z1","x2","y2","z2","block"]}}),
        json!({"name":"performance_baseline","description":"Reset frame statistics, run a timed benchmark, then collect current performance and memory reports.","inputSchema":{"type":"object","properties":{"seconds":{"type":"integer","minimum":1,"maximum":60}}}}),
        json!({"name":"settings_snapshot","description":"Return the current game options and Horizon graphics settings together.","inputSchema":{"type":"object","properties":{}}}),
        json!({"name":"touch_control_audit","description":"Inspect the mobile touch-control layout and current screen widgets.","inputSchema":{"type":"object","properties":{}}}),
        json!({"name":"chat_send_verify","description":"Send a chat line, then retrieve recent messages to confirm what the game displayed.","inputSchema":{"type":"object","properties":{"text":{"type":"string"}},"required":["text"]}}),
        json!({"name":"input_cleanup","description":"Stop any running movement/action and release all held keys and mouse buttons.","inputSchema":{"type":"object","properties":{}}}),
        json!({"name":"time_change_report","description":"Set the world time and return the resulting world/player state.","inputSchema":{"type":"object","properties":{"ticks":{"type":"integer","minimum":0,"maximum":24000}},"required":["ticks"]}}),
        json!({"name":"inventory_drop_audit","description":"Capture inventory, drop the held item or stack, then report the resulting inventory.","inputSchema":{"type":"object","properties":{"all":{"type":"boolean"}}}}),

        json!({"name":"game_sequence","description":"Execute a bounded ordered sequence of typed game actions. Stops on the first failed step and returns every completed step result.","inputSchema":{"type":"object","properties":{"steps":{"type":"array","minItems":1,"maxItems":20,"items":{"type":"object","properties":{"action":{"type":"string","enum":["move","jump","wait","goto","look","turn"]},"direction":{"type":"string","enum":["forward","back","left","right"]},"seconds":{"type":"number","minimum":0.1,"maximum":10},"ticks":{"type":"integer","minimum":1,"maximum":1200},"x":{"type":"integer"},"y":{"type":"integer"},"z":{"type":"integer"},"yaw":{"type":"number"},"pitch":{"type":"number"},"dyaw":{"type":"number"},"dpitch":{"type":"number"},"sprint":{"type":"boolean"},"sneak":{"type":"boolean"}},"required":["action"]}}},"required":["steps"]}}),
        json!({"name":"game_follow_entity","description":"Follow a nearby player or mob by refreshing its position and pathfinding toward it for a bounded duration. Stops if the entity disappears.","inputSchema":{"type":"object","properties":{"id":{"type":"integer"},"duration":{"type":"integer","minimum":1,"maximum":30},"stop_distance":{"type":"number","minimum":1,"maximum":8}},"required":["id"]}}),
        json!({"name":"game_combat_ai","description":"Check player health before combat. If health is low, retreat or optionally raise a held shield; otherwise engage the specified entity.","inputSchema":{"type":"object","properties":{"id":{"type":"integer"},"min_health":{"type":"number","minimum":1,"maximum":20},"shield_item":{"type":"string"},"timeout":{"type":"integer","minimum":1,"maximum":60}},"required":["id"]}}),
        json!({"name":"game_emergency","description":"Read player health and take a bounded emergency action: retreat when health is low, optionally select and hold a supplied shield item, and report the result.","inputSchema":{"type":"object","properties":{"min_health":{"type":"number","minimum":1,"maximum":20},"retreat_seconds":{"type":"integer","minimum":1,"maximum":8},"shield_item":{"type":"string"}}}}),

        json!({"name":"player_input","description":"Hold several movement keys at the same time for a bounded duration, then release all inputs even if the wait fails. Useful for combinations such as W+Shift+Space.","inputSchema":{"type":"object","properties":{"keys":{"type":"array","items":{"type":"string","enum":["w","a","s","d","space","shift","ctrl","alt"]},"minItems":1,"maxItems":6},"duration":{"type":"number","minimum":0.05,"maximum":5}},"required":["keys"]}}),
        json!({"name":"combat_block","description":"Raise or hold the currently selected shield/item by holding use-item for a bounded duration. Optionally select a shield item first.","inputSchema":{"type":"object","properties":{"shield_item":{"type":"string"},"duration":{"type":"number","minimum":0.2,"maximum":5}}}}),
        json!({"name":"combat_target_info","description":"Find a specific nearby entity and return its raw entity data, including health and distance when the game exposes them, alongside the player's state.","inputSchema":{"type":"object","properties":{"id":{"type":"integer"},"radius":{"type":"integer","minimum":1,"maximum":64}},"required":["id"]}}),
        json!({"name":"combat_dodge","description":"Perform a short evasive movement in a chosen direction, sprinting and jumping, with a strict duration limit.","inputSchema":{"type":"object","properties":{"direction":{"type":"string","enum":["left","right","back","forward"]},"duration":{"type":"number","minimum":0.2,"maximum":2}}}}),
        json!({"name":"inventory_equip","description":"Move an item from an inventory slot onto the chosen armor slot (head, chest, legs or feet), using the game's normal slot-click behavior.","inputSchema":{"type":"object","properties":{"item_slot":{"type":"integer","minimum":0,"maximum":35},"armor_slot":{"type":"string","enum":["head","chest","legs","feet"]}},"required":["item_slot","armor_slot"]}}),
        json!({"name":"inventory_swap_hands","description":"Swap the main-hand and off-hand items using Minecraft's default swap-hands key (F).","inputSchema":{"type":"object","properties":{}}}),
        json!({"name":"inventory_control","description":"Manage the player inventory in a bounded batch: click or split stacks, place one item, move or swap stacks between hotbar/main inventory/armor/offhand slots, shift-transfer stacks, select hotbar items, swap hands, and drop held items. Slots: 0-8 hotbar, 9-35 main inventory, 500-503 armor, 504 offhand. Start with the inventory screen closed.","inputSchema":{"type":"object","properties":{"operations":{"type":"array","minItems":1,"maxItems":30,"items":{"type":"object","properties":{"action":{"type":"string","enum":["click","right_click","shift_click","move","swap","split_stack","place_one","select_hotbar","swap_hands","drop_held","drop_held_stack"]},"slot":{"type":"integer","minimum":0,"maximum":504},"from":{"type":"integer","minimum":0,"maximum":504},"to":{"type":"integer","minimum":0,"maximum":504},"hotbar_slot":{"type":"integer","minimum":0,"maximum":8}},"required":["action"]}}},"required":["operations"]}}),

        json!({"name":"crafting_inventory","description":"Craft using the player's 2x2 personal crafting grid. Provide four cells in row-major order; each non-null cell is the source inventory slot (0-35) supplying one ingredient. Null means empty. The tool places ingredients, shift-clicks the result to craft as many as possible, then reports inventory and menu state.","inputSchema":{"type":"object","properties":{"grid":{"type":"array","minItems":4,"maxItems":4,"items":{"type":["integer","null"],"minimum":0,"maximum":35}}},"required":["grid"]}}),
        json!({"name":"crafting_table","description":"Craft using an already placed crafting table. Opens the table at x,y,z, uses its 3x3 grid, places ingredients from inventory slots 0-35 in row-major order (null means empty), then shift-clicks the result to craft as many as possible.","inputSchema":{"type":"object","properties":{"x":{"type":"integer"},"y":{"type":"integer"},"z":{"type":"integer"},"grid":{"type":"array","minItems":9,"maxItems":9,"items":{"type":["integer","null"],"minimum":0,"maximum":35}}},"required":["x","y","z","grid"]}}),

        json!({"name":"entity_interaction_verify","description":"Safely find a nearby entity by ID, interact with it once, then report the interaction result, player state, inventory and recent events. Useful for villagers, mounts and other interactable mobs.","inputSchema":{"type":"object","properties":{"id":{"type":"integer","description":"Entity ID from the entities tool"},"radius":{"type":"integer","minimum":1,"maximum":64,"description":"Search radius; defaults to 16 blocks"}},"required":["id"]}}),
        json!({"name":"respawn_recovery_workflow","description":"Recover after death: request respawn, wait until the player and world are ready, then report player state, inventory and recent respawn events. Call only while the death screen is open.","inputSchema":{"type":"object","properties":{}}}),
        json!({"name":"game_session_diagnostics","description":"Collect a compact troubleshooting bundle for the current game session: protocol/game hello, runtime status, recent events, recent input origins and the last 80 log lines.","inputSchema":{"type":"object","properties":{}}}),    ]
}

fn is_extra_tool(name: &str) -> bool {
    matches!(name, "survival_assessment" | "combat_assessment" | "exploration_assessment" |
        "building_area_inspection" | "world_performance_report" | "recent_activity_report" |
        "target_context_report" | "resource_finder" | "inventory_audit" | "screen_context_report" |
        "world_checkpoint" | "travel_and_verify" | "region_survey" | "loot_collection_report" | "combat_engagement_report" | "interact_and_inspect" | "container_audit" | "equip_and_audit" | "consume_held_item" | "world_backup_report" | "safe_world_exit" | "effect_setup_report" | "bulk_build_report" | "performance_baseline" | "settings_snapshot" | "touch_control_audit" | "chat_send_verify" | "input_cleanup" | "time_change_report" | "inventory_drop_audit" | "game_follow_entity" | "game_combat_ai" | "game_emergency" | "game_sequence" | "player_input" | "combat_block" | "combat_target_info" | "combat_dodge" | "inventory_equip" | "inventory_swap_hands" | "inventory_control" | "crafting_inventory" | "crafting_table" | "entity_interaction_verify" | "respawn_recovery_workflow" | "game_session_diagnostics")
}

fn tools() -> Vec<Value> {
    let mut result: Vec<Value> = commands::COMMANDS
        .iter()
        .filter(|c| c.mcp)
        .map(|c| {
            let mut description = format!("{}. Usage: horizon-ctl {}", capital(c.summary), c.usage);
            if !c.details.is_empty() {
                description.push_str(". ");
                description.push_str(c.details);
            }
            let mut schema = commands::schema(c);
            if c.name == "screenshot" {
                schema = json!({ "type": "object", "properties": {} });
                description = "Capture the game window and return it as a PNG image.".into();
            }
            let mut tool = json!({ "name": commands::tool_name(c), "description": description, "inputSchema": schema });
            if let Some(out) = commands::reply_schema(c) {
                tool["outputSchema"] = out;
            }
            if commands::DESTRUCTIVE.contains(&c.name) {
                tool["annotations"] = json!({ "destructiveHint": true });
            } else if commands::OPEN_WORLD.contains(&c.name) {
                tool["annotations"] = json!({ "openWorldHint": true });
            }
            tool
        })
        .collect();
    result.extend(extra_tools());
    result
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_uppercase().chain(c).collect())
        .unwrap_or_default()
}

pub use horizon_client::control::base64;

/// Under `--paced`, whether a tool runs without the world moving: it only reads, or it
/// manages the session or the pause itself.
fn still(cmd: &commands::Cmd) -> bool {
    matches!(cmd.group, commands::Group::Observe)
        || matches!(
            cmd.name,
            "hello"
                | "status"
                | "worlds"
                | "logs"
                | "save"
                | "launch"
                | "quit"
                | "pause"
                | "resume"
                | "inventory"
                | "ui"
        )
}

/// Find the block identifier in a block-inspection reply.
fn block_identifier(value: &Value) -> Option<&str> {
    match value {
        Value::Object(map) => {
            if let Some(Value::String(name)) = map.get("block") {
                return Some(name);
            }
            map.values().find_map(block_identifier)
        }
        Value::Array(items) => items.iter().find_map(block_identifier),
        _ => None,
    }
}

fn is_air_identifier(name: &str) -> bool {
    matches!(name.rsplit(':').next().unwrap_or(name), "air" | "cave_air" | "void_air")
}

fn entity_by_id(reply: &Value, id: i64) -> Option<Value> {
    reply["entities"].as_array()?.iter().find(|e| e["id"].as_i64() == Some(id)).cloned()
}

/// Prefer explicit player health; never infer it from a crosshair target or nearby entity.
fn player_health(state: &Value) -> Option<f64> {
    state["player"]["health"].as_f64()
        .or_else(|| state["player"]["health"].as_i64().map(|v| v as f64))
        .or_else(|| state["health"].as_f64())
        .or_else(|| state["health"].as_i64().map(|v| v as f64))
}

impl Session {
    /// The screen the game shows, if it answers.
    fn screen_now(&mut self) -> Option<String> {
        let reply = self.run(&["screen".to_owned()]).ok()?;
        reply["screen"].as_str().map(str::to_owned)
    }

    /// `--paced`: an agent thinks between tool calls, often for many seconds, and in single
    /// player the world went on without it (a mob kept hitting). The pause menu stops a
    /// single-player world as vanilla's does; it is opened after an action and closed before
    /// the next, only when the game is playing (not over another menu, nor a pause a person
    /// opened). Reading tools leave it open. A LAN or server world does not stop.
    fn call(&mut self, name: &str, args: &Value) -> (Vec<Value>, bool) {
        let cmd = commands::COMMANDS
            .iter()
            .find(|c| c.mcp && commands::tool_name(c) == name);
        let pace = self.paced && cmd.is_some_and(|c| !still(c));
        if pace && std::mem::take(&mut self.held) && self.screen_now().as_deref() == Some("paused")
        {
            let _ = self.run(&["resume".to_owned()]);
        }
        let out = self.call_tool(name, args);
        if pace && self.screen_now().as_deref() == Some("playing") {
            self.held = self.run(&["pause".to_owned()]).is_ok();
        }
        out
    }

    /// Composite tools expose common multi-query workflows as one AI call.
    fn call_extra_tool(&mut self, name: &str, args: &Value) -> Result<Value, crate::Failure> {
        let run = |this: &mut Self, words: &[&str]| this.run(&words.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>());
        let number = |key: &str, default: i64, min: i64, max: i64| -> Result<i64, crate::Failure> {
            let value = args.get(key).and_then(Value::as_i64).unwrap_or(default);
            if value < min || value > max {
                return Err(crate::Failure { reply: json!({"error": format!("{key} must be between {min} and {max}")}), status: 2 });
            }
            Ok(value)
        };
        match name {
            "survival_assessment" => {
                let radius = number("radius", 16, 1, 64)?;
                Ok(json!({"player":run(self,&["state"])?,"inventory":run(self,&["inventory"])?,"nearby_entities":run(self,&["entities",&radius.to_string()])?}))
            }
            "combat_assessment" => {
                let radius = number("radius", 24, 1, 64)?;
                Ok(json!({"player":run(self,&["state"])?,"nearby_entities":run(self,&["entities",&radius.to_string()])?}))
            }
            "exploration_assessment" => {
                let radius = number("radius", 32, 1, 64)?;
                Ok(json!({"player":run(self,&["state"])?,"nearby_entities":run(self,&["entities",&radius.to_string()])?,"world_status":run(self,&["status"])?}))
            }
            "building_area_inspection" => {
                let keys = ["x1","y1","z1","x2","y2","z2"];
                let mut vals = Vec::new();
                for key in keys {
                    let Some(v) = args.get(key).and_then(Value::as_i64) else {
                        return Err(crate::Failure { reply: json!({"error":format!("{key} must be an integer")}), status: 2 });
                    };
                    vals.push(v.to_string());
                }
                let refs: Vec<&str> = vals.iter().map(String::as_str).collect();
                let mut block_words = vec!["blocks"]; block_words.extend(refs.iter().copied());
                let mut light_words = vec!["light"]; light_words.extend(refs.iter().copied());
                Ok(json!({"blocks":run(self,&block_words)?,"light":run(self,&light_words)?}))
            }
            "world_performance_report" => Ok(json!({"status":run(self,&["status"])?,"memory":run(self,&["memory"])?,"statistics":run(self,&["stats"])?})),
            "recent_activity_report" => {
                let limit = number("limit", 20, 1, 100)?;
                Ok(json!({"events":run(self,&["events","--limit",&limit.to_string()])?,"messages":run(self,&["messages",&limit.to_string()])?}))
            }
            "target_context_report" => Ok(json!({"target":run(self,&["looking-at"])?,"player":run(self,&["state"])?})),
            "resource_finder" => {
                let Some(block) = args.get("block").and_then(Value::as_str).filter(|s| !s.trim().is_empty()) else {
                    return Err(crate::Failure { reply: json!({"error":"block is required"}), status: 2 });
                };
                if block.chars().any(char::is_whitespace) {
                    return Err(crate::Failure { reply: json!({"error":"block must be a single block ID"}), status: 2 });
                }
                let radius = number("radius", 32, 1, 64)?;
                Ok(run(self,&["find-block",block,&radius.to_string()])?)
            }
            "inventory_audit" => Ok(json!({"inventory":run(self,&["inventory"])?,"player":run(self,&["state"])?})),
            "screen_context_report" => Ok(json!({"screen":run(self,&["screen"])?,"menu":run(self,&["menu"])?})),
            "mine_block_workflow" => {
                let coord = |key: &str| -> Result<String, crate::Failure> {
                    args.get(key).and_then(Value::as_i64).map(|v| v.to_string()).ok_or_else(|| crate::Failure {
                        reply: json!({"error":format!("{key} must be an integer")}), status: 2
                    })
                };
                let x = coord("x")?;
                let y = coord("y")?;
                let z = coord("z")?;
                let before = run(self,&["block",&x,&y,&z])?;
                let Some(block) = block_identifier(&before) else {
                    return Err(crate::Failure {
                        reply: json!({"error":"Could not identify the target block from the inspection reply; nothing was mined.","inspection":before}),
                        status: 1
                    });
                };
                if is_air_identifier(block) {
                    return Err(crate::Failure {
                        reply: json!({"error":"The target position is air; nothing was mined.","block":block,"inspection":before}),
                        status: 2
                    });
                }
                let movement = run(self,&["goto",&x,&y,&z,"--near","2"])?;
                let mining = run(self,&["break",&x,&y,&z,"--timeout","30"])?;
                let collection = run(self,&["collect","8"])?;
                let after = run(self,&["block",&x,&y,&z])?;
                Ok(json!({
                    "target":{"x":x,"y":y,"z":z},
                    "block_before":block,
                    "inspection_before":before,
                    "movement":movement,
                    "mining":mining,
                    "collection":collection,
                    "inspection_after":after,
                    "verified_removed":block_identifier(&after).is_some_and(is_air_identifier)
                }))
            }
            "place_block_workflow" => {
                let coord = |key: &str| -> Result<String, crate::Failure> {
                    args.get(key).and_then(Value::as_i64).map(|v| v.to_string()).ok_or_else(|| crate::Failure {
                        reply: json!({"error":format!("{key} must be an integer")}), status: 2
                    })
                };
                let x = coord("x")?;
                let y = coord("y")?;
                let z = coord("z")?;
                let before = run(self,&["block",&x,&y,&z])?;
                let Some(block) = block_identifier(&before) else {
                    return Err(crate::Failure {
                        reply: json!({"error":"Could not identify the target position; nothing was placed.","inspection":before}),
                        status: 1
                    });
                };
                if !is_air_identifier(block) {
                    return Err(crate::Failure {
                        reply: json!({"error":"The target position is occupied; refusing to overwrite it.","block":block,"inspection":before}),
                        status: 2
                    });
                }
                let placement = if let Some(item) = args.get("item").and_then(Value::as_str).filter(|s| !s.trim().is_empty()) {
                    if item.chars().any(char::is_whitespace) {
                        return Err(crate::Failure { reply: json!({"error":"item must be a single item ID"}), status: 2 });
                    }
                    run(self,&["place",&x,&y,&z,"--item",item])?
                } else {
                    run(self,&["place",&x,&y,&z])?
                };
                let after = run(self,&["block",&x,&y,&z])?;
                let placed_block = block_identifier(&after);
                Ok(json!({
                    "target":{"x":x,"y":y,"z":z},
                    "inspection_before":before,
                    "placement":placement,
                    "inspection_after":after,
                    "placed_block":placed_block,
                    "verified_placed":placed_block.is_some_and(|name| !is_air_identifier(name))
                }))
            }

            "world_checkpoint" => Ok(json!({"save":run(self,&["save"])?,"player":run(self,&["state"])?,"inventory":run(self,&["inventory"])?,"events":run(self,&["events","--limit","20"])?})),
            "travel_and_verify" => {
                let coord = |key: &str| -> Result<String, crate::Failure> { args.get(key).and_then(Value::as_i64).map(|v|v.to_string()).ok_or_else(|| crate::Failure{reply:json!({"error":format!("{key} must be an integer")}),status:2}) };
                let x=coord("x")?; let y=coord("y")?; let z=coord("z")?;
                let mut words=vec!["goto",x.as_str(),y.as_str(),z.as_str()];
                if args.get("sprint").and_then(Value::as_bool)==Some(true) { words.push("--sprint"); }
                Ok(json!({"navigation":run(self,&words)?,"state":run(self,&["state"])?,"target":run(self,&["looking-at"])?}))
            }
            "region_survey" => {
                let keys=["x1","y1","z1","x2","y2","z2"]; let mut v=Vec::new();
                for k in keys { let n=args.get(k).and_then(Value::as_i64).ok_or_else(||crate::Failure{reply:json!({"error":format!("{k} must be an integer")}),status:2})?; v.push(n.to_string()); }
                let span = |a: &str, b: &str| -> i128 { (a.parse::<i128>().unwrap() - b.parse::<i128>().unwrap()).abs() + 1 };
                let volume=span(&v[3],&v[0]).saturating_mul(span(&v[4],&v[1])).saturating_mul(span(&v[5],&v[2]));
                if volume>32768 { return Err(crate::Failure{reply:json!({"error":"cuboid exceeds 32768 blocks"}),status:2}); }
                let r:Vec<&str>=v.iter().map(String::as_str).collect(); let mut b=vec!["blocks"]; b.extend(r.iter().copied()); let mut l=vec!["light"]; l.extend(r.iter().copied());
                Ok(json!({"blocks":run(self,&b)?,"light":run(self,&l)?}))
            }
            "loot_collection_report" => { let radius=number("radius",8,1,32)?; let before=run(self,&["inventory"])?; let collection=run(self,&["collect",&radius.to_string()])?; Ok(json!({"inventory_before":before,"collection":collection,"inventory_after":run(self,&["inventory"])?})) }
            "combat_engagement_report" => {
                let id=args.get("id").and_then(Value::as_i64).ok_or_else(||crate::Failure{reply:json!({"error":"id must be an integer entity ID"}),status:2})?;
                let timeout=number("timeout",30,1,120)?;
                let before=run(self,&["state"])?; let nearby=run(self,&["entities","32"])?;
                let hunt=run(self,&["hunt",&id.to_string(),"--timeout",&timeout.to_string()])?;
                Ok(json!({"state_before":before,"nearby_entities":nearby,"hunt":hunt,"state_after":run(self,&["state"])?,"inventory_after":run(self,&["inventory"])?}))
            }
            "interact_and_inspect" => {
                let c=|k:&str|args.get(k).and_then(Value::as_i64).map(|v|v.to_string()).ok_or_else(||crate::Failure{reply:json!({"error":format!("{k} must be an integer")}),status:2});
                let x=c("x")?;let y=c("y")?;let z=c("z")?; let mut w=vec!["interact",x.as_str(),y.as_str(),z.as_str()]; if args.get("sneak").and_then(Value::as_bool)==Some(true){w.push("--sneak");}
                let action=run(self,&w)?; Ok(json!({"interaction":action,"screen":run(self,&["screen"])?,"menu":run(self,&["menu"])?}))
            }
            "container_audit" => {
                let c=|k:&str|args.get(k).and_then(Value::as_i64).map(|v|v.to_string()).ok_or_else(||crate::Failure{reply:json!({"error":format!("{k} must be an integer")}),status:2});
                let x=c("x")?;let y=c("y")?;let z=c("z")?;
                Ok(json!({"container":run(self,&["container",&x,&y,&z])?,"player_inventory":run(self,&["inventory"])?}))
            }
            "equip_and_audit" => {
                let item=args.get("item").and_then(Value::as_str).filter(|s|!s.trim().is_empty()).ok_or_else(||crate::Failure{reply:json!({"error":"item is required"}),status:2})?;
                if item.chars().any(char::is_whitespace){return Err(crate::Failure{reply:json!({"error":"item must be a single item ID or slot number"}),status:2});}
                let selected=run(self,&["select",item])?; Ok(json!({"selection":selected,"inventory":run(self,&["inventory"])?,"player":run(self,&["state"])?}))
            }
            "consume_held_item" => { let before=run(self,&["inventory"])?; let use_result=run(self,&["use-item"])?; Ok(json!({"inventory_before":before,"use":use_result,"state_after":run(self,&["state"])?,"inventory_after":run(self,&["inventory"])?})) }
            "world_backup_report" => {
                let folder=args.get("folder").and_then(Value::as_str).filter(|s|!s.trim().is_empty()).ok_or_else(||crate::Failure{reply:json!({"error":"folder is required"}),status:2})?;
                if folder.contains('/')||folder.contains('\\')||folder=="."||folder==".." {return Err(crate::Failure{reply:json!({"error":"folder must be a saved-world folder name"}),status:2});}
                let backup=run(self,&["world-backup",folder])?; Ok(json!({"backup":backup,"worlds":run(self,&["worlds"])?}))
            }
            "safe_world_exit" => Ok(json!({"save":run(self,&["save"])?,"quit":run(self,&["quit"])?})),
            "effect_setup_report" => {
                let effect=args.get("effect").and_then(Value::as_str).filter(|s|!s.trim().is_empty()).ok_or_else(||crate::Failure{reply:json!({"error":"effect is required"}),status:2})?;
                if effect.chars().any(char::is_whitespace){return Err(crate::Failure{reply:json!({"error":"effect must be a single effect ID"}),status:2});}
                let seconds=number("seconds",30,1,3600)?; let amp=number("amplifier",0,0,255)?;
                let applied=run(self,&["effect",effect,&seconds.to_string(),&amp.to_string()])?;
                Ok(json!({"effect":applied,"active_effects":run(self,&["effects"])?,"player":run(self,&["state"])?}))
            }
            "bulk_build_report" => {
                let keys=["x1","y1","z1","x2","y2","z2"];let mut v=Vec::new();
                for k in keys {let n=args.get(k).and_then(Value::as_i64).ok_or_else(||crate::Failure{reply:json!({"error":format!("{k} must be an integer")}),status:2})?;v.push(n.to_string());}
                let block=args.get("block").and_then(Value::as_str).filter(|s|!s.trim().is_empty()).ok_or_else(||crate::Failure{reply:json!({"error":"block is required"}),status:2})?;
                if block.chars().any(char::is_whitespace){return Err(crate::Failure{reply:json!({"error":"block must be a single block state"}),status:2});}
                let mut w=vec!["fill"];w.extend(v.iter().map(String::as_str));w.push(block);let fill=run(self,&w)?;
                let r:Vec<&str>=v.iter().map(String::as_str).collect();let mut b=vec!["blocks"];b.extend(r);
                Ok(json!({"fill":fill,"verification":run(self,&b)?}))
            }
            "performance_baseline" => {let secs=number("seconds",5,1,60)?;let reset=run(self,&["stats","reset"])?;let benchmark=run(self,&["bench",&secs.to_string()])?;Ok(json!({"reset":reset,"benchmark":benchmark,"performance":run(self,&["perf"])?,"memory":run(self,&["memory"])?}))}
            "settings_snapshot" => Ok(json!({"game_options":run(self,&["options-get"])?,"graphics_options":run(self,&["graphics-get"])?})),
            "touch_control_audit" => Ok(json!({"touch_layout":run(self,&["touch-layout"])?,"screen_widgets":run(self,&["ui"])?})),
            "chat_send_verify" => {let msg=args.get("text").and_then(Value::as_str).filter(|s|!s.trim().is_empty()).ok_or_else(||crate::Failure{reply:json!({"error":"text is required"}),status:2})?;let sent=run(self,&["chat",msg])?;Ok(json!({"sent":sent,"recent_messages":run(self,&["messages","10"])?}))}
            "input_cleanup" => Ok(json!({"stop":run(self,&["stop"])?,"release":run(self,&["release"])?})),
            "time_change_report" => {let ticks=args.get("ticks").and_then(Value::as_i64).ok_or_else(||crate::Failure{reply:json!({"error":"ticks must be an integer"}),status:2})?;let changed=run(self,&["time",&ticks.to_string()])?;Ok(json!({"time_change":changed,"state":run(self,&["state"])?}))}

            "game_sequence" => {
                let steps=args.get("steps").and_then(Value::as_array).filter(|v|!v.is_empty() && v.len()<=20).ok_or_else(||crate::Failure{reply:json!({"error":"steps must contain between 1 and 20 action objects"}),status:2})?;
                let mut results=Vec::new();
                for (index,step) in steps.iter().enumerate() {
                    let action=step.get("action").and_then(Value::as_str).unwrap_or("");
                    let result=match action {
                        "move" => {
                            let direction=step.get("direction").and_then(Value::as_str).filter(|d|["forward","back","left","right"].contains(d)).ok_or_else(||crate::Failure{reply:json!({"error":format!("step {} requires a valid direction",index+1)}),status:2})?;
                            let seconds=step.get("seconds").and_then(Value::as_f64).unwrap_or(1.0);
                            if !(0.1..=10.0).contains(&seconds) { return Err(crate::Failure{reply:json!({"error":format!("step {} seconds must be between 0.1 and 10",index+1),"completed":results}),status:2}); }
                            let seconds_arg=seconds.to_string();
                            let mut w=vec!["move",direction,seconds_arg.as_str()];
                            if step.get("sprint").and_then(Value::as_bool)==Some(true) {w.push("--sprint");}
                            if step.get("sneak").and_then(Value::as_bool)==Some(true) {w.push("--sneak");}
                            run(self,&w)
                        }
                        "jump" => run(self,&["jump"]),
                        "wait" => {
                            let ticks=step.get("ticks").and_then(Value::as_i64).unwrap_or(20);
                            if !(1..=1200).contains(&ticks) { return Err(crate::Failure{reply:json!({"error":format!("step {} ticks must be between 1 and 1200",index+1),"completed":results}),status:2}); }
                            run(self,&["wait",&ticks.to_string()])
                        }
                        "goto" => {
                            let c=|k:&str|step.get(k).and_then(Value::as_i64).map(|v|v.to_string()).ok_or_else(||crate::Failure{reply:json!({"error":format!("step {} requires integer {k}",index+1),"completed":results}),status:2});
                            let x=c("x")?;let y=c("y")?;let z=c("z")?;
                            run(self,&["goto",&x,&y,&z])
                        }
                        "look" => {
                            let yaw=step.get("yaw").and_then(Value::as_f64).ok_or_else(||crate::Failure{reply:json!({"error":format!("step {} requires yaw",index+1),"completed":results}),status:2})?;
                            let pitch=step.get("pitch").and_then(Value::as_f64).ok_or_else(||crate::Failure{reply:json!({"error":format!("step {} requires pitch",index+1),"completed":results}),status:2})?;
                            run(self,&["look",&yaw.to_string(),&pitch.to_string()])
                        }
                        "turn" => {
                            let dyaw=step.get("dyaw").and_then(Value::as_f64).ok_or_else(||crate::Failure{reply:json!({"error":format!("step {} requires dyaw",index+1),"completed":results}),status:2})?;
                            let dpitch=step.get("dpitch").and_then(Value::as_f64).ok_or_else(||crate::Failure{reply:json!({"error":format!("step {} requires dpitch",index+1),"completed":results}),status:2})?;
                            let seconds=step.get("seconds").and_then(Value::as_f64).unwrap_or(0.5);
                            if !(0.1..=10.0).contains(&seconds) { return Err(crate::Failure{reply:json!({"error":format!("step {} seconds must be between 0.1 and 10",index+1),"completed":results}),status:2}); }
                            run(self,&["turn",&dyaw.to_string(),&dpitch.to_string(),"--over",&seconds.to_string()])
                        }
                        _ => return Err(crate::Failure{reply:json!({"error":format!("step {} has unsupported action {action}",index+1),"completed":results}),status:2})
                    };
                    match result {
                        Ok(value)=>results.push(json!({"step":index+1,"action":action,"result":value})),
                        Err(f)=>return Err(crate::Failure{reply:json!({"error":format!("step {} failed",index+1),"failed_step":index+1,"completed":results,"cause":f.reply}),status:f.status})
                    }
                }
                Ok(json!({"ok":true,"completed_steps":results.len(),"results":results}))
            }
            "game_follow_entity" => {
                let id=args.get("id").and_then(Value::as_i64).ok_or_else(||crate::Failure{reply:json!({"error":"id must be an integer entity ID"}),status:2})?;
                let duration=number("duration",10,1,30)?;
                let stop_distance=args.get("stop_distance").and_then(Value::as_f64).unwrap_or(2.5);
                if !(1.0..=8.0).contains(&stop_distance) { return Err(crate::Failure{reply:json!({"error":"stop_distance must be between 1 and 8"}),status:2}); }
                let deadline=std::time::Instant::now()+std::time::Duration::from_secs(duration as u64);
                let mut steps=0; let mut last=Value::Null; let mut navigation=Value::Null;
                loop {
                    let scan=run(self,&["entities","48"])?;
                    let Some(entity)=entity_by_id(&scan,id) else {
                        return Ok(json!({"followed":false,"reason":"entity_not_found","steps":steps,"last_seen":last}));
                    };
                    last=entity.clone();
                    let distance=entity["distance"].as_f64().unwrap_or(f64::MAX);
                    if distance<=stop_distance { return Ok(json!({"followed":true,"reason":"within_stop_distance","steps":steps,"distance":distance,"entity":last,"navigation":navigation})); }
                    let pos=entity["pos"].as_array().filter(|p|p.len()>=3).ok_or_else(||crate::Failure{reply:json!({"error":"entity reply has no 3D position","entity":entity}),status:1})?;
                    let xyz:Vec<String>=pos.iter().take(3).map(|v|v.to_string()).collect();
                    navigation=run(self,&["goto",&xyz[0],&xyz[1],&xyz[2],"--near",&stop_distance.to_string(),"--timeout","3"])?;
                    steps+=1;
                    if std::time::Instant::now()>=deadline { break; }
                }
                Ok(json!({"followed":true,"reason":"duration_reached","steps":steps,"last_seen":last,"navigation":navigation}))
            }
            "game_combat_ai" => {
                let id=args.get("id").and_then(Value::as_i64).ok_or_else(||crate::Failure{reply:json!({"error":"id must be an integer entity ID"}),status:2})?;
                let min_health=args.get("min_health").and_then(Value::as_f64).unwrap_or(8.0);
                if !(1.0..=20.0).contains(&min_health) { return Err(crate::Failure{reply:json!({"error":"min_health must be between 1 and 20"}),status:2}); }
                let state=run(self,&["state"])?;
                let health=player_health(&state).ok_or_else(||crate::Failure{reply:json!({"error":"player health is not present in the state reply; refusing autonomous combat","state":state}),status:1})?;
                let inventory=run(self,&["inventory"])?;
                if health<=min_health {
                    let mut shield=Value::Null;
                    if let Some(item)=args.get("shield_item").and_then(Value::as_str).filter(|v|!v.trim().is_empty()) {
                        if item.chars().any(char::is_whitespace) { return Err(crate::Failure{reply:json!({"error":"shield_item must be a single item ID"}),status:2}); }
                        let _selected=run(self,&["select",item])?;
                        shield=run(self,&["use-item","--hold","2"])?;
                    }
                    let retreat=run(self,&["move","back","3","--sprint"])?;
                    Ok(json!({"decision":"retreat","health":health,"threshold":min_health,"retreat":retreat,"shield_action":shield,"inventory_before":inventory,"state_after":run(self,&["state"])?}))
                } else {
                    let timeout=number("timeout",30,1,60)?;
                    let target=run(self,&["entities","48"])?;
                    if entity_by_id(&target,id).is_none() { return Err(crate::Failure{reply:json!({"error":"target entity is not nearby","entities":target}),status:1}); }
                    let combat=run(self,&["hunt",&id.to_string(),"--timeout",&timeout.to_string()])?;
                    Ok(json!({"decision":"engage","health_before":health,"combat":combat,"state_after":run(self,&["state"])?,"inventory_before":inventory,"inventory_after":run(self,&["inventory"])?}))
                }
            }
            "game_emergency" => {
                let min_health=args.get("min_health").and_then(Value::as_f64).unwrap_or(8.0);
                if !(1.0..=20.0).contains(&min_health) { return Err(crate::Failure{reply:json!({"error":"min_health must be between 1 and 20"}),status:2}); }
                let seconds=number("retreat_seconds",3,1,8)?;
                let state=run(self,&["state"])?;
                let health=player_health(&state).ok_or_else(||crate::Failure{reply:json!({"error":"player health is not present in the state reply; cannot safely choose an emergency action","state":state}),status:1})?;
                if health>min_health { return Ok(json!({"action":"none","reason":"health_above_threshold","health":health,"threshold":min_health,"state":state})); }
                let inventory=run(self,&["inventory"])?;
                let mut shield=Value::Null;
                if let Some(item)=args.get("shield_item").and_then(Value::as_str).filter(|v|!v.trim().is_empty()) {
                    if item.chars().any(char::is_whitespace) { return Err(crate::Failure{reply:json!({"error":"shield_item must be a single item ID"}),status:2}); }
                    let _selected=run(self,&["select",item])?;
                    shield=run(self,&["use-item","--hold","2"])?;
                }
                let retreat=run(self,&["move","back",&seconds.to_string(),"--sprint"])?;
                Ok(json!({"action":"retreat","health_before":health,"threshold":min_health,"retreat":retreat,"shield_action":shield,"inventory_before":inventory,"state_after":run(self,&["state"])?}))
            }
            "inventory_drop_audit" => {let before=run(self,&["inventory"])?;let drop=if args.get("all").and_then(Value::as_bool)==Some(true){run(self,&["drop","all"])?}else{run(self,&["drop"])?};Ok(json!({"inventory_before":before,"drop":drop,"inventory_after":run(self,&["inventory"])?}))}

            "player_input" => {
                let keys=args.get("keys").and_then(Value::as_array).filter(|v|!v.is_empty() && v.len()<=6).ok_or_else(||crate::Failure{reply:json!({"error":"keys must contain 1 to 6 supported key names"}),status:2})?;
                let duration=args.get("duration").and_then(Value::as_f64).unwrap_or(1.0);
                if !(0.05..=5.0).contains(&duration) { return Err(crate::Failure{reply:json!({"error":"duration must be between 0.05 and 5 seconds"}),status:2}); }
                let allowed=["w","a","s","d","space","shift","ctrl","alt"];
                let mut pressed=Vec::<String>::new();
                for value in keys {
                    let key=value.as_str().filter(|k|allowed.contains(k)).ok_or_else(||crate::Failure{reply:json!({"error":"unsupported key; use w, a, s, d, space, shift, ctrl or alt"}),status:2})?;
                    if pressed.iter().any(|v|v==key) { return Err(crate::Failure{reply:json!({"error":format!("duplicate key: {key}")}),status:2}); }
                    pressed.push(key.to_owned());
                }
                for key in &pressed {
                    if let Err(f)=run(self,&["key",key,"down"]) {
                        let _=run(self,&["release"]);
                        return Err(f);
                    }
                }
                let ticks=((duration*20.0).ceil() as i64).clamp(1,100);
                let wait=run(self,&["wait",&ticks.to_string()]);
                let release=run(self,&["release"]);
                match (wait,release) {
                    (Ok(waited),Ok(released))=>Ok(json!({"keys":pressed,"duration_seconds":duration,"wait":waited,"released":released})),
                    (Err(f),_)=>Err(f),
                    (_,Err(f))=>Err(f),
                }
            }
            "combat_block" => {
                if let Some(item)=args.get("shield_item").and_then(Value::as_str).filter(|v|!v.trim().is_empty()) {
                    if item.chars().any(char::is_whitespace) { return Err(crate::Failure{reply:json!({"error":"shield_item must be a single item ID"}),status:2}); }
                    run(self,&["select",item])?;
                }
                let duration=args.get("duration").and_then(Value::as_f64).unwrap_or(1.0);
                if !(0.2..=5.0).contains(&duration) { return Err(crate::Failure{reply:json!({"error":"duration must be between 0.2 and 5 seconds"}),status:2}); }
                let hold=duration.to_string();
                let result=run(self,&["use-item","--hold",&hold])?;
                Ok(json!({"blocked_for_seconds":duration,"use_item":result,"state":run(self,&["state"])?}))
            }
            "combat_target_info" => {
                let id=args.get("id").and_then(Value::as_i64).ok_or_else(||crate::Failure{reply:json!({"error":"id must be an integer entity ID"}),status:2})?;
                let radius=number("radius",32,1,64)?;
                let nearby=run(self,&["entities",&radius.to_string()])?;
                let target=entity_by_id(&nearby,id).ok_or_else(||crate::Failure{reply:json!({"error":"target entity was not found within the requested radius","entities":nearby}),status:1})?;
                Ok(json!({"target":target,"player":run(self,&["state"])?}))
            }
            "combat_dodge" => {
                let direction=args.get("direction").and_then(Value::as_str).unwrap_or("back");
                if !["left","right","back","forward"].contains(&direction) { return Err(crate::Failure{reply:json!({"error":"direction must be left, right, back or forward"}),status:2}); }
                let duration=args.get("duration").and_then(Value::as_f64).unwrap_or(0.6);
                if !(0.2..=2.0).contains(&duration) { return Err(crate::Failure{reply:json!({"error":"duration must be between 0.2 and 2 seconds"}),status:2}); }
                let seconds=duration.to_string();
                let movement=run(self,&["move",direction,&seconds,"--sprint","--jump"])?;
                Ok(json!({"direction":direction,"duration_seconds":duration,"movement":movement,"state_after":run(self,&["state"])?}))
            }
            "inventory_equip" => {
                let slot=args.get("item_slot").and_then(Value::as_i64).filter(|v|(0..=35).contains(v)).ok_or_else(||crate::Failure{reply:json!({"error":"item_slot must be an inventory slot from 0 to 35"}),status:2})?;
                let armor=args.get("armor_slot").and_then(Value::as_str).ok_or_else(||crate::Failure{reply:json!({"error":"armor_slot is required"}),status:2})?;
                let armor_slot=match armor {"head"=>"500","chest"=>"501","legs"=>"502","feet"=>"503",_=>return Err(crate::Failure{reply:json!({"error":"armor_slot must be head, chest, legs or feet"}),status:2})};
                let source=slot.to_string();
                let before=run(self,&["inventory"])?;
                run(self,&["open-inventory"])?;
                let picked=match run(self,&["click-slot",&source]) {
                    Ok(value)=>value,
                    Err(f)=>{let _=run(self,&["close"]);return Err(f);}
                };
                let equipped=match run(self,&["click-slot",armor_slot]) {
                    Ok(value)=>value,
                    Err(f)=>{let _=run(self,&["close"]);return Err(f);}
                };
                let closed=run(self,&["close"])?;
                Ok(json!({"inventory_before":before,"source_slot":slot,"armor_slot":armor,"pickup":picked,"equip":equipped,"closed_inventory":closed,"inventory_after":run(self,&["inventory"])?}))
            }
            "inventory_swap_hands" => {
                let result=run(self,&["key","f","tap"])?;
                Ok(json!({"swapped":true,"input":result,"inventory_after":run(self,&["inventory"])?}))
            },

            "entity_interaction_verify" => {
                let id=args.get("id").and_then(Value::as_i64)
                    .ok_or_else(||crate::Failure{reply:json!({"error":"id must be an integer entity ID"}),status:2})?;
                let radius=number("radius",16,1,64)?;
                let nearby=run(self,&["entities",&radius.to_string()])?;
                let target=entity_by_id(&nearby,id).ok_or_else(||crate::Failure{
                    reply:json!({"error":"entity was not found within the requested radius; no interaction was attempted","entities":nearby}),
                    status:1
                })?;
                let interaction=run(self,&["interact-entity",&id.to_string()])?;
                Ok(json!({
                    "target":target,
                    "interaction":interaction,
                    "player_after":run(self,&["state"])?,
                    "inventory_after":run(self,&["inventory"])?,
                    "recent_events":run(self,&["events","--limit","10"])?
                }))
            },
            "respawn_recovery_workflow" => {
                let respawn=run(self,&["respawn"])?;
                let ready=run(self,&["wait-ready","30"])?;
                Ok(json!({
                    "respawn":respawn,
                    "world_ready":ready,
                    "player_after":run(self,&["state"])?,
                    "inventory_after":run(self,&["inventory"])?,
                    "recent_events":run(self,&["events","--limit","20"])?
                }))
            },
            "game_session_diagnostics" => Ok(json!({
                "hello":run(self,&["hello"])?,
                "status":run(self,&["status"])?,
                "recent_events":run(self,&["events","--limit","40"])?,
                "recent_input":run(self,&["input-log","--limit","40"])?,
                "logs":run(self,&["logs","--lines","80"])?
            })),
            "crafting_inventory" | "crafting_table" => {
                let table=name=="crafting_table";
                let grid=args.get("grid").and_then(Value::as_array)
                    .filter(|cells| cells.len()==if table {9} else {4})
                    .ok_or_else(||crate::Failure{reply:json!({"error":if table {"grid must contain exactly 9 cells for the 3x3 crafting table"} else {"grid must contain exactly 4 cells for personal crafting"}}),status:2})?;
                let before=run(self,&["inventory"])?;
                if table {
                    let coord=|key:&str| args.get(key).and_then(Value::as_i64).map(|v|v.to_string())
                        .ok_or_else(||crate::Failure{reply:json!({"error":format!("{key} must be an integer")}),status:2});
                    let x=coord("x")?; let y=coord("y")?; let z=coord("z")?;
                    run(self,&["interact",&x,&y,&z])?;
                } else {
                    run(self,&["open-inventory"])?;
                }
                let mut placements=Vec::<Value>::new();
                for (index,cell) in grid.iter().enumerate() {
                    if cell.is_null() { continue; }
                    let source=cell.as_i64().filter(|v|(0..=35).contains(v))
                        .ok_or_else(||crate::Failure{reply:json!({"error":format!("grid cell {index} must be null or an inventory slot 0-35")}),status:2})?;
                    let target=100+index as i64;
                    let picked=run(self,&["click-slot",&source.to_string()])?;
                    let placed=match run(self,&["click-slot",&target.to_string(),"right"]) {
                        Ok(value)=>value,
                        Err(error)=>{let _=run(self,&["click-slot",&source.to_string()]);let _=run(self,&["close"]);return Err(error);}
                    };
                    let returned=run(self,&["click-slot",&source.to_string()])?;
                    placements.push(json!({"grid_cell":index,"source_inventory_slot":source,"pickup":picked,"placed_one":placed,"returned_remainder":returned}));
                }
                let menu_before=run(self,&["menu"])?;
                let crafted=run(self,&["click-slot","200","shift"])?;
                let menu_after=run(self,&["menu"])?;
                let closed=run(self,&["close"])?;
                Ok(json!({"station":if table {"crafting_table"} else {"personal_2x2"},"inventory_before":before,"ingredient_placements":placements,"menu_before_craft":menu_before,"craft_result_transfer":crafted,"menu_after_craft":menu_after,"inventory_after":run(self,&["inventory"])?,"closed":closed}))
            },
            "inventory_control" => {
                let operations=args.get("operations").and_then(Value::as_array)
                    .filter(|ops| !ops.is_empty() && ops.len() <= 30)
                    .ok_or_else(||crate::Failure{reply:json!({"error":"operations must contain 1 to 30 actions"}),status:2})?;
                let valid_slot=|slot:i64| (0..=35).contains(&slot) || (500..=504).contains(&slot);
                let before=run(self,&["inventory"])?;
                run(self,&["open-inventory"])?;
                let mut completed=Vec::<Value>::new();
                let mut failed:Option<crate::Failure>=None;
                for (index,op) in operations.iter().enumerate() {
                    let action=op.get("action").and_then(Value::as_str).unwrap_or("");
                    let slot=op.get("slot").and_then(Value::as_i64);
                    let from=op.get("from").and_then(Value::as_i64);
                    let to=op.get("to").and_then(Value::as_i64);
                    let hotbar=op.get("hotbar_slot").and_then(Value::as_i64);
                    let result:Result<Value,crate::Failure>=(|| {
                        let click=|this:&mut Self,n:i64,mode:&str| -> Result<Value,crate::Failure> {
                            if !valid_slot(n) { return Err(crate::Failure{reply:json!({"error":"slot must be 0-35 or 500-504"}),status:2}); }
                            match mode {
                                "left"=>run(this,&["click-slot",&n.to_string()]),
                                "right"=>run(this,&["click-slot",&n.to_string(),"right"]),
                                "shift"=>run(this,&["click-slot",&n.to_string(),"shift"]),
                                _=>unreachable!()
                            }
                        };
                        match action {
                            "click" => Ok(json!({"action":action,"slot":slot,"result":click(self,slot.ok_or_else(||crate::Failure{reply:json!({"error":"slot is required"}),status:2})?,"left")?})),
                            "right_click" => Ok(json!({"action":action,"slot":slot,"result":click(self,slot.ok_or_else(||crate::Failure{reply:json!({"error":"slot is required"}),status:2})?,"right")?})),
                            "shift_click" => Ok(json!({"action":action,"slot":slot,"result":click(self,slot.ok_or_else(||crate::Failure{reply:json!({"error":"slot is required"}),status:2})?,"shift")?})),
                            "move" => {
                                let a=from.ok_or_else(||crate::Failure{reply:json!({"error":"from is required"}),status:2})?;
                                let b=to.ok_or_else(||crate::Failure{reply:json!({"error":"to is required"}),status:2})?;
                                if !valid_slot(a)||!valid_slot(b)||a==b { return Err(crate::Failure{reply:json!({"error":"move requires two different valid slots (0-35 or 500-504)"}),status:2}); }
                                let picked=click(self,a,"left")?; let placed=click(self,b,"left")?;
                                Ok(json!({"action":action,"from":a,"to":b,"pickup":picked,"placement":placed}))
                            },
                            "swap" => {
                                let a=from.ok_or_else(||crate::Failure{reply:json!({"error":"from is required"}),status:2})?;
                                let b=to.ok_or_else(||crate::Failure{reply:json!({"error":"to is required"}),status:2})?;
                                if !valid_slot(a)||!valid_slot(b)||a==b { return Err(crate::Failure{reply:json!({"error":"swap requires two different valid slots (0-35 or 500-504)"}),status:2}); }
                                let p=click(self,a,"left")?; let q=click(self,b,"left")?; let z=click(self,a,"left")?;
                                Ok(json!({"action":action,"from":a,"to":b,"steps":[p,q,z]}))
                            },
                            "split_stack" => {
                                let a=slot.ok_or_else(||crate::Failure{reply:json!({"error":"slot is required"}),status:2})?;
                                let p=click(self,a,"right")?;
                                Ok(json!({"action":action,"slot":a,"result":p,"note":"Right-clicking an occupied slot with an empty cursor picks up half the stack."}))
                            },
                            "place_one" => {
                                let a=slot.ok_or_else(||crate::Failure{reply:json!({"error":"slot is required"}),status:2})?;
                                let p=click(self,a,"right")?;
                                Ok(json!({"action":action,"slot":a,"result":p,"note":"Places one item from the carried stack."}))
                            },
                            "select_hotbar" => {
                                let h=hotbar.ok_or_else(||crate::Failure{reply:json!({"error":"hotbar_slot is required (0-8)"}),status:2})?;
                                if !(0..=8).contains(&h) { return Err(crate::Failure{reply:json!({"error":"hotbar_slot must be 0-8"}),status:2}); }
                                let closed=run(self,&["close"])?;
                                let selected=run(self,&["select",&(h+1).to_string()])?;
                                run(self,&["open-inventory"])?;
                                Ok(json!({"action":action,"hotbar_slot":h,"selected":selected,"close_result":closed}))
                            },
                            "swap_hands" => {
                                let closed=run(self,&["close"])?;
                                let swapped=run(self,&["key","f","tap"])?;
                                run(self,&["open-inventory"])?;
                                Ok(json!({"action":action,"swapped":swapped,"close_result":closed}))
                            },
                            "drop_held" | "drop_held_stack" => {
                                let closed=run(self,&["close"])?;
                                let dropped=if action=="drop_held_stack" {run(self,&["drop","all"])?} else {run(self,&["drop"])?};
                                run(self,&["open-inventory"])?;
                                Ok(json!({"action":action,"drop":dropped,"close_result":closed}))
                            },
                            _ => Err(crate::Failure{reply:json!({"error":format!("unsupported inventory action: {action}")}),status:2})
                        }
                    })();
                    match result {
                        Ok(value)=>completed.push(json!({"index":index,"result":value})),
                        Err(error)=>{failed=Some(crate::Failure{reply:json!({"error":error.reply,"failed_operation":index,"completed":completed}),status:error.status});break;}
                    }
                }
                let close=run(self,&["close"]);
                if let Some(error)=failed { return Err(error); }
                Ok(json!({"inventory_before":before,"operations":completed,"inventory_after":run(self,&["inventory"])?,"closed_inventory":close?}))
            }
            _ => Err(crate::Failure { reply: json!({"error":format!("unknown extra tool {name}")}), status: 2 }),
        }
    }

    /// One tool call: (content blocks, is_error).
    fn call_tool(&mut self, name: &str, args: &Value) -> (Vec<Value>, bool) {
        let text = |v: &Value| json!({ "type": "text", "text": serde_json::to_string_pretty(v).unwrap_or_default() });
        if is_extra_tool(name) {
            return match self.call_extra_tool(name, args) {
                Ok(value) => (vec![text(&value)], false),
                Err(f) => (vec![text(&f.reply)], true),
            };
        }
        let Some(cmd) = commands::COMMANDS
            .iter()
            .find(|c| c.mcp && commands::tool_name(c) == name)
        else {
            return (
                vec![text(&json!({ "error": format!("unknown tool {name}") }))],
                true,
            );
        };
        if cmd.name == "screenshot" {
            let path = std::env::temp_dir().join(format!("horizon-ctl-{}.png", std::process::id()));
            let result = if horizon_client::control::is_remote(&self.socket) {
                self.remote_screenshot()
            } else {
                self.run(&["screenshot".to_owned(), path.display().to_string()])
                    .and_then(|reply| {
                        std::fs::read(&path)
                            .map(|png| (reply, png))
                            .map_err(|e| crate::Failure {
                                reply: json!({ "error": format!("{}: {e}", path.display()) }),
                                status: 1,
                            })
                    })
            };
            let _ = std::fs::remove_file(&path);
            return match result {
                Ok((reply, png)) => (
                    vec![
                        json!({ "type": "image", "data": base64(&png), "mimeType": "image/png" }),
                        text(&reply),
                    ],
                    false,
                ),
                Err(f) => (vec![text(&f.reply)], true),
            };
        }
        if cmd.name == "logs" {
            let words = match commands::line_for(cmd, args) {
                Ok(w) => w,
                Err(e) => return (vec![text(&json!({ "error": e, "kind": "usage" }))], true),
            };
            return match self.run(&words) {
                Ok(reply) => (
                    vec![
                        json!({ "type": "text", "text": format!("{}\n\n{}", reply["path"].as_str().unwrap_or_default(), reply["text"].as_str().unwrap_or_default()) }),
                    ],
                    false,
                ),
                Err(f) => (vec![text(&f.reply)], true),
            };
        }
        let mut words = match commands::line_for(cmd, args) {
            Ok(w) => w,
            Err(e) => return (vec![text(&json!({ "error": e, "kind": "usage" }))], true),
        };
        if cmd.name == "launch" {
            // An agent wants a world it can play once the call returns.
            if args.get("wait").and_then(Value::as_bool) != Some(false)
                && !words.contains(&"--wait".to_owned())
            {
                words.push("--wait".into());
            }
            words.push("--no-pause".into());
        }
        match self.run(&words) {
            Ok(reply) => (vec![text(&reply)], false),
            Err(f) => (vec![text(&f.reply)], true),
        }
    }

    /// The two tool methods; `horizon_mcp` answers the protocol's own (`initialize`,
    /// `server/discover`) and frames these results for the revision the request speaks.
    fn handle(&mut self, method: &str, params: &Value) -> Result<Value, (i64, String)> {
        match method {
            "tools/list" => Ok(json!({ "tools": tools() })),
            "tools/call" => {
                let name = params
                    .get("name")
                    .and_then(Value::as_str)
                    .ok_or((-32602, "name is required".to_string()))?;
                if !tools().iter().any(|t| t["name"] == name) {
                    return Err((-32602, format!("Unknown tool {name}")));
                }
                let args = params.get("arguments").cloned().unwrap_or(json!({}));
                let (content, error) = self.call(name, &args);
                let mut result = json!({ "content": content, "isError": error });
                // A tool that declares an outputSchema answers with structuredContent too.
                if !error
                    && tools()
                        .iter()
                        .any(|t| t["name"] == name && t.get("outputSchema").is_some())
                    && let Some(v) = result["content"][0]["text"]
                        .as_str()
                        .and_then(|t| serde_json::from_str::<Value>(t).ok())
                        .filter(Value::is_object)
                {
                    result["structuredContent"] = v;
                }
                Ok(result)
            }
            _ => Err((-32601, format!("Method not found: {method}"))),
        }
    }
}

pub fn serve(session: &mut Session) -> Result<(), String> {
    server().serve(|method, params| session.handle(method, params))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paced_reading_tools_keep_the_world_still() {
        let find = |n: &str| commands::COMMANDS.iter().find(|c| c.name == n).unwrap();
        for n in [
            "state",
            "inventory",
            "entities",
            "events",
            "find-block",
            "pause",
            "save",
        ] {
            assert!(still(find(n)), "{n} should not let time pass");
        }
        let moving = [
            "goto",
            "break",
            "place",
            "attack",
            "wait",
            "wait-for",
            "screenshot",
            "click-slot",
        ];
        for n in moving {
            assert!(!still(find(n)), "{n} needs the world running");
        }
    }

    #[test]
    fn base64_matches_rfc_4648() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn tools_have_schemas_and_unique_names() {
        let list = tools();
        let mut names = std::collections::HashSet::new();
        for t in &list {
            assert!(names.insert(t["name"].as_str().unwrap().to_owned()));
            assert_eq!(t["inputSchema"]["type"], "object");
        }
        let by = |n: &str| list.iter().find(|t| t["name"] == n).unwrap();
        assert_eq!(
            by("hello")["outputSchema"]["required"],
            json!(["protocol", "release", "features"])
        );
        assert_eq!(
            by("status")["outputSchema"]["properties"]["screen"]["type"],
            "string"
        );
        assert!(by("state").get("outputSchema").is_none());
        for want in [
            "survival_assessment",
            "combat_assessment",
            "exploration_assessment",
            "building_area_inspection",
            "world_performance_report",
            "recent_activity_report",
            "target_context_report",
            "resource_finder",
            "inventory_audit",
            "screen_context_report",
            "mine_block_workflow",
            "place_block_workflow",
            "launch",
            "state",
            "goto",
            "break_block",
            "place",
            "click_slot",
            "click_button",
            "screenshot",
            "inventory",
            "logs",
            "menu",
            "chat_log",
            "render_distance",
            "gpu_passes",
            "trace",
            "screenshot_sequence",
            "render_capture",
            "fly",
            "sleep",
        ] {
            let want = if want == "break_block" { "break" } else { want };
            assert!(names.contains(want), "{want}");
        }
    }

    #[test]
    fn mine_block_workflow_is_registered_and_rejects_air_identifiers() {
        let list = tools();
        let tool = list.iter().find(|t| t["name"] == "mine_block_workflow").unwrap();
        assert_eq!(tool["inputSchema"]["required"], json!(["x","y","z"]));
        assert_eq!(tool["inputSchema"]["properties"]["x"]["type"], "integer");
        assert!(is_air_identifier("minecraft:air"));
        assert!(is_air_identifier("minecraft:cave_air"));
        assert!(is_air_identifier("minecraft:void_air"));
        assert!(!is_air_identifier("minecraft:stone"));
        assert_eq!(block_identifier(&json!({"target":{"block":"minecraft:stone"}})), Some("minecraft:stone"));
    }

    #[test]
    fn place_block_workflow_is_registered_with_optional_item() {
        let list = tools();
        let tool = list.iter().find(|t| t["name"] == "place_block_workflow").unwrap();
        assert_eq!(tool["inputSchema"]["required"], json!(["x","y","z"]));
        assert_eq!(tool["inputSchema"]["properties"]["item"]["type"], "string");
        assert!(is_air_identifier("minecraft:air"));
        assert!(!is_air_identifier("minecraft:oak_planks"));
    }


    #[test]
    fn game_sequence_is_registered_and_bounded() {
        let list=tools();
        assert!(list.iter().any(|tool|tool["name"]=="game_sequence"));
        assert!(is_extra_tool("game_sequence"));
        let schema=list.iter().find(|tool|tool["name"]=="game_sequence").unwrap();
        assert_eq!(schema["inputSchema"]["properties"]["steps"]["maxItems"],20);
    }

    #[test]
    fn autonomous_tools_are_registered_and_health_is_fail_closed() {
        let list=tools();
        for name in ["game_follow_entity","game_combat_ai","game_emergency"] {
            assert!(list.iter().any(|tool|tool["name"]==name));
            assert!(is_extra_tool(name));
        }
        assert_eq!(player_health(&json!({"player":{"health":7.5}})),Some(7.5));
        assert_eq!(player_health(&json!({"health":6})),Some(6.0));
        assert_eq!(player_health(&json!({"target":{"health":1},"player":{}})),None);
        let reply=json!({"entities":[{"id":42,"pos":[1,2,3],"health":10}]});
        assert_eq!(entity_by_id(&reply,42).unwrap()["pos"][1],2);
    }


    #[test]
    fn player_combat_and_inventory_tools_are_registered() {
        let list=tools();
        for name in ["player_input","combat_block","combat_target_info","combat_dodge","inventory_equip","inventory_swap_hands","inventory_control","crafting_inventory","crafting_table"] {
            assert!(list.iter().any(|tool|tool["name"]==name),"missing {name}");
            assert!(is_extra_tool(name),"not routed: {name}");
        }
        let input=list.iter().find(|tool|tool["name"]=="player_input").unwrap();
        assert_eq!(input["inputSchema"]["properties"]["keys"]["maxItems"],6);
        let equip=list.iter().find(|tool|tool["name"]=="inventory_equip").unwrap();
        assert_eq!(equip["inputSchema"]["properties"]["item_slot"]["maximum"],35);
        let control=list.iter().find(|tool|tool["name"]=="inventory_control").unwrap();
        assert_eq!(control["inputSchema"]["properties"]["operations"]["maxItems"],30);
        let personal=list.iter().find(|tool|tool["name"]=="crafting_inventory").unwrap();
        assert_eq!(personal["inputSchema"]["properties"]["grid"]["minItems"],4);
        let table=list.iter().find(|tool|tool["name"]=="crafting_table").unwrap();
        assert_eq!(table["inputSchema"]["properties"]["grid"]["maxItems"],9);
        for name in ["entity_interaction_verify","respawn_recovery_workflow","game_session_diagnostics"] {
            assert!(list.iter().any(|tool|tool["name"]==name),"missing {name}");
            assert!(is_extra_tool(name),"not routed: {name}");
        }
        let entity=list.iter().find(|tool|tool["name"]=="entity_interaction_verify").unwrap();
        assert_eq!(entity["inputSchema"]["required"],json!(["id"]));
    }

    #[test]
    fn all_new_workflows_are_registered_and_dispatchable() {
        let list = tools();
        let names = ["world_checkpoint","travel_and_verify","region_survey","loot_collection_report","combat_engagement_report","interact_and_inspect","container_audit","equip_and_audit","consume_held_item","world_backup_report","safe_world_exit","effect_setup_report","bulk_build_report","performance_baseline","settings_snapshot","touch_control_audit","chat_send_verify","input_cleanup","time_change_report","inventory_drop_audit"];
        for name in names {
            assert!(list.iter().any(|tool| tool["name"] == name), "missing {name}");
            assert!(is_extra_tool(name), "not routed to composite dispatch: {name}");
        }
    }

    #[test]
    fn protocol_basics() {
        let mut s = Session::new(std::env::temp_dir().join("horizon-ctl-mcp-test.sock"), None);
        let mut app = |method: &str, params: &Value| s.handle(method, params);
        let server = server();
        let line = |method: &str, params: Value| {
            json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params }).to_string()
        };

        // A client that opens with the handshake revision.
        let init = server
            .handle_line(
                &line("initialize", json!({ "protocolVersion": "2025-06-18" })),
                &mut app,
            )
            .unwrap();
        assert_eq!(init["result"]["protocolVersion"], "2025-06-18");
        assert_eq!(init["result"]["serverInfo"]["name"], "horizon-ctl");

        // A modern client: stateless, and the same tools.
        let mut meta = serde_json::Map::new();
        meta.insert(
            horizon_mcp::VERSION_KEY.to_owned(),
            json!(horizon_mcp::MODERN),
        );
        meta.insert(horizon_mcp::CLIENT_CAPABILITIES_KEY.to_owned(), json!({}));
        let params = json!({ "_meta": Value::Object(meta) });
        let list = server
            .handle_line(&line("tools/list", params), &mut app)
            .unwrap();
        assert_eq!(list["result"]["resultType"], "complete");
        assert!(list["result"]["tools"].as_array().unwrap().len() > 3);

        let r = server
            .handle_line(
                &line(
                    "tools/call",
                    json!({ "name": "goto", "arguments": { "x": 1 } }),
                ),
                &mut app,
            )
            .unwrap();
        assert_eq!(r["result"]["isError"], true);
        assert!(
            r["result"]["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("y is required")
        );
        // No game: a connection error, reported as a tool error.
        let r = server
            .handle_line(
                &line("tools/call", json!({ "name": "state", "arguments": {} })),
                &mut app,
            )
            .unwrap();
        assert_eq!(r["result"]["isError"], true);
        // Methods this server does not have are the protocol's to refuse.
        assert_eq!(
            server
                .handle_line(&line("nope/nope", json!({})), &mut app)
                .unwrap()["error"]["code"],
            json!(-32601)
        );
    }
}
