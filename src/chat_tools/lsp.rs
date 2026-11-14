use std::{cell::RefCell, collections::HashMap, fs, path::PathBuf};

use log::debug;
use serde::Deserialize;
use serde_json::json;

use crate::chat_tools::{lsp, lsp_client::LspClient};

use super::{AvailableTool, ToolCallFunction, ToolCallFunctionParameters};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct LspArgs {
    operation: String,
    file_path: String,
    line: usize,
    character: usize,
}

pub struct LspTool {
    lsp_client: Option<LspClient>,
}

impl LspTool {
    pub fn new(lsp_client: Option<LspClient>) -> Self {
        Self { lsp_client }
    }

    pub fn define(&self) -> AvailableTool {
        let mut parameters = HashMap::new();
        parameters.insert(
            "operation".to_string(),
            json!({ "type": "string", "enum": vec!["goToDefinition"] }),
        );
        parameters.insert(
            "filePath".to_string(),
            json!({ "type": "string", "description": "Absolute path, or a path relative to the agent's current working directory." }),
        );
        parameters.insert(
            "line".to_string(),
            json!({ "type": "integer", "minimum": 1, "description": "1-based line number of the symbol." }),
        );
        parameters.insert(
            "character".to_string(),
            json!({ "type": "integer", "minimum": 1, "description": "1-based character offset in UTF-16 code units (same as character count for ASCII)." }),
        );
        AvailableTool {
            kind: "function".to_string(),
            function: ToolCallFunction {
                name: "LSP".to_string(),
                description: Some(
                    "Returns the file, line, and character where a symbol is defined.".to_string(),
                ),
                parameters: Some(ToolCallFunctionParameters {
                    kind: "object".to_string(),
                    properties: parameters,
                    required: vec![
                        "operation".to_string(),
                        "filePath".to_string(),
                        "line".to_string(),
                        "character".to_string(),
                    ],
                }),
                strict: None,
            },
        }
    }

    pub fn execute(&self, arguments: &str) -> String {
        dbg!(&arguments);
        let args: LspArgs = serde_json::from_str(arguments).unwrap();
        let path = PathBuf::from(&args.file_path);

        if self.lsp_client.is_none() {
            return "LSP is not implemented yet".into();
        }

        debug!("Reading: {}", &path.to_str().unwrap());
        "LSP is not implemented yet".into()
    }
}
