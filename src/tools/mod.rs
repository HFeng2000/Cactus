pub mod registry;
pub mod executor;
mod web_tools;
mod tool_memory;
mod knowledge;
mod http_client;
mod web_search_v2;
mod browser_manager;
mod accessibility;
mod browser_use_tools;
mod agent_browser;
pub mod human_collab_browser;

pub use registry::{ToolRegistry, ToolHandler, Sandbox};
pub use executor::ToolExecutor;
pub use web_tools::{WebApiTool, WebScrapeTool};
pub use tool_memory::ToolMemory;
pub use knowledge::{Knowledge, KnowledgeExtractor};
pub use http_client::HttpClient;
pub use web_search_v2::{WebSearchV2Tool, WebFetchV2Tool};
pub use browser_manager::get_browser_manager;
pub use browser_use_tools::{BrowserUseFetchTool, BrowserUseSnapshotTool, BrowserUseActTool, BrowserUseCloseTool};
pub use agent_browser::AgentBrowserTool;
pub use human_collab_browser::{
    HumanCollabConnectTool, HumanCollabActTool, HumanCollabPauseTool, 
    HumanCollabResumeTool, HumanCollabWaitTool, HumanCollabSnapshotTool,
    is_paused, resume, is_waiting, has_session, clear_resume_signal, get_waiting_reason
};
pub use crate::permission::{
    PermissionRequestTool, PermissionGrantTool, PermissionDenyTool, 
    PermissionStatusTool, PermissionCheckTool
};

#[cfg(test)]
mod tests;
