use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    rc::Rc,
};

use serde::Deserialize;
use serde_json::json;
use url::Url;

mod lsp_client;
pub mod lsp_service;

use crate::chat_tools::lsp::lsp_service::{LspService, Range};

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
    lsp_service: Rc<LspService>,
}

impl LspTool {
    pub fn new(lsp_service: Rc<LspService>) -> Self {
        Self { lsp_service }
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

        if !self.lsp_service.is_available() {
            return "LSP is not implemented yet".into();
        }

        match args.operation.as_str() {
            "goToDefinition" => self.goto_definition(args),
            "findReferences" => self.find_references(args),
            _ => "LSP is not implemented yet".into(),
        }
    }

    fn find_references(&self, args: LspArgs) -> String {
        let path = PathBuf::from(&args.file_path);
        let results = self
            .lsp_service
            .find_references(&path, args.line, args.character);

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
                    normalize_file(&file_path),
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
    }

    fn goto_definition(&self, args: LspArgs) -> String {
        let path = PathBuf::from(&args.file_path);
        let result = self
            .lsp_service
            .goto_definition(&path, args.line, args.character);

        format!(
            "Defined in {}:{}:{}",
            result.file,
            result.range.start.line + 1,
            result.range.start.character + 1
        )
    }
}

fn normalize_file(file: &Path) -> String {
    let base = std::env::current_dir().unwrap();
    file.strip_prefix(&base)
        .unwrap_or(file)
        .to_str()
        .unwrap()
        .to_string()
}
