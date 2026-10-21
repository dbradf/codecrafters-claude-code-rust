use std::collections::HashMap;

use async_openai::config::OpenAIConfig;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::skills::Skill;

mod bash;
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
}

impl ChatTool {
    pub fn define(&self) -> AvailableTool {
        match self {
            ChatTool::Read(tool) => tool.define(),
            ChatTool::Write(tool) => tool.define(),
            ChatTool::Bash(tool) => tool.define(),
            ChatTool::Skill(tool) => tool.define(),
        }
    }

    pub async fn execute(&self, arguments: &str) -> String {
        match self {
            ChatTool::Read(tool) => tool.execute(arguments),
            ChatTool::Write(tool) => tool.execute(arguments),
            ChatTool::Bash(tool) => tool.execute(arguments),
            ChatTool::Skill(tool) => tool.execute(arguments).await,
        }
    }
}

pub struct ToolRegistry {
    tools: HashMap<String, ChatTool>,
}

impl ToolRegistry {
    pub fn init(skills: Vec<Skill>, model: String, config: OpenAIConfig) -> Self {
        let mut tools: HashMap<String, ChatTool> = HashMap::new();
        tools.insert("Read".into(), ChatTool::Read(ReadTool::new()));
        tools.insert("Write".into(), ChatTool::Write(WriteTool::new()));
        tools.insert("Bash".into(), ChatTool::Bash(BashTool::new()));
        tools.insert(
            "Skill".into(),
            ChatTool::Skill(SkillTool::new(skills, model, config)),
        );

        Self { tools }
    }

    pub async fn execute(&self, name: &str, arguments: &str) -> String {
        let tool = self.tools.get(name).unwrap();
        tool.execute(arguments).await
    }

    pub fn available_tools(&self) -> Vec<AvailableTool> {
        self.tools
            .values()
            .into_iter()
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
