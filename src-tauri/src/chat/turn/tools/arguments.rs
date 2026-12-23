//! The arguments of a command, as whoever calls it may give them.

use cortex_kernel::tool::ChatTool;
use serde_json::{Map, Value};

use crate::chat::terminal;

/// Read from a background command that gives it, though it is not offered: it only makes the
/// command ask before it starts.
const NETWORK: &str = "network";

/// Takes out of `arguments` every key that `tool` does not offer, when it runs a command. How and
/// where a command runs is for the app to say, in keys it adds after this: the model, a mini app
/// or an interface gives the command and what the tool describes, and nothing else. So the hooks,
/// the rules, the card and the activity log all read what will run.
pub(in crate::chat::turn) fn keep_offered(tool: &ChatTool, arguments: &mut Map<String, Value>) {
    let background = tool.name == terminal::START;
    if !background && !super::task_commands::is_shell(tool) {
        return;
    }
    let offered = &tool.parameters["properties"];
    arguments.retain(|key, _| offered.get(key).is_some() || (background && key == NETWORK));
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::tools::connectors::bash::{BashConnector, ISOLATED_ONLY};
    use crate::tools::registry::Connector;

    fn kept(tool: &ChatTool) -> Vec<String> {
        let given = json!({
            "command": "ls", "timeout": 5, "workdir": ".", "network": true, "script": {},
            (ISOLATED_ONLY): false,
        });
        let mut given = given.as_object().unwrap().clone();
        keep_offered(tool, &mut given);
        given.keys().cloned().collect()
    }

    #[test]
    fn a_command_keeps_only_what_its_tool_offers() {
        let run = &BashConnector::new(true, vec![std::env::temp_dir()]).tools()[0];
        let mut shell = ChatTool {
            name: "bash__run".into(),
            description: String::new(),
            parameters: run.input_schema.clone(),
            connector_id: Some("bash".into()),
            tool_name: "run".into(),
            read_only: false,
        };
        assert_eq!(kept(&shell), ["command", "timeout", "workdir"]);
        assert_eq!(kept(&terminal::definitions()[0]), ["command", "network"]);
        // What another tool gets is its own to read.
        shell.connector_id = Some("server".into());
        assert_eq!(kept(&shell).len(), 6);
    }
}
