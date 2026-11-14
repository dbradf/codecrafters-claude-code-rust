use std::{cell::RefCell, collections::HashMap, fs, path::Path};

use serde::Deserialize;
use serde_json::json;
use url::Url;

use crate::chat_tools::lsp::lsp_client::LspClient;

#[derive(Debug, Deserialize)]
pub struct Location {
    pub line: usize,
    pub character: usize,
}

impl Location {
    pub fn default() -> Self {
        Self {
            line: 0,
            character: 0,
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct Range {
    pub start: Location,
    pub end: Location,
}

impl Range {
    pub fn default() -> Self {
        Self {
            start: Location::default(),
            end: Location::default(),
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct DefinitionResult {
    pub uri: String,
    pub range: Range,
}

impl DefinitionResult {
    pub fn default() -> Self {
        Self {
            uri: "".into(),
            range: Range::default(),
        }
    }
}

pub struct LspService {
    lsp_client: Option<LspClient>,
    seen_files: RefCell<HashMap<String, usize>>,
}

impl LspService {
    pub fn new() -> Self {
        Self {
            lsp_client: LspClient::from_environment().unwrap(),
            seen_files: RefCell::new(HashMap::new()),
        }
    }

    pub fn is_available(&self) -> bool {
        self.lsp_client.is_some()
    }

    pub fn document_update(&self, path: &Path) {
        if let Some(lsp_client) = &self.lsp_client {
            let uri = Url::from_file_path(path.canonicalize().unwrap()).unwrap();
            if self.seen_files.borrow().contains_key(&uri.to_string()) {
                self.did_change(path);
                return;
            }
            self.did_open(path);
        }
    }

    pub fn did_change(&self, path: &Path) {
        if let Some(lsp_client) = &self.lsp_client {
            let uri = Url::from_file_path(path.canonicalize().unwrap()).unwrap();
            let new_version = if let Some(version) = self.seen_files.borrow().get(&uri.to_string())
            {
                let contents = fs::read_to_string(path).unwrap();

                let payload = json!({
                    "method": "textDocument/didChange",
                    "params": {
                        "textDocument": {
                            "uri": &uri.to_string(),
                            "version": version + 1,
                        },
                        "contentChanges": [
                            {
                            "text": contents,
                            }
                        ]
                    }
                });

                lsp_client.call("notify", &payload).unwrap();
                version + 1
            } else {
                0
            };
            self.seen_files
                .borrow_mut()
                .insert(uri.to_string(), new_version);
        }
    }

    fn lookup_language(&self, path: &Path) -> String {
        if let Some(lsp_client) = &self.lsp_client {
            let extension = path.extension().unwrap_or_default().to_str().unwrap();
            let lookup_extension = format!(".{}", extension);
            lsp_client
                .extension_to_language
                .get(&lookup_extension)
                .unwrap()
                .to_string()
        } else {
            "".into()
        }
    }

    fn did_open(&self, path: &Path) {
        if let Some(lsp_client) = &self.lsp_client {
            let uri = Url::from_file_path(path.canonicalize().unwrap()).unwrap();
            if self.seen_files.borrow().contains_key(&uri.to_string()) {
                return;
            }
            let language_id = self.lookup_language(path);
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
            self.seen_files.borrow_mut().insert(uri.to_string(), 1);
        }
    }

    pub fn find_references(
        &self,
        path: &Path,
        line: usize,
        character: usize,
    ) -> Vec<DefinitionResult> {
        if let Some(lsp_client) = &self.lsp_client {
            self.did_open(path);
            let uri = Url::from_file_path(path.canonicalize().unwrap()).unwrap();
            let payload = json!({
                "method": "textDocument/references",
                "params": {
                    "textDocument": { "uri": &uri.to_string()},
                    "position": { "line": line - 1, "character": character - 1},
                    "context": { "includeDeclaration": true}
                }
            });

            serde_json::from_value(lsp_client.call("request", &payload).unwrap()).unwrap()
        } else {
            vec![]
        }
    }

    pub fn goto_definition(&self, path: &Path, line: usize, character: usize) -> DefinitionResult {
        if let Some(lsp_client) = &self.lsp_client {
            self.did_open(path);
            let uri = Url::from_file_path(path.canonicalize().unwrap()).unwrap();
            let payload = json!({
                "method": "textDocument/definition",
                "params": {
                    "textDocument": { "uri": &uri.to_string()},
                    "position": { "line": line - 1, "character": character - 1}
                }
            });

            dbg!(&payload);

            let result = lsp_client.call("request", &payload).unwrap();
            dbg!(&result);

            serde_json::from_value(result).unwrap()
        } else {
            DefinitionResult::default()
        }
    }
}
