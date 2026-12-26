//! Lets an AI control the system, through the Model Context Protocol: JSON-RPC messages,
//! one on each line of the standard input and output.
//!
//! This side runs with the rights of the user. It can look at the system by itself; to change
//! something it hands a request to the service, where a person decides (see `daemon`).

use crate::daemon::{ASK, send};
use crate::{layout, restore, run::output};
use serde_json::{Value, json};
use std::io::{BufRead, Write};

/// The versions of the protocol that work here, newest first.
const VERSIONS: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

const INSTRUCTIONS: &str = "Undora OS, a desktop system based on Debian. The tools whose names begin with \
request_ change the system: they return at once with the number of a request, and a person decides on it. \
Tell the user what you asked for and that they can decide with `sudo undora ai requests`, then look at \
request_status. Do not repeat a request that was denied.";

pub fn serve() -> Result<String, String> {
    let mut output = std::io::stdout().lock();
    for line in std::io::stdin().lock().lines() {
        let line = line.map_err(|error| format!("the connection broke: {error}"))?;
        if line.trim().is_empty() {
            continue;
        }
        if let Some(answer) = answer(&line) {
            writeln!(output, "{answer}")
                .and_then(|()| output.flush())
                .map_err(|error| format!("the connection broke: {error}"))?;
        }
    }
    Ok(String::new())
}

fn answer(line: &str) -> Option<Value> {
    let error = |id: &Value, code: i32, message: &str| {
        Some(json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } }))
    };
    let Ok(message) = serde_json::from_str::<Value>(line) else {
        return error(&Value::Null, -32700, "this is not JSON");
    };
    let id = &message["id"];
    let Some(method) = message["method"].as_str() else {
        // An answer to something this side never asks.
        return if id.is_null() { error(id, -32600, "a method is missing") } else { None };
    };
    if id.is_null() {
        return None; // A notification.
    }
    let parameters = &message["params"];
    let result = match method {
        "initialize" => {
            let wanted = parameters["protocolVersion"].as_str().unwrap_or_default();
            json!({
                "protocolVersion": VERSIONS.iter().find(|version| **version == wanted).unwrap_or(&VERSIONS[0]),
                "capabilities": { "tools": {} },
                "serverInfo": { "name": "undora", "title": "Undora OS", "version": env!("CARGO_PKG_VERSION") },
                "instructions": INSTRUCTIONS,
            })
        }
        "ping" => json!({}),
        "tools/list" => json!({ "tools": tools() }),
        "tools/call" => {
            let name = parameters["name"].as_str().unwrap_or_default();
            if !tools().iter().any(|tool| tool["name"] == name) {
                return error(id, -32602, &format!("there is no tool {name}"));
            }
            let (text, failed) = match call(name, &parameters["arguments"]) {
                Ok(text) => (text, false),
                Err(error) => (error, true),
            };
            json!({ "content": [{ "type": "text", "text": text }], "isError": failed })
        }
        _ => return error(id, -32601, &format!("there is no method {method}")),
    };
    Some(json!({ "jsonrpc": "2.0", "id": id, "result": result }))
}

fn tools() -> Vec<Value> {
    let tool = |name: &str, about: &str, properties: Value, required: &[&str]| {
        let asks = name.starts_with("request_") && name != "request_status";
        json!({
            "name": name,
            "description": about,
            "inputSchema": { "type": "object", "properties": properties, "required": required },
            "annotations": { "readOnlyHint": !asks, "destructiveHint": asks },
        })
    };
    let text = |about: &str| json!({ "type": "string", "description": about });
    let why = text("Why this helps the user, in one sentence that they will read");
    let packages = json!({
        "type": "array", "items": { "type": "string" }, "minItems": 1, "maxItems": 50,
        "description": "Names of Debian packages",
    });
    let number = json!({ "type": "integer", "minimum": 1 });
    vec![
        tool(
            "system_info",
            "The version, the hardware, the memory, the disk and the time zone.",
            json!({}),
            &[],
        ),
        tool("failed_services", "The services that failed.", json!({}), &[]),
        tool("installed_packages", "The packages the user chose to install.", json!({}), &[]),
        tool(
            "search_packages",
            "Looks for packages that can be installed.",
            json!({ "words": text("What to look for, in English") }),
            &["words"],
        ),
        tool("restore_points", "The states the system can go back to.", json!({}), &[]),
        tool(
            "fix_layout",
            "Repairs text typed with the Thai layout instead of the US one, or the other way round.",
            json!({ "text": text("The text") }),
            &["text"],
        ),
        tool(
            "request_install",
            "Asks the person to install packages.",
            json!({ "packages": packages, "why": why }),
            &["packages", "why"],
        ),
        tool(
            "request_remove",
            "Asks the person to remove packages.",
            json!({ "packages": packages, "why": why }),
            &["packages", "why"],
        ),
        tool(
            "request_create_restore_point",
            "Asks the person to keep the present state of the system.",
            json!({ "reason": text("A name for the state"), "why": why }),
            &["reason", "why"],
        ),
        tool(
            "request_restore",
            "Asks the person to go back to a restore point.",
            json!({ "number": number, "why": why }),
            &["number", "why"],
        ),
        tool(
            "request_set_timezone",
            "Asks the person to change the time zone.",
            json!({ "timezone": text("Such as Asia/Bangkok"), "why": why }),
            &["timezone", "why"],
        ),
        tool("request_status", "What became of a request.", json!({ "number": number }), &["number"]),
    ]
}

/// From the text of /proc/meminfo.
fn memory(text: &str) -> String {
    let megabytes = |name: &str| {
        let line = text.lines().find_map(|line| line.strip_prefix(name)?.strip_prefix(':'))?;
        line.trim().strip_suffix(" kB")?.parse::<u64>().ok().map(|size| size * 1024 / 1_000_000)
    };
    match (megabytes("MemTotal"), megabytes("MemAvailable")) {
        (Some(all), Some(free)) => format!("{all} MB, of which {free} MB are available"),
        _ => "unknown".to_string(),
    }
}

/// From the text of /proc/uptime.
fn running_time(text: &str) -> String {
    match text.split('.').next().and_then(|seconds| seconds.parse::<u64>().ok()) {
        Some(seconds) => format!("{} hours, {} minutes", seconds / 3600, seconds / 60 % 60),
        None => "unknown".to_string(),
    }
}

fn call(name: &str, arguments: &Value) -> Result<String, String> {
    let text = |name: &str| arguments[name].as_str().ok_or_else(|| format!("{name} is missing"));
    match name {
        "system_info" => {
            let mut lines = Vec::new();
            for (label, program, options) in [
                ("System", "sh", &["-c", ". /etc/os-release; echo \"$PRETTY_NAME\""][..]),
                ("Kernel", "uname", &["-r"]),
                ("Processors", "nproc", &[]),
                ("Disk", "df", &["-h", "--output=size,used,avail", "/"]),
                ("Time zone", "timedatectl", &["show", "-P", "Timezone"]),
            ] {
                lines.push(format!("{label}: {}", output(program, options).unwrap_or_else(|error| error)));
            }
            let read = |path: &str| std::fs::read_to_string(path).unwrap_or_default();
            lines.push(format!("Memory: {}", memory(&read("/proc/meminfo"))));
            lines.push(format!("Running for: {}", running_time(&read("/proc/uptime"))));
            Ok(lines.join("\n"))
        }
        "failed_services" => {
            let list = output("systemctl", &["--failed", "--no-legend", "--plain", "--no-pager"])?;
            Ok(if list.is_empty() { "none".to_string() } else { list })
        }
        "installed_packages" => output("apt-mark", &["showmanual"]),
        "search_packages" => {
            let words = text("words")?;
            let mut command = vec!["search", "--names-only", "--"];
            command.extend(words.split_whitespace());
            if command.len() == 3 {
                return Err("words is empty".to_string());
            }
            let found = output("apt-cache", &command)?;
            let shown: Vec<&str> = found.lines().take(40).collect();
            Ok(if shown.is_empty() { "nothing found".to_string() } else { shown.join("\n") })
        }
        "restore_points" => {
            let points = restore::list()?;
            let lines =
                points.iter().map(|point| format!("{}: {} {}", point.number, point.created, point.reason));
            Ok(if points.is_empty() { "none".to_string() } else { lines.collect::<Vec<_>>().join("\n") })
        }
        "fix_layout" => Ok(layout::fix(text("text")?)),
        "request_status" => {
            let number = arguments["number"].as_u64().ok_or("number is missing")?;
            send(ASK, &json!({ "status": number })).map(|answer| report(&answer))
        }
        _ => {
            let action = name.strip_prefix("request_").ok_or("this tool does nothing")?;
            let mut message = arguments.as_object().cloned().unwrap_or_default();
            message.remove("status");
            message.insert("action".to_string(), json!(action));
            send(ASK, &Value::Object(message)).map(|answer| report(&answer))
        }
    }
}

/// A request in lines, for an AI and for a person.
pub fn report(request: &Value) -> String {
    let field = |name: &str| request[name].as_str().unwrap_or_default().to_string();
    let mut lines = vec![format!("Request {}: {}", request["number"], field("action"))];
    for (label, name) in [("Why", "why"), ("Effect", "effect"), ("State", "state"), ("Result", "result")] {
        if !field(name).is_empty() {
            lines.push(format!("  {label}: {}", field(name).replace('\n', "\n    ")));
        }
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask(message: Value) -> Value {
        answer(&message.to_string()).expect("an answer")
    }

    #[test]
    fn a_client_can_begin() {
        let answer = ask(json!({"jsonrpc": "2.0", "id": 1, "method": "initialize",
            "params": {"protocolVersion": "2025-06-18", "capabilities": {}}}));
        assert_eq!(answer["result"]["protocolVersion"], "2025-06-18");
        assert_eq!(answer["id"], 1);
        let answer = ask(json!({"id": "a", "method": "initialize", "params": {"protocolVersion": "1999"}}));
        assert_eq!(answer["result"]["protocolVersion"], VERSIONS[0]);
        assert!(super::answer(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#).is_none());
    }

    #[test]
    fn mistakes_get_the_codes_of_json_rpc() {
        assert_eq!(answer("{").unwrap()["error"]["code"], -32700);
        assert_eq!(ask(json!({"id": 1, "method": "nothing"}))["error"]["code"], -32601);
        let unknown = json!({"id": 1, "method": "tools/call", "params": {"name": "run"}});
        assert_eq!(ask(unknown)["error"]["code"], -32602);
        assert_eq!(answer("[]").unwrap()["error"]["code"], -32600);
    }

    #[test]
    fn a_tool_answers_with_text() {
        let answer = ask(json!({"id": 1, "method": "tools/call",
            "params": {"name": "fix_layout", "arguments": {"text": "ืฟะรอำ"}}}));
        assert_eq!(answer["result"]["content"][0]["text"], "native");
        assert_eq!(answer["result"]["isError"], false);
        let answer = ask(json!({"id": 1, "method": "tools/call", "params": {"name": "fix_layout"}}));
        assert_eq!(answer["result"]["isError"], true);
    }

    #[test]
    fn every_tool_that_changes_something_is_a_request() {
        for tool in tools() {
            let name = tool["name"].as_str().unwrap();
            let changes = name.starts_with("request_") && name != "request_status";
            assert_eq!(tool["annotations"]["readOnlyHint"], !changes, "{name}");
        }
    }

    #[test]
    fn memory_and_time_are_read_from_the_kernel() {
        let text = "MemTotal:        2000000 kB\nMemFree: 5 kB\nMemAvailable:    1000000 kB\n";
        assert_eq!(memory(text), "2048 MB, of which 1024 MB are available");
        assert_eq!(memory(""), "unknown");
        assert_eq!(running_time("7325.12 100.00\n"), "2 hours, 2 minutes");
        assert_eq!(running_time(""), "unknown");
    }
}
