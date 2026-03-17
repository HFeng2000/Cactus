use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tokio::sync::Mutex;
use crate::CactusError;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccessibilityNode {
    #[serde(rename = "nodeId")]
    pub node_id: Option<i64>,
    pub role: Option<CDPValue>,
    pub name: Option<CDPValue>,
    pub value: Option<CDPValue>,
    pub properties: Option<Vec<AccessibilityNodeProperty>>,
    #[serde(rename = "childIds")]
    pub child_ids: Option<Vec<i64>>,
    pub children: Option<Vec<AccessibilityNode>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CDPValue {
    #[serde(rename = "type")]
    pub value_type: Option<String>,
    pub value: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccessibilityNodeProperty {
    pub name: String,
    pub value: CDPValue,
}

pub struct CDPClient {
    http_client: reqwest::Client,
    ws_url: String,
}

impl CDPClient {
    pub async fn connect(port: u16) -> Result<Self, CactusError> {
        let debug_url = format!("http://127.0.0.1:{}/json", port);
        
        eprintln!("🔍 [CDP] 正在连接到 Chrome 调试端口: {}", debug_url);
        
        let http_client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(30))
            .build()
            .map_err(|e| CactusError::Tool(format!("创建HTTP客户端失败: {}", e)))?;
        
        let response = http_client.get(&debug_url).send().await
            .map_err(|e| CactusError::Tool(format!("连接Chrome失败: {}。请确保Chrome已启动并开启远程调试端口", e)))?;
        
        let tabs: Vec<serde_json::Value> = response.json().await
            .map_err(|e| CactusError::Tool(format!("解析响应失败: {}", e)))?;
        
        let ws_url = tabs
            .iter()
            .find(|tab| tab["type"] == "page")
            .and_then(|tab| tab["webSocketDebuggerUrl"].as_str())
            .map(|s| s.to_string())
            .ok_or_else(|| CactusError::Tool("未找到可用的页面标签".to_string()))?;
        
        eprintln!("✅ [CDP] 找到 WebSocket URL: {}", ws_url);
        
        Ok(Self { http_client, ws_url })
    }
    
    pub fn get_ws_url(&self) -> &str {
        &self.ws_url
    }
    
    pub async fn find_chrome_debug_port() -> Option<u16> {
        for port in [9222, 9223, 9224, 9225] {
            let url = format!("http://127.0.0.1:{}/json", port);
            if reqwest::get(&url).await.is_ok() {
                eprintln!("🔍 [CDP] 找到 Chrome 调试端口: {}", port);
                return Some(port);
            }
        }
        None
    }
}

pub fn accessibility_node_to_yaml(node: &AccessibilityNode, indent: usize) -> String {
    let indent_str = "  ".repeat(indent);
    let mut lines = Vec::new();
    
    if let Some(role) = &node.role {
        if let Some(role_value) = &role.value {
            lines.push(format!("{}- role: {}", indent_str, role_value));
        }
    }
    
    if let Some(name) = &node.name {
        if let Some(name_value) = &name.value {
            if !name_value.is_empty() {
                let sanitized = &name_value.replace('\n', " ").trim().to_string();
                if sanitized.contains(':') || sanitized.contains('"') {
                    lines.push(format!("{}  name: \"{}\"", indent_str, sanitized.replace('"', "\\\"")));
                } else {
                    lines.push(format!("{}  name: {}", indent_str, sanitized));
                }
            }
        }
    }
    
    if let Some(value) = &node.value {
        if let Some(value_str) = &value.value {
            if !value_str.is_empty() {
                let truncated: String = value_str.chars().take(100).collect();
                if truncated.contains(':') || truncated.contains('"') {
                    lines.push(format!("{}  value: \"{}\"", indent_str, truncated.replace('"', "\\\"")));
                } else {
                    lines.push(format!("{}  value: {}", indent_str, truncated));
                }
            }
        }
    }
    
    if let Some(children) = &node.children {
        if !children.is_empty() {
            lines.push(format!("{}  children:", indent_str));
            for child in children {
                lines.push(accessibility_node_to_yaml(child, indent + 2));
            }
        }
    }
    
    lines.join("\n")
}

pub async fn find_chrome_debug_port() -> Option<u16> {
    for port in [9222, 9223, 9224, 9225] {
        let url = format!("http://127.0.0.1:{}/json", port);
        if reqwest::get(&url).await.is_ok() {
            eprintln!("🔍 [CDP] 找到 Chrome 调试端口: {}", port);
            return Some(port);
        }
    }
    None
}
