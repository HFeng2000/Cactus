use crate::{Message, Result, Role};
use crate::config::{MemoryConfig, PromptsConfig, IdentityConfig, SoulConfig};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone)]
pub struct TokenBudget {
    max_tokens: usize,
    system_reserve: usize,
    response_reserve: usize,
}

impl TokenBudget {
    pub fn new(max_tokens: usize, system_reserve: usize, response_reserve: usize) -> Self {
        Self { max_tokens, system_reserve, response_reserve }
    }
    
    pub fn available(&self) -> usize {
        self.max_tokens.saturating_sub(self.system_reserve + self.response_reserve)
    }
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct ContextStats {
    pub total_messages: usize,
    pub estimated_tokens: usize,
    pub compressions: usize,
    pub messages_removed: usize,
}

pub struct ContextManager {
    messages: Vec<Message>,
    budget: TokenBudget,
    summary: Option<String>,
    stats: ContextStats,
    config: MemoryConfig,
    prompts: PromptsConfig,
    identity: IdentityConfig,
    soul: SoulConfig,
}

impl ContextManager {
    pub fn new(
        config: MemoryConfig, 
        prompts: PromptsConfig,
        identity: IdentityConfig,
        soul: SoulConfig,
    ) -> Self {
        let budget = TokenBudget::new(
            config.max_tokens,
            config.system_reserve,
            config.response_reserve,
        );
        Self {
            messages: Vec::new(),
            budget,
            summary: None,
            stats: ContextStats::default(),
            config,
            prompts,
            identity,
            soul,
        }
    }
    
    pub fn add_message(&mut self, message: Message) -> Result<()> {
        let new_tokens = message.estimate_tokens();
        let current_tokens = self.estimate_tokens();
        let predicted = current_tokens + new_tokens;
        let threshold = (self.budget.available() as f64 * self.config.compress_threshold as f64) as usize;
        
        // 智能压缩：当预测token数超过阈值时自动压缩
        if predicted > threshold && self.config.auto_compress && self.messages.len() > self.config.compress.keep_messages {
            eprintln!("🔄 [调试] 触发自动压缩: 预测token={} (当前{} + 新消息{}), 阈值={}", 
                predicted, current_tokens, new_tokens, threshold);
            self.compress();
        }
        
        // 限制消息数量：保留最近的重要消息
        if self.messages.len() > self.config.compress.keep_messages * 2 {
            eprintln!("⚠️ [调试] 消息数量过多({}), 清理旧消息", self.messages.len());
            self.trim_messages(self.config.compress.keep_messages);
        }
        
        self.messages.push(message);
        self.update_stats();
        Ok(())
    }
    
    fn trim_messages(&mut self, keep_count: usize) {
        if self.messages.len() <= keep_count {
            return;
        }
        
        // 始终保留第一条用户消息（原始查询）
        let first_user_msg = self.messages.iter()
            .find(|m| m.role == Role::User)
            .cloned();
        
        // 保留最近的消息，优先保留用户消息和助手消息
        let mut recent_messages: Vec<Message> = Vec::new();
        let mut user_assistant_count = 0;
        
        for msg in self.messages.iter().rev() {
            if recent_messages.len() >= keep_count {
                break;
            }
            
            // 优先保留用户消息和助手消息
            if msg.role == Role::User || msg.role == Role::Assistant {
                recent_messages.push(msg.clone());
                user_assistant_count += 1;
            } else if user_assistant_count < keep_count / 2 {
                // 如果用户/助手消息不够，也保留一些工具消息
                recent_messages.push(msg.clone());
            }
        }
        
        // 确保第一条用户消息被保留
        if let Some(first_msg) = first_user_msg {
            if !recent_messages.iter().any(|m| m.role == Role::User && m.content == first_msg.content) {
                recent_messages.push(first_msg);
            }
        }
        
        let removed_count = self.messages.len() - recent_messages.len();
        recent_messages.reverse();
        self.messages = recent_messages;
        self.stats.messages_removed += removed_count;
    }
    
    pub fn build_messages(&self) -> Vec<Message> {
        let mut result = Vec::new();
        
        let system_prompt = self.build_system_prompt(None);
        
        if let Some(summary) = &self.summary {
            result.push(Message::system(format!("{}\n\n[历史摘要]\n{}", system_prompt, summary)));
        } else {
            result.push(Message::system(system_prompt));
        }
        
        for msg in &self.messages {
            if msg.role != Role::System {
                result.push(msg.clone());
            }
        }
        
        result
    }
    
    pub fn build_messages_with_skills(&self, skills_prompt: &str) -> Vec<Message> {
        let mut result = Vec::new();
        
        let system_prompt = self.build_system_prompt(Some(skills_prompt));
        
        if let Some(summary) = &self.summary {
            result.push(Message::system(format!("{}\n\n[历史摘要]\n{}", system_prompt, summary)));
        } else {
            result.push(Message::system(system_prompt));
        }
        
        for msg in &self.messages {
            if msg.role != Role::System {
                result.push(msg.clone());
            }
        }
        
        result
    }
    
    fn build_system_prompt(&self, skills_prompt: Option<&str>) -> String {
        let mut prompt = String::new();
        
        prompt.push_str(&self.identity.generate_intro());
        prompt.push_str("\n\n");
        
        prompt.push_str("## 行为准则\n");
        prompt.push_str(&self.soul.generate_rules());
        prompt.push_str("\n\n");
        
        prompt.push_str("## 工作原则\n");
        prompt.push_str(&self.soul.generate_work_rules());
        
        // 注入技能提示
        if let Some(skills) = skills_prompt {
            if !skills.is_empty() {
                prompt.push_str("\n\n");
                prompt.push_str(skills);
            }
        }
        
        if !self.prompts.system_prompt.is_empty() {
            prompt.push_str("\n\n");
            prompt.push_str(&self.prompts.system_prompt);
        }
        
        prompt
    }
    
    pub fn compress(&mut self) {
        let keep = self.config.compress.keep_messages;
        if self.messages.len() <= keep {
            return;
        }
        
        let old: Vec<Message> = self.messages.drain(..self.messages.len() - keep).collect();
        
        let mut parts = Vec::new();
        for msg in old.iter().rev().take(self.config.compress.scan_messages) {
            match msg.role {
                Role::User => {
                    let truncated = Self::truncate(&msg.content, self.config.compress.user_truncate);
                    parts.push(format!("用户: {}", truncated));
                }
                Role::Assistant if self.is_important(&msg.content) => {
                    let truncated = Self::truncate(&msg.content, self.config.compress.assistant_truncate);
                    parts.push(format!("助手: {}", truncated));
                }
                Role::Tool => {
                    let truncated = Self::truncate(&msg.content, self.config.compress.tool_truncate);
                    parts.push(format!("工具: {}", truncated));
                }
                _ => {}
            }
        }
        
        let new_summary = parts.join("\n");
        self.summary = Some(match &self.summary {
            Some(old) => Self::truncate(&format!("{}\n{}", old, new_summary), self.config.compress.summary_max_length),
            None => new_summary,
        });
        
        self.stats.compressions += 1;
        self.stats.messages_removed += old.len();
        self.update_stats();
    }
    
    fn is_important(&self, content: &str) -> bool {
        self.prompts.important_keywords.iter().any(|kw| content.contains(kw))
    }
    
    fn estimate_tokens(&self) -> usize {
        self.messages.iter().map(|m| m.estimate_tokens()).sum()
    }
    
    fn update_stats(&mut self) {
        self.stats.total_messages = self.messages.len();
        self.stats.estimated_tokens = self.estimate_tokens();
    }
    
    fn truncate(text: &str, max: usize) -> String {
        if text.len() <= max { text.to_string() }
        else { format!("{}...", text.chars().take(max).collect::<String>()) }
    }
    
    pub fn clear(&mut self) {
        self.messages.clear();
        self.summary = None;
        self.stats = ContextStats::default();
    }
    
    pub fn get_stats(&self) -> &ContextStats { &self.stats }
    pub fn messages(&self) -> &[Message] { &self.messages }
    pub fn max_iterations(&self) -> usize { self.soul.max_iterations() }
    
    pub fn get_recent_tools(&self) -> Vec<String> {
        let mut tools = Vec::new();
        for msg in self.messages.iter().rev().take(10) {
            if msg.role == Role::Tool {
                // 从工具消息中提取工具名称
                if msg.content.starts_with("[tool:") {
                    if let Some(end) = msg.content.find("]") {
                        let tool_id = &msg.content[6..end];
                        tools.push(tool_id.to_string());
                    }
                }
            }
        }
        tools
    }
}
