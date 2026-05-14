use std::io::{BufRead, BufReader, Write};

use super::{McpRequest, cortex_handlers::CortexHandlers};

pub struct McpServer {
    handlers: CortexHandlers,
}

impl Default for McpServer {
    fn default() -> Self {
        Self::new()
    }
}

impl McpServer {
    pub fn new() -> Self {
        Self {
            handlers: CortexHandlers::new(),
        }
    }

    pub fn run(&self) {
        let stdin = std::io::stdin();
        let reader = BufReader::new(stdin.lock());

        for line in reader.lines() {
            let line = match line {
                Ok(line) => line,
                Err(_) => continue,
            };

            if line.trim().is_empty() {
                continue;
            }

            let json: serde_json::Value = match serde_json::from_str(&line) {
                Ok(value) => value,
                Err(error) => {
                    let error_resp = serde_json::json!({
                        "jsonrpc": "2.0",
                        "id": serde_json::Value::Null,
                        "error": {
                            "code": -32700,
                            "message": format!("Parse error: {}", error),
                        }
                    });
                    let _ = writeln!(std::io::stdout(), "{}", error_resp);
                    let _ = std::io::stdout().flush();
                    continue;
                }
            };

            if json.get("id").is_none() || json.get("id") == Some(&serde_json::Value::Null) {
                match json.get("method").and_then(|method| method.as_str()) {
                    Some("notifications/initialized") | Some("initialized") => {}
                    _ => {}
                }
                continue;
            }

            let request: McpRequest = match serde_json::from_value(json) {
                Ok(request) => request,
                Err(error) => {
                    let error_resp = serde_json::json!({
                        "jsonrpc": "2.0",
                        "id": serde_json::Value::Null,
                        "error": {
                            "code": -32700,
                            "message": format!("Invalid request: {}", error),
                        }
                    });
                    let _ = writeln!(std::io::stdout(), "{}", error_resp);
                    let _ = std::io::stdout().flush();
                    continue;
                }
            };

            let response = self.handlers.handle(&request);
            let response_json = serde_json::to_string(&response).unwrap_or_else(|_| {
                serde_json::json!({
                    "jsonrpc": "2.0",
                    "id": serde_json::Value::Null,
                    "error": {"code": -32603, "message": "Internal error"}
                })
                .to_string()
            });

            let _ = writeln!(std::io::stdout(), "{}", response_json);
            let _ = std::io::stdout().flush();
        }
    }
}
