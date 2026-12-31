use std::{cell::RefCell, collections::HashMap, fmt::Display, fs, path::Path};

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

#[derive(Debug, Deserialize)]
pub struct Diagnostic {
    range: Option<Range>,
    severity: Option<usize>,
    message: String,
}

#[derive(Debug, Deserialize)]
pub struct PublishDiagnosticsParam {
    uri: String,
    version: Option<usize>,
    diagnostics: Vec<Diagnostic>,
}

#[derive(Debug, Deserialize)]
pub struct LogMessageParams {
    message: String,

    #[serde(rename = "type")]
    message_type: usize,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "method", content = "params")]
pub enum Notification {
    #[serde(rename = "window/logMessage")]
    WindowLogMessage(LogMessageParams),
    #[serde(rename = "textDocument/publishDiagnostics")]
    PublishDiagnostics(PublishDiagnosticsParam),
}

#[derive(Debug, Deserialize)]
pub struct NotificationResult {
    cursor: usize,
    notifications: Vec<Notification>,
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

#[derive(Debug)]
struct ReportDiag {
    line: usize,
    character: usize,
    message: String,
}

impl Display for ReportDiag {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_fmt(format_args!(
            "  [line {}:{}] {}",
            self.line, self.character, self.message
        ))
    }
}

#[derive(Debug)]
struct Report {
    file: String,
    diagnostics: Vec<ReportDiag>,
}

impl Display for Report {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let diags: Vec<String> = self.diagnostics.iter().map(|d| format!("{}", d)).collect();
        f.write_fmt(format_args!("{}:{}", self.file, diags.join("\n")))
    }
}

pub struct LspService {
    lsp_client: Option<LspClient>,
    seen_files: RefCell<HashMap<String, usize>>,
    diagnostic_cursor: RefCell<usize>,
}

impl LspService {
    pub fn new() -> Self {
        Self {
            lsp_client: LspClient::from_environment().unwrap(),
            seen_files: RefCell::new(HashMap::new()),
            diagnostic_cursor: RefCell::new(0),
        }
    }

    pub fn is_available(&self) -> bool {
        self.lsp_client.is_some()
    }

    pub fn get_diagnostics(&self) -> String {
        if self.seen_files.borrow().is_empty() {
            return "".into();
        }

        if let Some(lsp_client) = &self.lsp_client {
            let cursor = *self.diagnostic_cursor.borrow();
            let payload = json!({
                    "after": cursor,
                    "timeoutMs": 0,
            });

            let result = lsp_client.call("notifications", &payload);
            if result.is_err() {
                return "".into();
            }
            let notifications: NotificationResult =
                serde_json::from_value(result.unwrap()).unwrap();
            self.diagnostic_cursor.replace(notifications.cursor);

            let mut report = vec![];
            let base = std::env::current_dir().unwrap();

            for notification in notifications.notifications {
                if let Notification::PublishDiagnostics(params) = notification {
                    if params.diagnostics.is_empty() {
                        continue;
                    }
                    let uri = Url::parse(&params.uri).unwrap();
                    let file_path = uri.to_file_path().unwrap();
                    let last_sent = self.lookup_seen_files(&file_path);
                    if let Some(report_version) = params.version
                        && let Some(last_sent_version) = last_sent
                        && report_version < last_sent_version
                    {
                        continue;
                    }
                    let file = file_path;
                    let diags: Vec<ReportDiag> = params
                        .diagnostics
                        .iter()
                        .filter_map(|d| {
                            d.range.as_ref().map(|r| ReportDiag {
                                line: r.start.line + 1,
                                character: r.start.character + 1,
                                message: d.message.clone(),
                            })
                        })
                        .collect();
                    report.push(Report {
                        file: file
                            .strip_prefix(&base)
                            .unwrap()
                            .to_str()
                            .unwrap()
                            .to_string(),
                        diagnostics: diags,
                    });
                }
            }

            if !report.is_empty() {
                let formatted: Vec<String> = report.iter().map(|r| format!("{r}")).collect();

                return format!(
                    "<new-diagnostics>The following new diagnostic issues were detected:\n\n{}</new-diagnostics>",
                    formatted.join("\n\n")
                );
            }
        }

        "".into()
    }

    pub fn document_update(&self, path: &Path) {
        dbg!(&path);
        if let Some(lsp_client) = &self.lsp_client {
            if self.lookup_seen_files(path).is_some() {
                self.did_change(path);
                return;
            }
            self.did_open(path);
        }
    }

    pub fn did_change(&self, path: &Path) {
        if let Some(lsp_client) = &self.lsp_client {
            let uri = Url::from_file_path(path.canonicalize().unwrap()).unwrap();
            let new_version = if let Some(version) = self.lookup_seen_files(path) {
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
            self.update_seen_files(path, new_version);
        }
    }

    fn lookup_language(&self, path: &Path) -> String {
        if let Some(lsp_client) = &self.lsp_client {
            let extension = path.extension().unwrap_or_default().to_str().unwrap();
            let lookup_extension = format!(".{}", extension);
            lsp_client
                .extension_to_language
                .get(&lookup_extension)
                .unwrap_or(&"".to_string())
                .to_string()
        } else {
            "".into()
        }
    }

    fn normalize_file_path(&self, file: &Path) -> String {
        let base = std::env::current_dir().unwrap();
        file.strip_prefix(&base)
            .unwrap_or(file)
            .to_str()
            .unwrap()
            .to_string()
    }

    fn lookup_seen_files(&self, path: &Path) -> Option<usize> {
        let normalized_path = self.normalize_file_path(&path.canonicalize().unwrap());
        self.seen_files.borrow().get(&normalized_path).copied()
    }

    fn update_seen_files(&self, path: &Path, version: usize) {
        let normalized_path = self.normalize_file_path(&path.canonicalize().unwrap());

        self.seen_files
            .borrow_mut()
            .insert(normalized_path, version);
    }

    fn did_open(&self, path: &Path) {
        if let Some(lsp_client) = &self.lsp_client {
            let uri = Url::from_file_path(path.canonicalize().unwrap()).unwrap();
            if self.lookup_seen_files(path).is_some() {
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
            self.update_seen_files(path, 1);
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

    pub fn goto_definition(
        &self,
        path: &Path,
        line: usize,
        character: usize,
    ) -> GotoDefinitionResult {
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

            let result: DefinitionResult =
                serde_json::from_value(lsp_client.call("request", &payload).unwrap()).unwrap();

            let file = Url::parse(&result.uri).unwrap();
            let file_path = file.to_file_path().unwrap();
            GotoDefinitionResult {
                file: self.normalize_file_path(&file_path),
                range: result.range,
            }
        } else {
            GotoDefinitionResult {
                file: "".to_string(),
                range: Range::default(),
            }
        }
    }
}

pub struct GotoDefinitionResult {
    pub file: String,
    pub range: Range,
}
