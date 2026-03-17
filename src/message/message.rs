use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    System,
    User,
    Assistant,
    Tool,
}

impl std::fmt::Display for Role {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Role::System => write!(f, "system"),
            Role::User => write!(f, "user"),
            Role::Assistant => write!(f, "assistant"),
            Role::Tool => write!(f, "tool"),
        }
    }
}

impl std::str::FromStr for Role {
    type Err = String;
    
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "system" => Ok(Role::System),
            "user" => Ok(Role::User),
            "assistant" => Ok(Role::Assistant),
            "tool" => Ok(Role::Tool),
            _ => Err(format!("Unknown role: {}", s)),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Message {
    pub role: Role,
    pub content: String,
    #[serde(with = "chrono::serde::ts_seconds")]
    pub timestamp: DateTime<Utc>,
}

impl Message {
    pub fn new(role: Role, content: String) -> Self {
        Self { role, content, timestamp: Utc::now() }
    }
    
    pub fn user(content: String) -> Self {
        Self::new(Role::User, content)
    }
    
    pub fn assistant(content: String) -> Self {
        Self::new(Role::Assistant, content)
    }
    
    pub fn system(content: String) -> Self {
        Self::new(Role::System, content)
    }
    
    pub fn tool(id: &str, content: String) -> Self {
        Self::new(Role::Tool, format!("[tool:{}] {}", id, content))
    }
    
    pub fn estimate_tokens(&self) -> usize {
        let chinese = self.content.chars()
            .filter(|c| '\u{4e00}' <= *c && *c <= '\u{9fff}')
            .count();
        let other = self.content.chars().count() - chinese;
        (chinese as f64 * 1.5 + other as f64 * 0.25).ceil() as usize
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct ApiMessage {
    pub role: String,
    pub content: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool_call_id: Option<String>,
}

impl From<Message> for ApiMessage {
    fn from(msg: Message) -> Self {
        // 检查是否是工具响应消息
        let (content, tool_call_id) = if msg.role == Role::Tool && msg.content.starts_with("[tool:") {
            // 提取工具调用ID
            if let Some(end) = msg.content.find("]") {
                let id = msg.content[6..end].to_string();
                let content = msg.content[end+1..].trim().to_string();
                (content, Some(id))
            } else {
                (msg.content, None)
            }
        } else {
            (msg.content, None)
        };
        
        Self {
            role: msg.role.to_string(),
            content,
            tool_call_id,
        }
    }
}
