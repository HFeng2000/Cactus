mod cli;
mod config;
mod context;
mod error;
mod growth;
mod heartbeat;
mod logging;
mod memory;
mod message;
mod model;
mod permission;
mod session;
mod skills;
mod tools;

#[cfg(test)]
mod lib_tests;

pub use cli::Cli;
pub use config::{Config, MemoryConfig, PromptsConfig, IdentityConfig, SoulConfig};
pub use context::{ContextManager, ContextStats};
pub use error::{CactusError, Result};
pub use growth::{Experience, GrowthEngine, GrowthStats};
pub use heartbeat::{HeartbeatConfig, HeartbeatManager, HeartbeatAction};
pub use logging::init_logging;
pub use memory::{Memory, MemorySystem, MemoryType, MemoryStats};
pub use message::{Message, Role, ApiMessage};
pub use model::{ModelClient, ModelRouter, ChatResponse, ToolDefinition, FunctionDefinition, ToolCallResponse};
pub use permission::{PermissionRequestTool, PermissionGrantTool, PermissionDenyTool, PermissionStatusTool, PermissionCheckTool};
pub use session::{SessionManager, Session};
pub use skills::{Skill, SkillMeta, SkillRegistry};
pub use tools::{ToolRegistry, ToolExecutor, ToolMemory, Knowledge, KnowledgeExtractor};
