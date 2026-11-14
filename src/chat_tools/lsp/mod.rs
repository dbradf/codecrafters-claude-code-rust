use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
};

use log::debug;
use serde::Deserialize;
use serde_json::json;
use url::Url;

pub mod lsp_client;

use crate::chat_tools::lsp::lsp_client::LspClient;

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
    seen_files: RefCell<HashSet<String>>,
}

impl LspTool {
    pub fn new(lsp_client: Option<LspClient>) -> Self {
        Self {
            lsp_client,
            seen_files: RefCell::new(HashSet::new()),
        }
    }

    pub fn define(&self) -> AvailableTool {
        let mut parameters = HashMap::new();
        parameters.insert(
            "operation".to_string(),
            json!({ "type": "string", "enum": vec!["goToDefinition", "findReferences"] }),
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

        match args.operation.as_str() {
            "goToDefinition" => self.goto_definition(args),
            "findReferences" => self.find_references(args),
            _ => "LSP is not implemented yet".into(),
        }
    }

    fn find_references(&self, args: LspArgs) -> String {
        if let Some(lsp_client) = &self.lsp_client {
            let path = PathBuf::from(&args.file_path);
            let uri = Url::from_file_path(path.canonicalize().unwrap()).unwrap();
            self.did_open(&path);
            let payload = json!({
                "method": "textDocument/references",
                "params": {
                    "textDocument": { "uri": &uri.to_string()},
                    "position": { "line": args.line - 1, "character": args.character - 1},
                    "context": { "includeDeclaration": true}
                }
            });

            let results: Vec<DefinitionResult> =
                serde_json::from_value(lsp_client.call("request", &payload).unwrap()).unwrap();

            if results.is_empty() {
                return "No references found.".into();
            }

            let mut references: HashMap<String, Vec<Range>> = HashMap::new();
            let mut total_count = 0;
            for result in results {
                total_count += 1;
                if let Some(ranges) = references.get_mut(&result.uri) {
                    ranges.push(result.range);
                } else {
                    references.insert(result.uri, vec![result.range]);
                }
            }

            let file_result: Vec<String> = references
                .iter()
                .map(|(uri, ranges)| {
                    let formatted_ranges: Vec<String> = ranges
                        .iter()
                        .map(|r| format!("  Line {}:{}", r.start.line + 1, r.start.character + 1))
                        .collect();
                    let file = Url::parse(uri).unwrap();
                    let file_path = file.to_file_path().unwrap();
                    format!(
                        "{}\n{}",
                        file_path.to_str().unwrap(),
                        formatted_ranges.join("\n")
                    )
                })
                .collect();

            format!(
                "Found {} references across {} files:\n\n{}",
                total_count,
                references.len(),
                file_result.join("\n\n")
            )
        } else {
            "".into()
        }
    }

    fn did_open(&self, path: &Path) {
        if let Some(lsp_client) = &self.lsp_client {
            let uri = Url::from_file_path(path.canonicalize().unwrap()).unwrap();
            if self.seen_files.borrow().contains(&uri.to_string()) {
                return;
            }
            let extension = path.extension().unwrap_or_default().to_str().unwrap();
            let lookup_extension = format!(".{}", extension);
            let language_id = lsp_client
                .extension_to_language
                .get(&lookup_extension)
                .unwrap();
            let contents = fs::read_to_string(path).unwrap();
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
            self.seen_files.borrow_mut().insert(uri.to_string());
        }
    }

    fn goto_definition(&self, args: LspArgs) -> String {
        if let Some(lsp_client) = &self.lsp_client {
            let path = PathBuf::from(&args.file_path);
            self.did_open(&path);
            let uri = Url::from_file_path(path.canonicalize().unwrap()).unwrap();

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
