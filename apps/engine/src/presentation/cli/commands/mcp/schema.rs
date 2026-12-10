use serde_json::{Value, json};

fn tool(name: &str, description: &str, properties: &Value, required: &[&str]) -> Value {
    json!({
        "name": name,
        "description": description,
        "inputSchema": { "type": "object", "properties": properties, "required": required },
    })
}

fn session_id() -> Value {
    json!({ "type": "string", "description": "The id that open_browser returned." })
}

pub(super) fn list_tools() -> Vec<Value> {
    vec![
        tool(
            "list_profiles",
            "List the fingerprint profiles that open_browser can use.",
            &json!({}),
            &[],
        ),
        tool(
            "open_browser",
            "Start a stealth browser with a fingerprint profile and an optional proxy. Returns a session id for the other tools.",
            &json!({
                "profile": { "type": "string", "description": "A profile name from list_profiles." },
                "proxy": { "type": "string", "description": "Optional proxy URL: http://user:pass@host:port or socks5://user:pass@host:port." },
                "headful": { "type": "boolean", "description": "Show the browser window. Default false." },
                "geo_sync": { "type": "boolean", "description": "Set the timezone from the proxy exit IP. Default false." },
            }),
            &["profile"],
        ),
        tool(
            "list_browsers",
            "List the open browser sessions.",
            &json!({}),
            &[],
        ),
        tool(
            "close_browser",
            "Close a browser session.",
            &json!({ "session_id": session_id() }),
            &["session_id"],
        ),
        tool(
            "navigate",
            "Open a URL in the session's page and wait. Returns the final URL and the title.",
            &json!({
                "session_id": session_id(),
                "url": { "type": "string" },
                "wait_ms": { "type": "integer", "description": "Time to wait after the load, in milliseconds. Default 1000." },
            }),
            &["session_id", "url"],
        ),
        tool(
            "get_text",
            "Get the visible text of the current page.",
            &json!({
                "session_id": session_id(),
                "max_chars": { "type": "integer", "description": "Maximum number of characters. Default 20000." },
            }),
            &["session_id"],
        ),
        tool(
            "screenshot",
            "Take a JPEG screenshot of the current page viewport.",
            &json!({ "session_id": session_id() }),
            &["session_id"],
        ),
        tool(
            "click",
            "Move the mouse along a human-like path to the first element that matches a CSS selector, and click it.",
            &json!({ "session_id": session_id(), "selector": { "type": "string" } }),
            &["session_id", "selector"],
        ),
        tool(
            "type_text",
            "Click an input that matches a CSS selector, then type text with human-like key timing.",
            &json!({
                "session_id": session_id(),
                "selector": { "type": "string" },
                "text": { "type": "string" },
            }),
            &["session_id", "selector", "text"],
        ),
        tool(
            "evaluate",
            "Run a JavaScript expression in the current page and return its JSON value.",
            &json!({ "session_id": session_id(), "expression": { "type": "string" } }),
            &["session_id", "expression"],
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::list_tools;

    #[test]
    fn every_tool_has_a_name_and_an_object_schema() {
        let tools = list_tools();
        assert_eq!(tools.len(), 10);
        for t in &tools {
            assert!(t["name"].as_str().is_some_and(|n| !n.is_empty()));
            assert_eq!(t["inputSchema"]["type"], "object");
        }
    }
}
