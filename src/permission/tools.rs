use crate::{Result, ToolDefinition, FunctionDefinition};
use crate::tools::registry::{ToolHandler, Sandbox};
use super::{PermissionManager, PermissionType, PermissionLevel, format_permission_request};
use serde_json::json;
use std::pin::Pin;
use std::future::Future;
use once_cell::sync::Lazy;

static PERMISSION_MANAGER: Lazy<PermissionManager> = 
    Lazy::new(PermissionManager::new);

fn get_permission_manager() -> &'static PermissionManager {
    &PERMISSION_MANAGER
}

pub struct PermissionRequestTool;

impl ToolHandler for PermissionRequestTool {
    fn definition(&self) -> ToolDefinition {
        ToolDefinition {
            tool_type: "function".to_string(),
            function: FunctionDefinition {
                name: "permission_request".to_string(),
                description: "申请执行敏感操作的权限。当需要访问用户目录、执行敏感命令时，必须先调用此工具获取用户授权。申请后会等待用户授权，授权完成后可继续执行。".to_string(),
                parameters: json!({
                    "type": "object",
                    "properties": {
                        "permission_type": {
                            "type": "string",
                            "enum": ["FileAccess", "DirectoryAccess", "CommandExecution", "NetworkAccess", "BrowserAccess", "SystemConfig"],
                            "description": "权限类型"
                        },
                        "resource": {
                            "type": "string",
                            "description": "要访问的资源路径或命令"
                        },
                        "reason": {
                            "type": "string",
                            "description": "申请原因，解释为什么需要这个权限"
                        }
                    },
                    "required": ["permission_type", "resource", "reason"]
                }),
            },
        }
    }
    
    fn execute(&self, args: serde_json::Value, _sandbox: &Sandbox) -> Pin<Box<dyn Future<Output = Result<String>> + Send>> {
        let permission_type_str = args["permission_type"].as_str().unwrap_or("").to_string();
        let resource = args["resource"].as_str().unwrap_or("").to_string();
        let reason = args["reason"].as_str().unwrap_or("").to_string();
        
        Box::pin(async move {
            let permission_type = match permission_type_str.as_str() {
                "FileAccess" => PermissionType::FileAccess,
                "DirectoryAccess" => PermissionType::DirectoryAccess,
                "CommandExecution" => PermissionType::CommandExecution,
                "NetworkAccess" => PermissionType::NetworkAccess,
                "BrowserAccess" => PermissionType::BrowserAccess,
                "SystemConfig" => PermissionType::SystemConfig,
                _ => return Err(crate::CactusError::Tool(format!("未知权限类型: {}", permission_type_str))),
            };
            
            let manager = get_permission_manager();
            
            let level = manager.check_permission(&permission_type, &resource)?;
            
            match level {
                PermissionLevel::AlwaysAllowed => {
                    Ok(format!("✅ 已有永久授权: {} ({})\n\n可以直接执行操作。", resource, permission_type))
                }
                PermissionLevel::Allowed => {
                    Ok(format!("✅ 已有临时授权: {} ({})\n\n可以直接执行操作。", resource, permission_type))
                }
                PermissionLevel::Denied => {
                    Err(crate::CactusError::Tool(format!("权限已被拒绝: {}", resource)))
                }
                PermissionLevel::Ask => {
                    let request = manager.create_request(permission_type, resource, reason)?;
                    Ok(format_permission_request(&request))
                }
            }
        })
    }
}

pub struct PermissionGrantTool;

impl ToolHandler for PermissionGrantTool {
    fn definition(&self) -> ToolDefinition {
        ToolDefinition {
            tool_type: "function".to_string(),
            function: FunctionDefinition {
                name: "permission_grant".to_string(),
                description: "授权AI执行某个操作。临时授权仅本轮对话有效，永久授权会保存到配置文件。授权后AI会继续执行原任务。".to_string(),
                parameters: json!({
                    "type": "object",
                    "properties": {
                        "request_id": {
                            "type": "string",
                            "description": "权限请求ID"
                        },
                        "always_allow": {
                            "type": "boolean",
                            "description": "是否永久授权（保存到配置文件，下次启动仍有效）",
                            "default": false
                        }
                    },
                    "required": ["request_id"]
                }),
            },
        }
    }
    
    fn execute(&self, args: serde_json::Value, _sandbox: &Sandbox) -> Pin<Box<dyn Future<Output = Result<String>> + Send>> {
        let request_id = args["request_id"].as_str().unwrap_or("").to_string();
        let always_allow = args["always_allow"].as_bool().unwrap_or(false);
        
        Box::pin(async move {
            let manager = get_permission_manager();
            
            if let Some(request) = manager.get_request(&request_id) {
                manager.grant_permission(&request_id, always_allow)?;
                
                if always_allow {
                    Ok(format!(
                        "✅ 已永久授权: {} ({})\n\n\
                        📁 授权已保存到配置文件，下次启动仍有效。\n\
                        💡 请重新输入您的请求，AI将继续执行。",
                        request.resource, request.permission_type
                    ))
                } else {
                    Ok(format!(
                        "✅ 已临时授权: {} ({})\n\n\
                        ⏳ 授权仅本轮对话有效。\n\
                        💡 请重新输入您的请求，AI将继续执行。",
                        request.resource, request.permission_type
                    ))
                }
            } else {
                Err(crate::CactusError::Tool(format!("找不到权限请求: {}", request_id)))
            }
        })
    }
}

pub struct PermissionDenyTool;

impl ToolHandler for PermissionDenyTool {
    fn definition(&self) -> ToolDefinition {
        ToolDefinition {
            tool_type: "function".to_string(),
            function: FunctionDefinition {
                name: "permission_deny".to_string(),
                description: "拒绝AI执行某个操作的权限请求。".to_string(),
                parameters: json!({
                    "type": "object",
                    "properties": {
                        "request_id": {
                            "type": "string",
                            "description": "权限请求ID"
                        }
                    },
                    "required": ["request_id"]
                }),
            },
        }
    }
    
    fn execute(&self, args: serde_json::Value, _sandbox: &Sandbox) -> Pin<Box<dyn Future<Output = Result<String>> + Send>> {
        let request_id = args["request_id"].as_str().unwrap_or("").to_string();
        
        Box::pin(async move {
            let manager = get_permission_manager();
            
            if let Some(request) = manager.get_request(&request_id) {
                manager.deny_permission(&request_id)?;
                Ok(format!("❌ 已拒绝: {} ({})", request.resource, request.permission_type))
            } else {
                Err(crate::CactusError::Tool(format!("找不到权限请求: {}", request_id)))
            }
        })
    }
}

pub struct PermissionStatusTool;

impl ToolHandler for PermissionStatusTool {
    fn definition(&self) -> ToolDefinition {
        ToolDefinition {
            tool_type: "function".to_string(),
            function: FunctionDefinition {
                name: "permission_status".to_string(),
                description: "查看当前待处理的权限请求、永久授权和临时授权。用于确认授权状态。".to_string(),
                parameters: json!({
                    "type": "object",
                    "properties": {}
                }),
            },
        }
    }
    
    fn execute(&self, _args: serde_json::Value, _sandbox: &Sandbox) -> Pin<Box<dyn Future<Output = Result<String>> + Send>> {
        Box::pin(async move {
            let manager = get_permission_manager();
            let pending = manager.get_pending_requests();
            let permanent = manager.list_permanent_permissions();
            let temp = manager.list_temp_permissions();
            
            let mut result = String::new();
            
            if pending.is_empty() {
                result.push_str("📋 待处理权限请求: 无\n\n");
            } else {
                result.push_str(&format!("📋 待处理权限请求 ({} 个):\n", pending.len()));
                for request in pending {
                    result.push_str(&format!(
                        "  • [{}] {} - {}\n    风险: {} | 原因: {}\n",
                        &request.id[..8.min(request.id.len())],
                        request.permission_type,
                        request.resource,
                        request.risk_level,
                        request.reason
                    ));
                }
                result.push_str("\n");
            }
            
            if permanent.is_empty() {
                result.push_str("🔐 永久授权: 无\n\n");
            } else {
                result.push_str(&format!("🔐 永久授权 ({} 个):\n", permanent.len()));
                for rule in permanent {
                    result.push_str(&format!(
                        "  • {} - {}\n",
                        rule.permission_type,
                        rule.resource
                    ));
                }
                result.push_str("\n");
            }
            
            if temp.is_empty() {
                result.push_str("⏳ 临时授权: 无\n");
            } else {
                result.push_str(&format!("⏳ 临时授权 ({} 个):\n", temp.len()));
                for t in temp {
                    result.push_str(&format!(
                        "  • {} - {}\n",
                        t.permission_type,
                        t.resource
                    ));
                }
            }
            
            result.push_str("\n💡 临时授权仅本轮对话有效，永久授权保存在配置文件中。");
            
            Ok(result)
        })
    }
}

pub struct PermissionCheckTool;

impl ToolHandler for PermissionCheckTool {
    fn definition(&self) -> ToolDefinition {
        ToolDefinition {
            tool_type: "function".to_string(),
            function: FunctionDefinition {
                name: "permission_check".to_string(),
                description: "检查某个资源或操作是否已授权。从配置文件和临时文件读取，不依赖聊天记录。执行敏感操作前应先检查权限。".to_string(),
                parameters: json!({
                    "type": "object",
                    "properties": {
                        "permission_type": {
                            "type": "string",
                            "enum": ["FileAccess", "DirectoryAccess", "CommandExecution", "NetworkAccess", "BrowserAccess", "SystemConfig"],
                            "description": "权限类型"
                        },
                        "resource": {
                            "type": "string",
                            "description": "要检查的资源路径或命令"
                        }
                    },
                    "required": ["permission_type", "resource"]
                }),
            },
        }
    }
    
    fn execute(&self, args: serde_json::Value, _sandbox: &Sandbox) -> Pin<Box<dyn Future<Output = Result<String>> + Send>> {
        let permission_type_str = args["permission_type"].as_str().unwrap_or("").to_string();
        let resource = args["resource"].as_str().unwrap_or("").to_string();
        
        Box::pin(async move {
            let permission_type = match permission_type_str.as_str() {
                "FileAccess" => PermissionType::FileAccess,
                "DirectoryAccess" => PermissionType::DirectoryAccess,
                "CommandExecution" => PermissionType::CommandExecution,
                "NetworkAccess" => PermissionType::NetworkAccess,
                "BrowserAccess" => PermissionType::BrowserAccess,
                "SystemConfig" => PermissionType::SystemConfig,
                _ => return Err(crate::CactusError::Tool(format!("未知权限类型: {}", permission_type_str))),
            };
            
            let manager = get_permission_manager();
            let level = manager.check_permission(&permission_type, &resource)?;
            let risk = manager.assess_risk(&permission_type, &resource);
            
            let status = match level {
                PermissionLevel::AlwaysAllowed => "✅ 已永久授权（配置文件）",
                PermissionLevel::Allowed => "⏳ 已临时授权（本轮有效）",
                PermissionLevel::Denied => "❌ 已拒绝",
                PermissionLevel::Ask => "⏳ 需要申请",
            };
            
            Ok(format!(
                "🔍 权限检查结果\n\n\
                📁 资源: {}\n\
                📝 类型: {}\n\
                ⚠️ 风险等级: {}\n\
                🔐 状态: {}\n\n\
                {}",
                resource,
                permission_type,
                risk,
                status,
                match level {
                    PermissionLevel::AlwaysAllowed | PermissionLevel::Allowed => "💡 可以直接执行此操作。",
                    PermissionLevel::Denied => "💡 此操作已被拒绝。",
                    PermissionLevel::Ask => "💡 需要先调用 permission_request 申请权限，等待用户授权后再执行。",
                }
            ))
        })
    }
}
