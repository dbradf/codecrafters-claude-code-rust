use std::{collections::HashMap, rc::Rc};

use async_openai::config::OpenAIConfig;
use log::debug;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{
    chat_tools::lsp::{LspTool, lsp_service::LspService},
    skills::Skill,
};

mod bash;
mod lsp;
mod read;
mod skill;
mod write;

use bash::BashTool;
use read::ReadTool;
use skill::SkillTool;
use write::WriteTool;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AvailableTool {
    #[serde(rename = "type")]
    kind: String,
    function: ToolCallFunction,
}

pub enum ChatTool {
    Read(ReadTool),
    Write(WriteTool),
    Bash(BashTool),
    Skill(SkillTool),
    Lsp(LspTool),
}

impl ChatTool {
    pub fn define(&self) -> AvailableTool {
        match self {
            ChatTool::Read(tool) => tool.define(),
            ChatTool::Write(tool) => tool.define(),
            ChatTool::Bash(tool) => tool.define(),
            ChatTool::Skill(tool) => tool.define(),
            ChatTool::Lsp(tool) => tool.define(),
        }
    }

    pub async fn execute(&self, arguments: &str) -> String {
        match self {
            ChatTool::Read(tool) => tool.execute(arguments),
            ChatTool::Write(tool) => tool.execute(arguments),
            ChatTool::Bash(tool) => tool.execute(arguments),
            ChatTool::Skill(tool) => tool.execute(arguments).await,
            ChatTool::Lsp(tool) => tool.execute(arguments),
        }
    }
}

pub struct ToolRegistry {
    lsp_service: Rc<LspService>,
    tools: HashMap<String, ChatTool>,
}

impl ToolRegistry {
    pub fn init(skills: Vec<Skill>, model: String, config: OpenAIConfig) -> Self {
        let lsp_service = Rc::new(LspService::new());
        let mut tools: HashMap<String, ChatTool> = HashMap::new();
        tools.insert("Read".into(), ChatTool::Read(ReadTool::new()));
        tools.insert(
            "Write".into(),
            ChatTool::Write(WriteTool::new(lsp_service.clone())),
        );
        tools.insert("Bash".into(), ChatTool::Bash(BashTool::new()));
        tools.insert(
            "Skill".into(),
            ChatTool::Skill(SkillTool::new(skills, model, config)),
        );
        tools.insert(
            "LSP".into(),
            ChatTool::Lsp(LspTool::new(lsp_service.clone())),
        );

        Self { tools, lsp_service }
    }

    pub async fn execute(&self, name: &str, arguments: &str) -> String {
        debug!("Executing tool {}", name);
        let tool = self.tools.get(name).unwrap();
        let result = tool.execute(arguments).await;
        let diagnostics = self.lsp_service.get_diagnostics();
        if !diagnostics.is_empty() {
            dbg!(&diagnostics);
        }
        format!("{}\n{}", result, diagnostics)
    }

    pub fn available_tools(&self) -> Vec<AvailableTool> {
        self.tools
            .values()
            .map(|t| t.define())
            .collect()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolCallFunction {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parameters: Option<ToolCallFunctionParameters>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub strict: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolCallFunctionParameters {
    #[serde(rename = "type")]
    pub kind: String,
    pub properties: HashMap<String, Value>,
    pub required: Vec<String>,
}
