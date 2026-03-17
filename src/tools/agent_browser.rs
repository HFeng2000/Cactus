use crate::{CactusError, Result, ToolDefinition, FunctionDefinition}; 
use super::registry::{ToolHandler, Sandbox}; 
use serde_json::json; 
use std::pin::Pin; 
use std::future::Future; 
use std::process::Command; 
use tokio::process::Command as TokioCommand; 
use std::collections::HashMap; 
use once_cell::sync::Lazy; 
use tokio::sync::Mutex; 

static AGENT_BROWSER_SESSIONS: Lazy<Mutex<HashMap<String, String>>> = 
    Lazy::new(|| Mutex::new(HashMap::new())); 

pub struct AgentBrowserTool; 

impl ToolHandler for AgentBrowserTool { 
    fn definition(&self) -> ToolDefinition {
        ToolDefinition {
            tool_type: "function".to_string(),
            function: FunctionDefinition {
                name: "agent_browser".to_string(),
                description: "使用agent-browser工具进行浏览器操作，支持浏览网站、操作网页元素等功能。".to_string(),
                parameters: json!({
                    "type": "object",
                    "properties": {
                        "action": {
                            "type": "string",
                            "enum": ["open", "snapshot", "click", "fill", "find", "get", "screenshot", "wait", "state", "auth", "close"],
                            "description": "操作类型：open(导航), snapshot(获取快照), click(点击), fill(填写), find(查找), get(获取), screenshot(截图), wait(等待), state(状态管理), auth(认证管理), close(关闭)"
                        },
                        "url": {
                            "type": "string",
                            "description": "导航的URL（open操作时必需）"
                        },
                        "ref_id": {
                            "type": "string",
                            "description": "元素引用ID（如@e1，click/fill/get操作时使用）"
                        },
                        "value": {
                            "type": "string",
                            "description": "操作值（fill/find/get/screenshot/wait/state/auth操作时使用）"
                        },
                        "session_id": {
                            "type": "string",
                            "description": "会话ID，用于保持会话状态",
                            "default": "default"
                        }
                    },
                    "required": ["action"]
                }),
            },
        }
    }
    
    fn execute(&self, args: serde_json::Value, _sandbox: &Sandbox) -> Pin<Box<dyn Future<Output = Result<String>> + Send>> {
        let action = args["action"].as_str().unwrap_or("").to_string();
        let url = args["url"].as_str().unwrap_or("").to_string();
        let ref_id = args["ref_id"].as_str().unwrap_or("").to_string();
        let value = args["value"].as_str().unwrap_or("").to_string();
        let session_id = args["session_id"].as_str().unwrap_or("default").to_string();
        
        Box::pin(async move {
            match action.as_str() {
                "open" => agent_browser_open(&url, &session_id).await,
                "snapshot" => agent_browser_snapshot(&session_id).await,
                "click" => agent_browser_click(&ref_id, &session_id).await,
                "fill" => agent_browser_fill(&ref_id, &value, &session_id).await,
                "find" => agent_browser_find(&ref_id, &value, &session_id).await,
                "get" => agent_browser_get(&ref_id, &value, &session_id).await,
                "screenshot" => agent_browser_screenshot(&value, &session_id).await,
                "wait" => agent_browser_wait(&value, &session_id).await,
                "state" => agent_browser_state(&value, &session_id).await,
                "auth" => agent_browser_auth(&value, &session_id).await,
                "close" => agent_browser_close(&session_id).await,
                _ => Err(CactusError::Tool(format!("未知操作: {}", action))),
            }
        })
    } 
} 

async fn agent_browser_open(url: &str, session_id: &str) -> Result<String> {
    if url.is_empty() {
        return Err(CactusError::Tool("导航操作需要URL参数".into()));
    }
    
    // 检查agent-browser是否安装
    if !is_agent_browser_installed().await {
        return Err(CactusError::Tool("agent-browser未安装，请先安装: npm install -g agent-browser".into()));
    }
    
    let output = TokioCommand::new("npx")
        .arg("agent-browser")
        .arg("open")
        .arg(url)
        .arg("--session")
        .arg(session_id)
        .output()
        .await
        .map_err(|e| CactusError::Tool(format!("执行agent-browser失败: {}", e)))?;
    
    if !output.status.success() {
        let error = String::from_utf8_lossy(&output.stderr);
        return Err(CactusError::Tool(format!("agent-browser执行失败: {}", error)));
    }
    
    let result = String::from_utf8_lossy(&output.stdout);
    
    // 保存会话信息
    let mut sessions = AGENT_BROWSER_SESSIONS.lock().await;
    sessions.insert(session_id.to_string(), url.to_string());
    
    Ok(format!("✅ 导航成功到: {}\n\n{}", url, result))
}

async fn agent_browser_snapshot(session_id: &str) -> Result<String> {
    // 检查agent-browser是否安装
    if !is_agent_browser_installed().await {
        return Err(CactusError::Tool("agent-browser未安装，请先安装: npm install -g agent-browser".into()));
    }
    
    let output = TokioCommand::new("npx")
        .arg("agent-browser")
        .arg("snapshot")
        .arg("--session")
        .arg(session_id)
        .output()
        .await
        .map_err(|e| CactusError::Tool(format!("执行agent-browser失败: {}", e)))?;
    
    if !output.status.success() {
        let error = String::from_utf8_lossy(&output.stderr);
        return Err(CactusError::Tool(format!("agent-browser执行失败: {}", error)));
    }
    
    let result = String::from_utf8_lossy(&output.stdout);
    Ok(format!("✅ 获取快照成功\n\n{}", result))
}

async fn agent_browser_click(ref_id: &str, session_id: &str) -> Result<String> {
    if ref_id.is_empty() {
        return Err(CactusError::Tool("点击操作需要ref_id参数".into()));
    }
    
    // 检查agent-browser是否安装
    if !is_agent_browser_installed().await {
        return Err(CactusError::Tool("agent-browser未安装，请先安装: npm install -g agent-browser".into()));
    }
    
    let output = TokioCommand::new("npx")
        .arg("agent-browser")
        .arg("click")
        .arg(ref_id)
        .arg("--session")
        .arg(session_id)
        .output()
        .await
        .map_err(|e| CactusError::Tool(format!("执行agent-browser失败: {}", e)))?;
    
    if !output.status.success() {
        let error = String::from_utf8_lossy(&output.stderr);
        return Err(CactusError::Tool(format!("agent-browser执行失败: {}", error)));
    }
    
    let result = String::from_utf8_lossy(&output.stdout);
    Ok(format!("✅ 点击操作成功\n\n{}", result))
}

async fn agent_browser_fill(ref_id: &str, value: &str, session_id: &str) -> Result<String> {
    if ref_id.is_empty() || value.is_empty() {
        return Err(CactusError::Tool("填写操作需要ref_id和value参数".into()));
    }
    
    // 检查agent-browser是否安装
    if !is_agent_browser_installed().await {
        return Err(CactusError::Tool("agent-browser未安装，请先安装: npm install -g agent-browser".into()));
    }
    
    let output = TokioCommand::new("npx")
        .arg("agent-browser")
        .arg("fill")
        .arg(ref_id)
        .arg(value)
        .arg("--session")
        .arg(session_id)
        .output()
        .await
        .map_err(|e| CactusError::Tool(format!("执行agent-browser失败: {}", e)))?;
    
    if !output.status.success() {
        let error = String::from_utf8_lossy(&output.stderr);
        return Err(CactusError::Tool(format!("agent-browser执行失败: {}", error)));
    }
    
    let result = String::from_utf8_lossy(&output.stdout);
    Ok(format!("✅ 填写操作成功\n\n{}", result))
}

async fn agent_browser_close(session_id: &str) -> Result<String> {
    // 检查agent-browser是否安装
    if !is_agent_browser_installed().await {
        return Err(CactusError::Tool("agent-browser未安装，请先安装: npm install -g agent-browser".into()));
    }
    
    let output = TokioCommand::new("npx")
        .arg("agent-browser")
        .arg("close")
        .arg("--session")
        .arg(session_id)
        .output()
        .await
        .map_err(|e| CactusError::Tool(format!("执行agent-browser失败: {}", e)))?;
    
    // 即使失败也继续，因为可能会话已经不存在
    
    // 清除会话信息
    let mut sessions = AGENT_BROWSER_SESSIONS.lock().await;
    sessions.remove(session_id);
    
    Ok(format!("✅ 关闭会话: {}", session_id))
}

async fn agent_browser_find(ref_id: &str, value: &str, session_id: &str) -> Result<String> {
    // 检查agent-browser是否安装
    if !is_agent_browser_installed().await {
        return Err(CactusError::Tool("agent-browser未安装，请先安装: npm install -g agent-browser".into()));
    }
    
    let output = TokioCommand::new("npx")
        .arg("agent-browser")
        .arg("find")
        .arg(ref_id)
        .arg("click")
        .arg("--name")
        .arg(value)
        .arg("--session")
        .arg(session_id)
        .output()
        .await
        .map_err(|e| CactusError::Tool(format!("执行agent-browser失败: {}", e)))?;
    
    if !output.status.success() {
        let error = String::from_utf8_lossy(&output.stderr);
        return Err(CactusError::Tool(format!("agent-browser执行失败: {}", error)));
    }
    
    let result = String::from_utf8_lossy(&output.stdout);
    Ok(format!("✅ 查找并点击操作成功\n\n{}", result))
}

async fn agent_browser_get(ref_id: &str, value: &str, session_id: &str) -> Result<String> {
    // 检查agent-browser是否安装
    if !is_agent_browser_installed().await {
        return Err(CactusError::Tool("agent-browser未安装，请先安装: npm install -g agent-browser".into()));
    }
    
    let output = TokioCommand::new("npx")
        .arg("agent-browser")
        .arg("get")
        .arg(value)
        .arg(ref_id)
        .arg("--session")
        .arg(session_id)
        .output()
        .await
        .map_err(|e| CactusError::Tool(format!("执行agent-browser失败: {}", e)))?;
    
    if !output.status.success() {
        let error = String::from_utf8_lossy(&output.stderr);
        return Err(CactusError::Tool(format!("agent-browser执行失败: {}", error)));
    }
    
    let result = String::from_utf8_lossy(&output.stdout);
    Ok(format!("✅ 获取元素属性成功\n\n{}", result))
}

async fn agent_browser_screenshot(value: &str, session_id: &str) -> Result<String> {
    // 检查agent-browser是否安装
    if !is_agent_browser_installed().await {
        return Err(CactusError::Tool("agent-browser未安装，请先安装: npm install -g agent-browser".into()));
    }
    
    let mut command = TokioCommand::new("npx");
    command.arg("agent-browser").arg("screenshot");
    
    if !value.is_empty() {
        for arg in value.split_whitespace() {
            command.arg(arg);
        }
    }
    
    command.arg("--session").arg(session_id);
    
    let output = command.output()
        .await
        .map_err(|e| CactusError::Tool(format!("执行agent-browser失败: {}", e)))?;
    
    if !output.status.success() {
        let error = String::from_utf8_lossy(&output.stderr);
        return Err(CactusError::Tool(format!("agent-browser执行失败: {}", error)));
    }
    
    let result = String::from_utf8_lossy(&output.stdout);
    Ok(format!("✅ 截图操作成功\n\n{}", result))
}

async fn agent_browser_wait(value: &str, session_id: &str) -> Result<String> {
    // 检查agent-browser是否安装
    if !is_agent_browser_installed().await {
        return Err(CactusError::Tool("agent-browser未安装，请先安装: npm install -g agent-browser".into()));
    }
    
    let mut command = TokioCommand::new("npx");
    command.arg("agent-browser").arg("wait");
    
    if !value.is_empty() {
        for arg in value.split_whitespace() {
            command.arg(arg);
        }
    }
    
    command.arg("--session").arg(session_id);
    
    let output = command.output()
        .await
        .map_err(|e| CactusError::Tool(format!("执行agent-browser失败: {}", e)))?;
    
    if !output.status.success() {
        let error = String::from_utf8_lossy(&output.stderr);
        return Err(CactusError::Tool(format!("agent-browser执行失败: {}", error)));
    }
    
    let result = String::from_utf8_lossy(&output.stdout);
    Ok(format!("✅ 等待操作成功\n\n{}", result))
}

async fn agent_browser_state(value: &str, session_id: &str) -> Result<String> {
    // 检查agent-browser是否安装
    if !is_agent_browser_installed().await {
        return Err(CactusError::Tool("agent-browser未安装，请先安装: npm install -g agent-browser".into()));
    }
    
    let mut command = TokioCommand::new("npx");
    command.arg("agent-browser").arg("state");
    
    if !value.is_empty() {
        for arg in value.split_whitespace() {
            command.arg(arg);
        }
    }
    
    command.arg("--session").arg(session_id);
    
    let output = command.output()
        .await
        .map_err(|e| CactusError::Tool(format!("执行agent-browser失败: {}", e)))?;
    
    if !output.status.success() {
        let error = String::from_utf8_lossy(&output.stderr);
        return Err(CactusError::Tool(format!("agent-browser执行失败: {}", error)));
    }
    
    let result = String::from_utf8_lossy(&output.stdout);
    Ok(format!("✅ 状态管理操作成功\n\n{}", result))
}

async fn agent_browser_auth(value: &str, session_id: &str) -> Result<String> {
    // 检查agent-browser是否安装
    if !is_agent_browser_installed().await {
        return Err(CactusError::Tool("agent-browser未安装，请先安装: npm install -g agent-browser".into()));
    }
    
    let mut command = TokioCommand::new("npx");
    command.arg("agent-browser").arg("auth");
    
    if !value.is_empty() {
        for arg in value.split_whitespace() {
            command.arg(arg);
        }
    }
    
    command.arg("--session").arg(session_id);
    
    let output = command.output()
        .await
        .map_err(|e| CactusError::Tool(format!("执行agent-browser失败: {}", e)))?;
    
    if !output.status.success() {
        let error = String::from_utf8_lossy(&output.stderr);
        return Err(CactusError::Tool(format!("agent-browser执行失败: {}", error)));
    }
    
    let result = String::from_utf8_lossy(&output.stdout);
    Ok(format!("✅ 认证管理操作成功\n\n{}", result))
} 

async fn is_agent_browser_installed() -> bool { 
    let output = TokioCommand::new("npx") 
        .arg("agent-browser") 
        .arg("--version") 
        .output() 
        .await; 
    
    output.map(|o| o.status.success()).unwrap_or(false) 
}