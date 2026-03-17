use crate::{CactusError, Result, ToolDefinition, FunctionDefinition};
use serde_json::json;
use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use super::web_tools::{WebApiTool, WebScrapeTool};
use super::web_search_v2::{WebSearchV2Tool, WebFetchV2Tool};
use super::browser_use_tools::{BrowserUseFetchTool, BrowserUseSnapshotTool, BrowserUseActTool, BrowserUseCloseTool};
use super::agent_browser::AgentBrowserTool;
use super::human_collab_browser::{
    HumanCollabConnectTool, HumanCollabActTool, HumanCollabPauseTool, 
    HumanCollabResumeTool, HumanCollabWaitTool, HumanCollabSnapshotTool
};
use crate::permission::{
    PermissionRequestTool, PermissionGrantTool, PermissionDenyTool, 
    PermissionStatusTool, PermissionCheckTool
};

pub struct ToolRegistry {
    tools: HashMap<String, ToolInfo>,
}

struct ToolInfo {
    definition: ToolDefinition,
    handler: Box<dyn ToolHandler + Send + Sync>,
}

pub trait ToolHandler: Send + Sync {
    fn definition(&self) -> ToolDefinition;
    fn execute(&self, args: serde_json::Value, sandbox: &Sandbox) -> Pin<Box<dyn Future<Output = Result<String>> + Send>>;
}

#[derive(Clone)]
pub struct Sandbox {
    pub enabled: bool,
    pub read_only: bool,
    pub allowed_paths: Vec<std::path::PathBuf>,
    pub allowed_commands: Vec<String>,
}

impl Sandbox {
    pub fn new(
        enabled: bool,
        read_only: bool,
        allowed_paths: Vec<String>,
        allowed_commands: Vec<String>,
    ) -> Self {
        let current_dir = std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from("."));
        
        Self {
            enabled,
            read_only,
            allowed_paths: allowed_paths.iter()
                .map(|p| {
                    let expanded = std::path::PathBuf::from(shellexpand::tilde(p).as_ref());
                    if expanded.is_relative() {
                        current_dir.join(expanded)
                    } else {
                        expanded
                    }
                })
                .collect(),
            allowed_commands,
        }
    }
    
    pub fn check_path(&self, path: &std::path::Path, write: bool) -> Result<()> {
        if !self.enabled { return Ok(()); }
        
        // 检查路径长度，防止过长路径攻击
        let path_str = path.to_string_lossy();
        if path_str.len() > 4096 {
            return Err(CactusError::ToolForbidden("路径过长".into()));
        }
        
        // 检查路径遍历攻击
        if path_str.contains("../") || path_str.contains("..\\") {
            return Err(CactusError::ToolForbidden("路径包含遍历符号".into()));
        }
        
        if write && !path.exists() {
            if let Some(parent) = path.parent() {
                if !parent.exists() {
                    return Err(CactusError::ToolForbidden(format!("父路径不存在: {:?}", parent)));
                }
                let canonical = parent.canonicalize()
                    .map_err(|_| CactusError::ToolForbidden(format!("无法解析父路径: {:?}", parent)))?;
                
                // 检查父路径是否在允许列表中
                let allowed = self.allowed_paths.iter().any(|p| canonical.starts_with(p));
                
                if !allowed {
                    return Err(CactusError::ToolForbidden(format!("父路径 {:?} 不在允许列表中", parent)));
                }
            }
            return Ok(());
        }
        
        if !path.exists() {
            return Err(CactusError::ToolForbidden(format!("路径不存在: {:?}", path)));
        }
        
        let canonical = path.canonicalize()
            .map_err(|_| CactusError::ToolForbidden(format!("无法解析路径: {:?}", path)))?;
        
        // 检查路径是否在允许列表中
        let allowed = self.allowed_paths.iter().any(|p| canonical.starts_with(p));
        
        if !allowed {
            return Err(CactusError::ToolForbidden(format!("路径 {:?} 不在允许列表中", path)));
        }
        
        if write && self.read_only {
            return Err(CactusError::ToolForbidden("沙箱处于只读模式".into()));
        }
        
        Ok(())
    }
    
    pub fn check_command(&self, cmd: &str) -> Result<()> {
        if !self.enabled { return Ok(()); }
        
        let name = cmd.split_whitespace().next().unwrap_or("");
        
        if !self.allowed_commands.iter().any(|c| c == name || c == "*") {
            return Err(CactusError::ToolForbidden(format!("命令 '{}' 不在允许列表中", name)));
        }
        
        Ok(())
    }
}

impl ToolRegistry {
    pub fn new() -> Self {
        let mut registry = Self { tools: HashMap::new() };
        registry.register_builtin_tools();
        registry.register_web_tools();
        registry
    }
    
    fn register_builtin_tools(&mut self) {
        self.register(FileReadTool);
        self.register(FileWriteTool);
        self.register(ShellTool);
        self.register(ScriptTool);
    }
    
    fn register_web_tools(&mut self) {
        // 只保留Agent Browser工具
        self.register(AgentBrowserTool);
        // 权限管理工具
        self.register(PermissionRequestTool);
        self.register(PermissionGrantTool);
        self.register(PermissionDenyTool);
        self.register(PermissionStatusTool);
        self.register(PermissionCheckTool);
    }
    
    fn register<H: ToolHandler + Send + Sync + 'static>(&mut self, handler: H) {
        let definition = handler.definition();
        self.tools.insert(definition.function.name.clone(), ToolInfo {
            definition,
            handler: Box::new(handler),
        });
    }
    
    pub fn get_definitions(&self) -> Vec<ToolDefinition> {
        self.tools.values().map(|t| t.definition.clone()).collect()
    }
    
    pub fn get_handler(&self, name: &str) -> Option<&Box<dyn ToolHandler + Send + Sync>> {
        self.tools.get(name).map(|t| &t.handler)
    }
    
    pub fn unregister(&mut self, name: &str) -> bool {
        self.tools.remove(name).is_some()
    }
}

struct FileReadTool;

impl ToolHandler for FileReadTool {
    fn definition(&self) -> ToolDefinition {
        ToolDefinition {
            tool_type: "function".to_string(),
            function: FunctionDefinition {
                name: "file_read".to_string(),
                description: "【文件操作】读取指定路径的文件内容。注意：此工具只能读取文件内容，不能列出目录！如果要列出目录内容，必须使用 shell_exec 执行 ls 命令。".to_string(),
                parameters: json!({
                    "type": "object",
                    "properties": {
                        "path": { "type": "string", "description": "文件路径（支持~展开）" }
                    },
                    "required": ["path"]
                }),
            },
        }
    }
    
    fn execute(&self, args: serde_json::Value, sandbox: &Sandbox) -> Pin<Box<dyn Future<Output = Result<String>> + Send>> {
        let sandbox = sandbox.clone();
        Box::pin(async move {
            let path = args["path"].as_str().ok_or_else(|| CactusError::Tool("缺少path参数".into()))?;
            let path = std::path::PathBuf::from(shellexpand::tilde(path).as_ref());
            
            sandbox.check_path(&path, false)?;
            
            tokio::fs::read_to_string(&path).await
                .map_err(|e| CactusError::Tool(format!("读取失败: {}", e)))
        })
    }
}

struct FileWriteTool;

impl ToolHandler for FileWriteTool {
    fn definition(&self) -> ToolDefinition {
        ToolDefinition {
            tool_type: "function".to_string(),
            function: FunctionDefinition {
                name: "file_write".to_string(),
                description: "写入文件内容".to_string(),
                parameters: json!({
                    "type": "object",
                    "properties": {
                        "path": { "type": "string", "description": "文件路径" },
                        "content": { "type": "string", "description": "要写入的内容" }
                    },
                    "required": ["path", "content"]
                }),
            },
        }
    }
    
    fn execute(&self, args: serde_json::Value, sandbox: &Sandbox) -> Pin<Box<dyn Future<Output = Result<String>> + Send>> {
        let sandbox = sandbox.clone();
        Box::pin(async move {
            let path = args["path"].as_str().ok_or_else(|| CactusError::Tool("缺少path参数".into()))?;
            let content = args["content"].as_str().ok_or_else(|| CactusError::Tool("缺少content参数".into()))?;
            let path = std::path::PathBuf::from(shellexpand::tilde(path).as_ref());
            
            sandbox.check_path(&path, true)?;
            
            tokio::fs::write(&path, content).await
                .map_err(|e| CactusError::Tool(format!("写入失败: {}", e)))?;
            
            Ok(format!("成功写入: {:?}", path))
        })
    }
}

struct ShellTool;

impl ToolHandler for ShellTool {
    fn definition(&self) -> ToolDefinition {
        ToolDefinition {
            tool_type: "function".to_string(),
            function: FunctionDefinition {
                name: "shell_exec".to_string(),
                description: "【系统命令】执行shell命令。这是列出目录内容的首选工具！例如：列出桌面文件用 shell_exec(command=\"ls ~/Desktop\")，列出当前目录用 shell_exec(command=\"ls\")。".to_string(),
                parameters: json!({
                    "type": "object",
                    "properties": {
                        "command": { "type": "string", "description": "要执行的命令，如 'ls ~/Desktop' 列出桌面文件" }
                    },
                    "required": ["command"]
                }),
            },
        }
    }
    
    fn execute(&self, args: serde_json::Value, sandbox: &Sandbox) -> Pin<Box<dyn Future<Output = Result<String>> + Send>> {
        let sandbox = sandbox.clone();
        Box::pin(async move {
            let command = args["command"].as_str().ok_or_else(|| CactusError::Tool("缺少command参数".into()))?;
            
            sandbox.check_command(command)?;
            
            let output = tokio::process::Command::new("sh")
                .arg("-c")
                .arg(command)
                .output()
                .await
                .map_err(|e| CactusError::Tool(format!("执行失败: {}", e)))?;
            
            let stdout = String::from_utf8_lossy(&output.stdout);
            let stderr = String::from_utf8_lossy(&output.stderr);
            
            if output.status.success() {
                Ok(stdout.to_string())
            } else {
                Ok(format!("错误: {}", stderr))
            }
        })
    }
}

struct ScriptTool;

impl ToolHandler for ScriptTool {
    fn definition(&self) -> ToolDefinition {
        ToolDefinition {
            tool_type: "function".to_string(),
            function: FunctionDefinition {
                name: "script_exec".to_string(),
                description: "【脚本执行】编写、保存和执行脚本文件，支持多种编程语言".to_string(),
                parameters: json!({
                    "type": "object",
                    "properties": {
                        "language": { "type": "string", "description": "脚本语言，如 python、bash、rust 等" },
                        "code": { "type": "string", "description": "脚本代码内容" },
                        "filename": { "type": "string", "description": "保存的文件名" },
                        "execute": { "type": "boolean", "description": "是否执行脚本", "default": true }
                    },
                    "required": ["language", "code", "filename"]
                }),
            },
        }
    }
    
    fn execute(&self, args: serde_json::Value, sandbox: &Sandbox) -> Pin<Box<dyn Future<Output = Result<String>> + Send>> {
        let sandbox = sandbox.clone();
        Box::pin(async move {
            let language = args["language"].as_str().ok_or_else(|| CactusError::Tool("缺少language参数".into()))?;
            let code = args["code"].as_str().ok_or_else(|| CactusError::Tool("缺少code参数".into()))?;
            let filename = args["filename"].as_str().ok_or_else(|| CactusError::Tool("缺少filename参数".into()))?;
            let execute = args.get("execute").and_then(|v| v.as_bool()).unwrap_or(true);
            
            // 构建文件路径
            let filepath = std::path::PathBuf::from(filename);
            
            // 检查路径是否在允许列表中
            sandbox.check_path(&filepath, true)?;
            
            // 保存脚本文件
            tokio::fs::write(&filepath, code).await
                .map_err(|e| CactusError::Tool(format!("保存脚本失败: {}", e)))?;
            
            let mut result = format!("✅ 脚本已保存到: {:?}\n", filepath);
            
            if execute {
                // 根据语言选择执行命令
                let executor: &str;
                let mut args: Vec<String>;
                
                match language.to_lowercase().as_str() {
                    "python" | "py" => {
                        executor = "python3";
                        args = vec![filename.to_string()];
                    },
                    "bash" | "sh" => {
                        executor = "bash";
                        args = vec![filename.to_string()];
                    },
                    "rust" => {
                        executor = "rustc";
                        let output_filename = format!("{}.out", filename.rsplit('.').next().unwrap_or(filename));
                        args = vec![filename.to_string(), "-o".to_string(), output_filename];
                    },
                    "javascript" | "js" => {
                        executor = "node";
                        args = vec![filename.to_string()];
                    },
                    "typescript" | "ts" => {
                        executor = "ts-node";
                        args = vec![filename.to_string()];
                    },
                    "ruby" | "rb" => {
                        executor = "ruby";
                        args = vec![filename.to_string()];
                    },
                    "perl" => {
                        executor = "perl";
                        args = vec![filename.to_string()];
                    },
                    "php" => {
                        executor = "php";
                        args = vec![filename.to_string()];
                    },
                    _ => return Err(CactusError::Tool(format!("不支持的语言: {}", language))),
                };
                
                // 检查命令是否在允许列表中
                sandbox.check_command(executor)?;
                
                // 执行脚本
                let output = tokio::process::Command::new(executor)
                    .args(&args)
                    .output()
                    .await
                    .map_err(|e| CactusError::Tool(format!("执行脚本失败: {}", e)))?;
                
                let stdout = String::from_utf8_lossy(&output.stdout);
                let stderr = String::from_utf8_lossy(&output.stderr);
                
                result.push_str(&format!("\n📊 执行结果:\n"));
                if output.status.success() {
                    result.push_str(&format!("✅ 执行成功:\n{}", stdout));
                } else {
                    result.push_str(&format!("❌ 执行失败:\n{}", stderr));
                }
            }
            
            Ok(result)
        })
    }
}
