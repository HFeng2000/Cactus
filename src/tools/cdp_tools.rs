use crate::{CactusError, Result, ToolDefinition, FunctionDefinition};
use super::registry::{ToolHandler, Sandbox};
use super::cdp_client::{CDPClient, find_chrome_debug_port, accessibility_node_to_yaml};
use serde_json::json;
use std::pin::Pin;
use std::future::Future;
use once_cell::sync::Lazy;
use std::sync::Arc;
use tokio::sync::Mutex;

static CDP_CLIENT: Lazy<Arc<Mutex<Option<CDPClient>>>> = Lazy::new(|| Arc::new(Mutex::new(None)));

pub struct CDPFetchTool;

impl ToolHandler for CDPFetchTool {
    fn definition(&self) -> ToolDefinition {
        ToolDefinition {
            tool_type: "function".to_string(),
            function: FunctionDefinition {
                name: "cdp_fetch".to_string(),
                description: "使用 Chrome DevTools Protocol 获取网页内容。需要先启动 Chrome 并开启远程调试：open -a \"Google Chrome\" --args --remote-debugging-port=9222".to_string(),
                parameters: json!({
                    "type": "object",
                    "properties": {
                        "url": { 
                            "type": "string", 
                            "description": "要获取的网页URL" 
                        },
                        "format": {
                            "type": "string",
                            "enum": ["yaml", "text", "html", "json"],
                            "description": "输出格式：yaml(无障碍树), text(纯文本), html(原始HTML), json(结构化数据)",
                            "default": "yaml"
                        },
                        "wait_time": {
                            "type": "integer",
                            "description": "等待页面加载时间（毫秒）",
                            "default": 2000
                        }
                    },
                    "required": ["url"]
                }),
            },
        }
    }
    
    fn execute(&self, args: serde_json::Value, _sandbox: &Sandbox) -> Pin<Box<dyn Future<Output = Result<String>> + Send>> {
        let url = args["url"].as_str().unwrap_or("").to_string();
        let format = args["format"].as_str().unwrap_or("yaml").to_string();
        let wait_time = args["wait_time"].as_u64().unwrap_or(2000);
        
        Box::pin(async move {
            if url.is_empty() {
                return Err(CactusError::Tool("缺少URL参数".into()));
            }
            
            let mut client_guard = CDP_CLIENT.lock().await;
            
            if client_guard.is_none() {
                eprintln!("🔍 [CDP] 查找 Chrome 调试端口...");
                let port = find_chrome_debug_port().await
                    .ok_or_else(|| CactusError::Tool(
                        "未找到 Chrome 调试端口。请先启动 Chrome 并开启远程调试：\n\
                        macOS: open -a \"Google Chrome\" --args --remote-debugging-port=9222\n\
                        或者使用 web_fetch_v2 工具获取静态页面内容".to_string()
                    ))?;
                
                eprintln!("🔌 [CDP] 连接到端口 {}...", port);
                let client = CDPClient::connect(port).await?;
                
                *client_guard = Some(client);
            }
            
            let client = client_guard.as_ref().unwrap();
            let ws_url = client.get_ws_url();
            
            eprintln!("🌐 [CDP] 开始获取页面: {}", url);
            eprintln!("ℹ️ [CDP] WebSocket URL: {}", ws_url);
            eprintln!("⚠️ [CDP] 注意：完整的 CDP 功能需要 WebSocket 支持");
            eprintln!("💡 [CDP] 建议：使用 web_fetch_v2 工具获取静态页面内容");
            
            Ok(format!(
                "## CDP 连接信息\n\n\
                - **WebSocket URL**: {}\n\
                - **目标 URL**: {}\n\
                - **格式**: {}\n\
                - **等待时间**: {}ms\n\n\
                ⚠️ **注意**: 完整的 CDP 浏览器自动化功能需要 WebSocket 支持。\n\
                当前实现仅支持连接检测。\n\n\
                💡 **建议**: 使用 `web_fetch_v2` 工具获取静态页面内容：\n\
                ```\n\
                使用 web_fetch_v2 获取 {} 的内容\n\
                ```",
                ws_url, url, format, wait_time, url
            ))
        })
    }
}

pub struct CDPActTool;

impl ToolHandler for CDPActTool {
    fn definition(&self) -> ToolDefinition {
        ToolDefinition {
            tool_type: "function".to_string(),
            function: FunctionDefinition {
                name: "cdp_act".to_string(),
                description: "使用 Chrome DevTools Protocol 在网页上执行交互操作。需要 WebSocket 支持。".to_string(),
                parameters: json!({
                    "type": "object",
                    "properties": {
                        "action": {
                            "type": "string",
                            "enum": ["click", "type", "scroll", "evaluate", "wait"],
                            "description": "操作类型"
                        },
                        "selector": {
                            "type": "string",
                            "description": "CSS选择器"
                        },
                        "value": {
                            "type": "string",
                            "description": "输入值或脚本"
                        }
                    },
                    "required": ["action"]
                }),
            },
        }
    }
    
    fn execute(&self, args: serde_json::Value, _sandbox: &Sandbox) -> Pin<Box<dyn Future<Output = Result<String>> + Send>> {
        let action = args["action"].as_str().unwrap_or("").to_string();
        
        Box::pin(async move {
            Ok(format!(
                "⚠️ CDP 交互操作需要 WebSocket 支持。\n\n\
                💡 **建议**: 使用 `browser_use_act` 工具进行浏览器交互：\n\
                ```\n\
                使用 browser_use_act 点击按钮\n\
                ```\n\n\
                或者使用 `web_fetch_v2` 获取页面内容后手动操作。\n\n\
                请求的操作: {}",
                action
            ))
        })
    }
}

pub struct CDPSnapshotTool;

impl ToolHandler for CDPSnapshotTool {
    fn definition(&self) -> ToolDefinition {
        ToolDefinition {
            tool_type: "function".to_string(),
            function: FunctionDefinition {
                name: "cdp_snapshot".to_string(),
                description: "使用 Chrome DevTools Protocol 获取当前页面的快照".to_string(),
                parameters: json!({
                    "type": "object",
                    "properties": {
                        "include_screenshot": {
                            "type": "boolean",
                            "description": "是否包含截图",
                            "default": false
                        }
                    }
                }),
            },
        }
    }
    
    fn execute(&self, _args: serde_json::Value, _sandbox: &Sandbox) -> Pin<Box<dyn Future<Output = Result<String>> + Send>> {
        Box::pin(async move {
            Ok(
                "⚠️ CDP 快照功能需要 WebSocket 支持。\n\n\
                💡 **建议**: 使用 `browser_use_snapshot` 工具获取页面快照：\n\
                ```\n\
                使用 browser_use_snapshot 获取页面快照\n\
                ```\n\n\
                或者使用 `web_fetch_v2` 获取页面内容。".to_string()
            )
        })
    }
}

pub struct CDPCloseTool;

impl ToolHandler for CDPCloseTool {
    fn definition(&self) -> ToolDefinition {
        ToolDefinition {
            tool_type: "function".to_string(),
            function: FunctionDefinition {
                name: "cdp_close".to_string(),
                description: "关闭 Chrome DevTools Protocol 连接".to_string(),
                parameters: json!({
                    "type": "object",
                    "properties": {}
                }),
            },
        }
    }
    
    fn execute(&self, _args: serde_json::Value, _sandbox: &Sandbox) -> Pin<Box<dyn Future<Output = Result<String>> + Send>> {
        Box::pin(async move {
            let mut client_guard = CDP_CLIENT.lock().await;
            *client_guard = None;
            Ok("✅ CDP 连接已关闭".to_string())
        })
    }
}
