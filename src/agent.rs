use anyhow::Result;
use std::collections::HashSet;

use async_openai::{Client, config::OpenAIConfig};
use log::{debug, error};
use serde_json::Value;

use crate::{
    ChatRequest,
    chat_message::{self, ChatMessage, UserContent},
    chat_tools::ToolRegistry,
    skills::{Skill, format_system_skills_message},
};

pub struct Agent {
    client: Client<OpenAIConfig>,
    skills: Vec<Skill>,
    tool_registry: ToolRegistry,
}

impl Agent {
    pub fn new(config: OpenAIConfig, skills: Vec<Skill>, model: String) -> Self {
        let tool_registry = ToolRegistry::init(skills.clone(), model, config.clone());

        Self {
            client: Client::with_config(config),
            skills,
            tool_registry,
        }
    }

    pub async fn execute(&self, task: &str, model: &str) -> Result<String> {
        let skills_message = ChatMessage::System {
            content: chat_message::SystemContent::String(format_system_skills_message(
                &self.skills,
            )),
            name: None,
        };

        let mut messages = vec![skills_message];

        let message = init_user_message(task, &self.skills);
        messages.extend(message);

        let mut request = ChatRequest {
            messages,
            model: model.to_string(),
            tools: self.tool_registry.available_tools(),
        };

        loop {
            // dbg!(&request.messages.last());
            let response: Value = self.client.chat().create_byot(&request).await?;
            let message_str = &response["choices"][0]["message"];
            let message: ChatMessage = serde_json::from_value(message_str.clone())?;
            // dbg!(&message);
            request.messages.push(message);

            match self.handle_response(response).await {
                ResponseResult::ToolResult(chat_messages) => {
                    request.messages.extend(chat_messages);
                }
                ResponseResult::Output(output) => {
                    dbg!(&request.messages);
                    return Ok(output);
                }
                ResponseResult::None => todo!(),
            }
        }
    }

    async fn handle_response(&self, response: Value) -> ResponseResult {
        let message = &response["choices"][0]["message"];
        debug!("Response message: {:?}", message);
        if let Some(tool_calls) = message["tool_calls"].as_array()
            && !tool_calls.is_empty()
        {
            let mut tool_results = vec![];
            for tool_call in tool_calls {
                match tool_call["type"].as_str() {
                    Some("function") => {
                        let function = &tool_call["function"];
                        let content = self
                            .tool_registry
                            .execute(
                                function["name"].as_str().unwrap(),
                                function["arguments"].as_str().unwrap(),
                            )
                            .await;
                        let id = tool_call["id"].as_str().unwrap();

                        tool_results.push(ChatMessage::Tool {
                            content,
                            tool_call_id: id.to_string(),
                        });
                    }
                    _ => todo!(),
                }
            }

            ResponseResult::ToolResult(tool_results)
        } else if let Some(content) = message["content"].as_str()
            && !content.is_empty()
        {
            ResponseResult::Output(content.to_string())
            // println!("{}", content);
        } else {
            error!("{:?}", response);
            ResponseResult::None
        }
    }
}

#[derive(Debug)]
enum ResponseResult {
    ToolResult(Vec<ChatMessage>),
    Output(String),
    None,
}

#[derive(PartialEq, Debug)]
enum SkillsState {
    Skills,
    Args,
}

fn init_user_message(prompt: &str, skills: &[Skill]) -> Vec<ChatMessage> {
    if prompt.starts_with("/") {
        let skills_set: HashSet<String> = skills.iter().map(|s| s.name.clone()).collect();
        let skills_parts: Vec<&str> = prompt.split(" ").collect();
        let mut skills_to_invoke = vec![];
        let mut arguments = vec![];
        let mut state = SkillsState::Skills;
        for param in skills_parts {
            debug!("Searching param: {} <{:?}>", param, state);
            if state == SkillsState::Skills
                && param.starts_with("/")
                && skills_set.contains(&param[1..])
            {
                let skill_name = &param[1..];
                for s in skills {
                    if s.name == skill_name {
                        skills_to_invoke.push(s);
                    }
                }
            } else {
                state = SkillsState::Args;
                arguments.push(param);
            }
        }
        debug!("Skills to invoke: {:?}", skills_to_invoke);
        skills_to_invoke
            .iter()
            .map(|s| {
                let content = s.load_content(&arguments);
                ChatMessage::User {
                    content: UserContent::String(content),
                    name: None,
                }
            })
            .collect()
    } else {
        vec![ChatMessage::User {
            content: UserContent::String(prompt.to_string()),
            name: None,
        }]
    }
}
