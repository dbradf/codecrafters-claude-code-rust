use std::{collections::HashMap, process::Command};

use serde::Deserialize;
use serde_json::json;

use super::{AvailableTool, ToolCallFunction, ToolCallFunctionParameters};

#[derive(Debug, Deserialize)]
struct BashArgs {
    command: String,
}

pub struct BashTool {}

impl BashTool {
    pub fn new() -> Self {
        Self {}
    }

    pub fn define(&self) -> AvailableTool {
        let mut parameters = HashMap::new();
        parameters.insert(
            "command".to_string(),
            json!({ "type": "string", "description": "The command to execute" }),
        );
        AvailableTool {
            kind: "function".to_string(),
            function: ToolCallFunction {
                name: "Bash".to_string(),
                description: Some("Execute a shell command".to_string()),
                parameters: Some(ToolCallFunctionParameters {
                    kind: "object".to_string(),
                    properties: parameters,
                    required: vec!["command".to_string()],
                }),
                strict: None,
            },
        }
    }

    pub fn execute(&self, arguments: &str) -> String {
        let args: BashArgs = serde_json::from_str(arguments).unwrap();
        // Run the command through a real shell so that pipelines, redirects,
        // quoting, and other shell features work as expected.
        let result = Command::new("bash").arg("-c").arg(&args.command).output();

        match result {
            Ok(output) => {
                let stdout = String::from_utf8_lossy(&output.stdout).to_string();
                let stderr = String::from_utf8_lossy(&output.stderr).to_string();
                let result = format!("<stdout>{stdout}</stdout>\n<stderr>{stderr}</stderr>");
                // dbg!(&result);
                result
                // if output.status.success() {
                //     String::from_utf8_lossy(&output.stdout).to_string()
                // } else {
                //     String::from_utf8_lossy(&output.stderr).to_string()
                // }
            }
            Err(err) => err.to_string(),
        }
    }
}
