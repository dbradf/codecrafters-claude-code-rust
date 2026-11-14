use std::{collections::HashMap, fs, path::PathBuf};

use log::debug;
use serde::Deserialize;
use serde_json::{Value, json};
use url::Url;

use crate::chat_tools::lsp_client::LspClient;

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

        if self.lsp_client.is_none() {
            return "LSP is not implemented yet".into();
        }

        if args.operation == "goToDefinition" {
            self.goto_definition(args)
        } else {
            "LSP is not implemented yet".into()
        }
    }

    fn goto_definition(&self, args: LspArgs) -> String {
        if let Some(lsp_client) = &self.lsp_client {
            let path = PathBuf::from(&args.file_path);
            let uri = Url::from_file_path(path.canonicalize().unwrap()).unwrap();
            let extension = path.extension().unwrap_or_default().to_str().unwrap();
            let lookup_extension = format!(".{}", extension);
            let language_id = lsp_client
                .extension_to_language
                .get(&lookup_extension)
                .unwrap();
            let contents = fs::read_to_string(&path).unwrap();
            let payload = json!({
                "method": "textDocument/didOpen",
                "params": {
                    "textDocument": {
                        "uri": &uri.to_string(),
                        "languageId": language_id,
                        "version": 1,
                        "text": contents,
                    }
                }
            });

            lsp_client.call("notify", &payload).unwrap();

            let request_payload = json!({
                "method": "textDocument/definition",
                "params": {
                    "textDocument": { "uri": &uri.to_string()},
                    "position": { "line": args.line - 1, "character": args.character - 1}
                }
            });
            let result: DefinitionResult =
                serde_json::from_value(lsp_client.call("request", &request_payload).unwrap())
                    .unwrap();
            let file = Url::parse(&result.uri).unwrap();
            let file_path = file.to_file_path().unwrap();
            format!(
                "Defined in {}:{}:{}",
                file_path.to_str().unwrap(),
                result.range.start.line + 1,
                result.range.start.character + 1
            )
        } else {
            "".into()
        }
    }
}

#[derive(Debug, Deserialize)]
struct Location {
    line: usize,
    character: usize,
}

#[derive(Debug, Deserialize)]
struct Range {
    start: Location,
    end: Location,
}

#[derive(Debug, Deserialize)]
struct DefinitionResult {
    uri: String,
    range: Range,
}
