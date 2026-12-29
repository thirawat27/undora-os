//! The tools that an AI is told about. What they do is in `ai` and in `hands`.

use crate::hands::{self, Care};
use crate::requests::WAYS;
use serde_json::{Value, json};

pub(super) fn tools() -> Vec<Value> {
    let mut all = [questions(), requests(), task()].concat();
    all.extend(hands::tools().into_iter().map(|own| {
        let mut tool = tool(own.name, own.about, own.properties, own.needs);
        let reads = ["list_", "find_", "read_"].iter().any(|start| own.name.starts_with(start));
        tool["annotations"] = json!({ "readOnlyHint": reads, "destructiveHint": own.care == Care::Always });
        tool
    }));
    all
}

/// One tool in the words of the protocol.
fn tool(name: &str, about: &str, properties: Value, required: &[&str]) -> Value {
    let asks = name.starts_with("request_") && name != "request_status" || name == "begin_task";
    json!({
        "name": name,
        "description": about,
        "inputSchema": { "type": "object", "properties": properties, "required": required },
        "annotations": { "readOnlyHint": !asks, "destructiveHint": asks },
    })
}

fn text(about: &str) -> Value {
    json!({ "type": "string", "description": about })
}

/// What only looks.
fn questions() -> Vec<Value> {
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
        tool("health", "What is wrong with this computer, and what helps.", json!({}), &[]),
        tool("security", "What protects this computer, and what does not.", json!({}), &[]),
        tool("firewall", "Whether the firewall is on, and the ports that are open.", json!({}), &[]),
        tool("diary", "What has changed in the system, when and by whom.", json!({}), &[]),
        tool(
            "processes",
            "The 40 programs that work the most, with their processor time and memory.",
            json!({}),
            &[],
        ),
        tool("disks", "The disks, their parts, and how full they are.", json!({}), &[]),
        tool("network", "The connections and addresses of this computer.", json!({}), &[]),
        tool("power_status", "The battery, and the modes for saving energy.", json!({}), &[]),
        tool("services", "The services that run now.", json!({}), &[]),
        tool(
            "service_status",
            "What one service does and whether it starts with the computer.",
            json!({ "service": text("Such as cups.service") }),
            &["service"],
        ),
        tool("updates", "The packages for which there is an update.", json!({}), &[]),
        tool(
            "package_info",
            "The version, the size and the description of a package.",
            json!({ "package": text("Its name") }),
            &["package"],
        ),
        tool("languages", "All languages that this system can have.", json!({}), &[]),
        tool("file_versions", "The earlier versions of the files of the user that are kept.", json!({}), &[]),
        tool(
            "fix_layout",
            "Repairs text typed with the Thai layout instead of the US one, or the other way round.",
            json!({ "text": text("The text") }),
            &["text"],
        ),
    ]
}

/// What a person has to allow.
fn requests() -> Vec<Value> {
    let why = text("Why this helps the user, in one sentence that they will read");
    let packages = json!({
        "type": "array", "items": { "type": "string" }, "minItems": 1, "maxItems": 50,
        "description": "Names of Debian packages",
    });
    let number = json!({ "type": "integer", "minimum": 1 });
    vec![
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
        tool("request_update", "Asks the person to install all updates.", json!({ "why": why }), &["why"]),
        tool(
            "request_delete_restore_point",
            "Asks the person to delete a restore point, which makes room.",
            json!({ "number": number, "why": why }),
            &["number", "why"],
        ),
        tool(
            "request_refresh_packages",
            "Asks the person to load the new lists of packages.",
            json!({ "why": why }),
            &["why"],
        ),
        tool(
            "request_repair_packages",
            "Asks the person to finish an interrupted installation.",
            json!({ "why": why }),
            &["why"],
        ),
        tool(
            "request_clean_up",
            "Asks the person to remove the packages that nothing needs any more.",
            json!({ "why": why }),
            &["why"],
        ),
        tool(
            "request_service",
            "Asks the person to start, stop or restart a service, or whether it starts with the computer.",
            json!({
                "service": text("Such as cups.service"),
                "way": { "type": "string", "enum": WAYS },
                "why": why,
            }),
            &["service", "way", "why"],
        ),
        tool(
            "request_set_hostname",
            "Asks the person to give the computer another name.",
            json!({ "hostname": text("Letters, digits and hyphens"), "why": why }),
            &["hostname", "why"],
        ),
        tool(
            "request_firewall",
            "Asks the person to turn the firewall on or off.",
            json!({ "on": { "type": "boolean" }, "why": why }),
            &["on", "why"],
        ),
        tool(
            "request_port",
            "Asks the person to let the network reach a port, or to stop that.",
            json!({
                "port": text("Such as 22/tcp or 5000-5010/udp"),
                "open": { "type": "boolean" },
                "why": why,
            }),
            &["port", "open", "why"],
        ),
        tool(
            "request_add_language",
            "Asks the person to add a language, with the words of the programs.",
            json!({ "language": text("Its first word in languages, such as he_IL.UTF-8"), "why": why }),
            &["language", "why"],
        ),
        tool(
            "request_set_network_time",
            "Asks the person whether the clock is set by the network.",
            json!({ "on": { "type": "boolean" }, "why": why }),
            &["on", "why"],
        ),
        tool("request_status", "What became of a request.", json!({ "number": number }), &["number"]),
    ]
}

/// The way through work with several steps.
fn task() -> Vec<Value> {
    let mut steps = text("The steps in the order in which you do them, short, in the language of the user");
    steps = json!({ "type": "array", "items": steps, "minItems": 1, "maxItems": 12 });
    let mut all = vec![tool(
        "begin_task",
        "For work with several steps: the person reads the goal and the steps and says yes once. Until the task \
         ends you use the desktop without more questions, and the bar shows what you do. With a folder you can \
         also read and change the files in it.",
        json!({
            "goal": text("What the user gets, in one sentence in their language"),
            "steps": steps,
            "folder": text("Without it you cannot read or change files. The whole path of one in the home folder"),
            "minutes": { "type": "integer", "minimum": 1, "maximum": 120, "description": "30 unless you say more" },
        }),
        &["goal", "steps"],
    )];
    all.push(tool(
        "task_step",
        "Shows the person which step you begin now.",
        json!({
            "number": { "type": "integer", "minimum": 1, "maximum": 12 },
            "note": text("What you do right now, in a few words"),
        }),
        &["number"],
    ));
    all.push(tool("task_status", "Whether your task goes on, or the person has stopped it.", json!({}), &[]));
    all.push(tool(
        "end_task",
        "Ends the task and tells the person what became of it.",
        json!({ "result": text("One or two sentences") }),
        &["result"],
    ));
    all
}
