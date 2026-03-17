use serde::Deserialize;
use std::path::Path;
use super::{IdentityConfig, SoulConfig};

#[derive(Debug, Clone, Deserialize)]
pub struct Config {
    #[serde(default)]
    pub identity: IdentityConfig,
    
    #[serde(default)]
    pub soul: SoulConfig,
    
    #[serde(default)]
    pub agent: AgentConfig,
    
    pub model: ModelConfig,
    
    #[serde(default)]
    pub memory: MemoryConfig,
    
    #[serde(default)]
    pub tools: ToolsConfig,
    
    #[serde(default)]
    pub session: SessionConfig,
    
    #[serde(default)]
    pub growth: GrowthConfig,
    
    #[serde(default)]
    pub prompts: PromptsConfig,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct AgentConfig {
    #[serde(default = "default_agent_name")]
    pub name: String,
    
    #[serde(default = "default_agent_version")]
    pub version: String,
}

fn default_agent_name() -> String { "Cactus".to_string() }
fn default_agent_version() -> String { "0.1.0".to_string() }

#[derive(Debug, Clone, Deserialize)]
pub struct ModelConfig {
    #[serde(default = "default_local_base_url")]
    pub local_base_url: String,
    
    #[serde(default = "default_local_model")]
    pub local_model: String,
    
    #[serde(default)]
    pub cloud_base_url: Option<String>,
    
    #[serde(default)]
    pub cloud_model: Option<String>,
    
    #[serde(default)]
    pub cloud_api_key: Option<String>,
    
    #[serde(default = "default_timeout")]
    pub timeout_secs: u64,
    
    #[serde(default = "default_max_retries")]
    pub max_retries: usize,
    
    #[serde(default = "default_fallback")]
    pub fallback_to_cloud: bool,
}

fn default_local_base_url() -> String { "http://127.0.0.1:8000/v1".to_string() }
fn default_local_model() -> String { "Qwen2.5-1.5B-Instruct".to_string() }
fn default_timeout() -> u64 { 60 }
fn default_max_retries() -> usize { 3 }
fn default_fallback() -> bool { true }

#[derive(Debug, Clone, Deserialize)]
pub struct MemoryConfig {
    #[serde(default = "default_max_tokens")]
    pub max_tokens: usize,
    
    #[serde(default = "default_true")]
    pub auto_compress: bool,
    
    #[serde(default = "default_compress_threshold")]
    pub compress_threshold: f32,
    
    #[serde(default = "default_system_reserve")]
    pub system_reserve: usize,
    
    #[serde(default = "default_response_reserve")]
    pub response_reserve: usize,
    
    #[serde(default)]
    pub compress: CompressConfig,
}

fn default_max_tokens() -> usize { 4096 }
fn default_true() -> bool { true }
fn default_compress_threshold() -> f32 { 0.8 }
fn default_system_reserve() -> usize { 500 }
fn default_response_reserve() -> usize { 1000 }

#[derive(Debug, Clone, Deserialize)]
pub struct CompressConfig {
    #[serde(default = "default_keep_messages")]
    pub keep_messages: usize,
    
    #[serde(default = "default_summary_max_length")]
    pub summary_max_length: usize,
    
    #[serde(default = "default_user_truncate")]
    pub user_truncate: usize,
    
    #[serde(default = "default_assistant_truncate")]
    pub assistant_truncate: usize,
    
    #[serde(default = "default_tool_truncate")]
    pub tool_truncate: usize,
    
    #[serde(default = "default_scan_messages")]
    pub scan_messages: usize,
}

impl Default for CompressConfig {
    fn default() -> Self {
        Self {
            keep_messages: default_keep_messages(),
            summary_max_length: default_summary_max_length(),
            user_truncate: default_user_truncate(),
            assistant_truncate: default_assistant_truncate(),
            tool_truncate: default_tool_truncate(),
            scan_messages: default_scan_messages(),
        }
    }
}

fn default_keep_messages() -> usize { 10 }
fn default_summary_max_length() -> usize { 1500 }
fn default_user_truncate() -> usize { 100 }
fn default_assistant_truncate() -> usize { 150 }
fn default_tool_truncate() -> usize { 50 }
fn default_scan_messages() -> usize { 20 }

impl Default for MemoryConfig {
    fn default() -> Self {
        Self {
            max_tokens: default_max_tokens(),
            auto_compress: true,
            compress_threshold: default_compress_threshold(),
            system_reserve: default_system_reserve(),
            response_reserve: default_response_reserve(),
            compress: CompressConfig::default(),
        }
    }
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct ToolsConfig {
    #[serde(default = "default_true")]
    pub sandbox: bool,
    
    #[serde(default)]
    pub read_only: bool,
    
    #[serde(default = "default_allowed_paths")]
    pub allowed_paths: Vec<String>,
    
    #[serde(default = "default_allowed_commands")]
    pub allowed_commands: Vec<String>,
    
    #[serde(default = "default_tool_timeout")]
    pub timeout: u64,
    
    #[serde(default = "default_max_concurrent_tools")]
    pub max_concurrent: usize,
}

fn default_allowed_paths() -> Vec<String> { vec!["~".to_string()] }
fn default_allowed_commands() -> Vec<String> { vec!["ls".to_string(), "cat".to_string(), "echo".to_string()] }
fn default_tool_timeout() -> u64 { 30 }
fn default_max_concurrent_tools() -> usize { 3 }

#[derive(Debug, Clone, Deserialize, Default)]
pub struct SessionConfig {
    #[serde(default = "default_auto_save_interval")]
    pub auto_save_interval: u64,
    
    #[serde(default = "default_max_sessions")]
    pub max_sessions: usize,
    
    #[serde(default = "default_true")]
    pub auto_restore: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct GrowthConfig {
    #[serde(default = "default_max_experiences")]
    pub max_experiences: usize,
    
    #[serde(default = "default_max_templates")]
    pub max_templates: usize,
    
    #[serde(default = "default_max_failure_patterns")]
    pub max_failure_patterns: usize,
    
    #[serde(default = "default_learning_base_value")]
    pub learning_base_value: f32,
    
    #[serde(default = "default_learning_step_weight")]
    pub learning_step_weight: f32,
    
    #[serde(default = "default_learning_retry_weight")]
    pub learning_retry_weight: f32,
    
    #[serde(default = "default_learning_tool_weight")]
    pub learning_tool_weight: f32,
    
    #[serde(default = "default_tool_recommendation_limit")]
    pub tool_recommendation_limit: usize,
    
    #[serde(default = "default_pattern_analysis_limit")]
    pub pattern_analysis_limit: usize,
    
    #[serde(default = "default_experience_analysis_days")]
    pub experience_analysis_days: u32,
}

impl Default for GrowthConfig {
    fn default() -> Self {
        Self {
            max_experiences: default_max_experiences(),
            max_templates: default_max_templates(),
            max_failure_patterns: default_max_failure_patterns(),
            learning_base_value: default_learning_base_value(),
            learning_step_weight: default_learning_step_weight(),
            learning_retry_weight: default_learning_retry_weight(),
            learning_tool_weight: default_learning_tool_weight(),
            tool_recommendation_limit: default_tool_recommendation_limit(),
            pattern_analysis_limit: default_pattern_analysis_limit(),
            experience_analysis_days: default_experience_analysis_days(),
        }
    }
}

fn default_auto_save_interval() -> u64 { 30 }
fn default_max_sessions() -> usize { 100 }

fn default_max_experiences() -> usize { 500 }
fn default_max_templates() -> usize { 100 }
fn default_max_failure_patterns() -> usize { 200 }
fn default_learning_base_value() -> f32 { 0.5 }
fn default_learning_step_weight() -> f32 { 0.1 }
fn default_learning_retry_weight() -> f32 { 0.2 }
fn default_learning_tool_weight() -> f32 { 0.15 }
fn default_tool_recommendation_limit() -> usize { 5 }
fn default_pattern_analysis_limit() -> usize { 10 }
fn default_experience_analysis_days() -> u32 { 30 }

#[derive(Debug, Clone, Deserialize)]
pub struct PromptsConfig {
    #[serde(default = "default_system_prompt")]
    pub system_prompt: String,
    
    #[serde(default = "default_summary_prefix")]
    pub summary_prefix: String,
    
    #[serde(default = "default_important_keywords")]
    pub important_keywords: Vec<String>,
}

fn default_system_prompt() -> String {
    "你是一个有用的AI助手。你可以使用工具来帮助用户完成任务。\n当需要使用工具时，请按照OpenAI function calling的格式进行调用。\n请保持回复简洁明了。".to_string()
}

fn default_summary_prefix() -> String {
    "[历史摘要]".to_string()
}

fn default_important_keywords() -> Vec<String> {
    vec!["```".to_string(), "决定".to_string(), "选择".to_string(), "decide".to_string()]
}

impl Default for PromptsConfig {
    fn default() -> Self {
        Self {
            system_prompt: default_system_prompt(),
            summary_prefix: default_summary_prefix(),
            important_keywords: default_important_keywords(),
        }
    }
}

impl Config {
    pub fn load() -> crate::Result<Self> {
        let config_paths = ["cactus.toml", ".cactus.toml", "~/.config/cactus/config.toml"];
        
        for path in &config_paths {
            let expanded = shellexpand::tilde(path);
            if Path::new(expanded.as_ref()).exists() {
                let content = std::fs::read_to_string(expanded.as_ref())?;
                let config: Config = toml::from_str(&content)
                    .map_err(|e| crate::CactusError::Config(format!("配置文件格式错误: {}", e)))?;
                config.validate()?;
                return Ok(config);
            }
        }
        
        Ok(Self::default())
    }
    
    fn validate(&self) -> crate::Result<()> {
        if self.model.local_base_url.is_empty() {
            return Err(crate::CactusError::Config("local_base_url 不能为空".into()));
        }
        if self.memory.max_tokens < 1024 {
            return Err(crate::CactusError::Config("max_tokens 不能小于 1024".into()));
        }
        if self.memory.compress_threshold <= 0.0 || self.memory.compress_threshold > 1.0 {
            return Err(crate::CactusError::Config("compress_threshold 必须在 0.0 到 1.0 之间".into()));
        }
        Ok(())
    }
}

impl Default for Config {
    fn default() -> Self {
        Self {
            identity: IdentityConfig::default(),
            soul: SoulConfig::default(),
            agent: AgentConfig::default(),
            model: ModelConfig {
                local_base_url: default_local_base_url(),
                local_model: default_local_model(),
                cloud_base_url: None,
                cloud_model: None,
                cloud_api_key: None,
                timeout_secs: default_timeout(),
                max_retries: default_max_retries(),
                fallback_to_cloud: default_fallback(),
            },
            memory: MemoryConfig::default(),
            tools: ToolsConfig {
                sandbox: true,
                read_only: false,
                allowed_paths: default_allowed_paths(),
                allowed_commands: default_allowed_commands(),
                timeout: default_tool_timeout(),
                max_concurrent: default_max_concurrent_tools(),
            },
            session: SessionConfig::default(),
            growth: GrowthConfig::default(),
            prompts: PromptsConfig::default(),
        }
    }
}
