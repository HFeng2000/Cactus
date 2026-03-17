mod tools;

pub use tools::{PermissionRequestTool, PermissionGrantTool, PermissionDenyTool, PermissionStatusTool, PermissionCheckTool};

use crate::{CactusError, Result};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::RwLock as StdRwLock;
use chrono::{DateTime, Utc};
use std::fs;

const TEMP_PERMISSION_FILE: &str = ".cactus/temp_permissions.json";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub enum PermissionType {
    FileAccess,
    DirectoryAccess,
    CommandExecution,
    NetworkAccess,
    BrowserAccess,
    SystemConfig,
}

impl std::fmt::Display for PermissionType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PermissionType::FileAccess => write!(f, "文件访问"),
            PermissionType::DirectoryAccess => write!(f, "目录访问"),
            PermissionType::CommandExecution => write!(f, "命令执行"),
            PermissionType::NetworkAccess => write!(f, "网络访问"),
            PermissionType::BrowserAccess => write!(f, "浏览器访问"),
            PermissionType::SystemConfig => write!(f, "系统配置"),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum PermissionLevel {
    Denied,
    Ask,
    Allowed,
    AlwaysAllowed,
}

impl Default for PermissionLevel {
    fn default() -> Self {
        PermissionLevel::Ask
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PermissionRule {
    pub resource: String,
    pub permission_type: PermissionType,
    pub level: PermissionLevel,
    pub created_at: DateTime<Utc>,
    pub granted_count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PermissionRequest {
    pub id: String,
    pub permission_type: PermissionType,
    pub resource: String,
    pub reason: String,
    pub risk_level: RiskLevel,
    pub created_at: DateTime<Utc>,
    pub status: PermissionStatus,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum RiskLevel {
    Low,
    Medium,
    High,
    Critical,
}

impl std::fmt::Display for RiskLevel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RiskLevel::Low => write!(f, "🟢 低风险"),
            RiskLevel::Medium => write!(f, "🟡 中风险"),
            RiskLevel::High => write!(f, "🟠 高风险"),
            RiskLevel::Critical => write!(f, "🔴 高危"),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum PermissionStatus {
    Pending,
    Granted,
    Denied,
    Expired,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PermissionConfig {
    pub always_allowed: Vec<PermissionRule>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TempPermission {
    pub resource: String,
    pub permission_type: PermissionType,
    pub granted_at: DateTime<Utc>,
    pub session_id: String,
}

impl Default for PermissionConfig {
    fn default() -> Self {
        Self {
            always_allowed: Vec::new(),
        }
    }
}

pub struct PermissionManager {
    rules: StdRwLock<HashMap<String, PermissionRule>>,
    pending_requests: StdRwLock<HashMap<String, PermissionRequest>>,
    temp_permissions: StdRwLock<Vec<TempPermission>>,
    config_path: PathBuf,
    temp_file_path: PathBuf,
    sensitive_paths: HashSet<String>,
    sensitive_commands: HashSet<String>,
    session_id: String,
}

impl PermissionManager {
    pub fn new() -> Self {
        let config_path = dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("cactus")
            .join("permissions.json");
        
        let temp_file_path = PathBuf::from(TEMP_PERMISSION_FILE);
        
        let mut sensitive_paths = HashSet::new();
        sensitive_paths.insert("~/.ssh".to_string());
        sensitive_paths.insert("~/.gnupg".to_string());
        sensitive_paths.insert("~/.config".to_string());
        sensitive_paths.insert("~/.aws".to_string());
        sensitive_paths.insert("~/.env".to_string());
        sensitive_paths.insert("/etc".to_string());
        sensitive_paths.insert("/var".to_string());
        sensitive_paths.insert("/root".to_string());
        
        let mut sensitive_commands = HashSet::new();
        sensitive_commands.insert("sudo".to_string());
        sensitive_commands.insert("su".to_string());
        sensitive_commands.insert("chmod".to_string());
        sensitive_commands.insert("chown".to_string());
        sensitive_commands.insert("rm".to_string());
        sensitive_commands.insert("dd".to_string());
        sensitive_commands.insert("mkfs".to_string());
        sensitive_commands.insert("fdisk".to_string());
        sensitive_commands.insert("killall".to_string());
        sensitive_commands.insert("pkill".to_string());
        
        let session_id = uuid::Uuid::new_v4().to_string();
        
        let manager = PermissionManager {
            rules: StdRwLock::new(HashMap::new()),
            pending_requests: StdRwLock::new(HashMap::new()),
            temp_permissions: StdRwLock::new(Vec::new()),
            config_path,
            temp_file_path,
            sensitive_paths,
            sensitive_commands,
            session_id,
        };
        
        if let Ok(rules) = manager.load_permanent_rules_sync() {
            let mut rules_map = manager.rules.write().unwrap();
            for rule in rules {
                let key = format!("{:?}:{}", rule.permission_type, rule.resource);
                rules_map.insert(key, rule);
            }
        }
        
        if let Ok(temp) = manager.load_temp_permissions_sync() {
            let mut temp_perms = manager.temp_permissions.write().unwrap();
            *temp_perms = temp;
        }
        
        manager
    }
    
    fn get_config_dir(&self) -> PathBuf {
        self.config_path.parent()
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| PathBuf::from(".cactus"))
    }
    
    fn load_permanent_rules_sync(&self) -> Result<Vec<PermissionRule>> {
        if !self.config_path.exists() {
            return Ok(Vec::new());
        }
        
        let content = fs::read_to_string(&self.config_path)
            .map_err(|e| CactusError::Tool(format!("读取权限配置失败: {}", e)))?;
        
        let config: PermissionConfig = serde_json::from_str(&content)
            .unwrap_or_else(|_| PermissionConfig::default());
        
        Ok(config.always_allowed)
    }
    
    fn save_permanent_rules_sync(&self, rules: &[PermissionRule]) -> Result<()> {
        let config_dir = self.get_config_dir();
        if !config_dir.exists() {
            fs::create_dir_all(&config_dir)
                .map_err(|e| CactusError::Tool(format!("创建配置目录失败: {}", e)))?;
        }
        
        let config = PermissionConfig {
            always_allowed: rules.to_vec(),
        };
        
        let content = serde_json::to_string_pretty(&config)
            .map_err(|e| CactusError::Tool(format!("序列化权限配置失败: {}", e)))?;
        
        fs::write(&self.config_path, content)
            .map_err(|e| CactusError::Tool(format!("保存权限配置失败: {}", e)))?;
        
        eprintln!("💾 [权限] 永久授权已保存到: {:?}", self.config_path);
        Ok(())
    }
    
    fn load_temp_permissions_sync(&self) -> Result<Vec<TempPermission>> {
        if !self.temp_file_path.exists() {
            return Ok(Vec::new());
        }
        
        let content = fs::read_to_string(&self.temp_file_path)
            .map_err(|e| CactusError::Tool(format!("读取临时权限失败: {}", e)))?;
        
        let perms: Vec<TempPermission> = serde_json::from_str(&content)
            .unwrap_or_else(|_| Vec::new());
        
        let now = Utc::now();
        let session_id = self.session_id.clone();
        let valid_perms: Vec<TempPermission> = perms.into_iter()
            .filter(|p| {
                let age = now - p.granted_at;
                age.num_hours() < 24 && p.session_id == session_id
            })
            .collect();
        
        Ok(valid_perms)
    }
    
    fn save_temp_permissions_sync(&self) -> Result<()> {
        let parent = self.temp_file_path.parent()
            .ok_or_else(|| CactusError::Tool("无效的临时文件路径".to_string()))?;
        
        if !parent.exists() {
            fs::create_dir_all(parent)
                .map_err(|e| CactusError::Tool(format!("创建临时目录失败: {}", e)))?;
        }
        
        let temp_perms = self.temp_permissions.read()
            .map_err(|e| CactusError::Tool(format!("获取临时权限锁失败: {}", e)))?;
        
        let content = serde_json::to_string_pretty(&*temp_perms)
            .map_err(|e| CactusError::Tool(format!("序列化临时权限失败: {}", e)))?;
        
        fs::write(&self.temp_file_path, content)
            .map_err(|e| CactusError::Tool(format!("保存临时权限失败: {}", e)))?;
        
        Ok(())
    }
    
    pub fn is_sensitive_path(&self, path: &str) -> bool {
        let expanded = shellexpand::tilde(path).to_string();
        
        for sensitive in &self.sensitive_paths {
            let sensitive_expanded = shellexpand::tilde(sensitive).to_string();
            if expanded.starts_with(&sensitive_expanded) || expanded == sensitive_expanded {
                return true;
            }
        }
        
        if let Some(home) = dirs::home_dir() {
            let home_str = home.to_string_lossy();
            if expanded.starts_with(&*home_str) {
                return true;
            }
        }
        
        false
    }
    
    pub fn is_sensitive_command(&self, command: &str) -> bool {
        let cmd_lower = command.to_lowercase();
        let cmd_name = cmd_lower.split_whitespace().next().unwrap_or("");
        
        self.sensitive_commands.contains(cmd_name) ||
        cmd_name.contains("sudo") ||
        cmd_name.contains("su")
    }
    
    pub fn assess_risk(&self, permission_type: &PermissionType, resource: &str) -> RiskLevel {
        match permission_type {
            PermissionType::FileAccess | PermissionType::DirectoryAccess => {
                if resource.contains(".ssh") || 
                   resource.contains(".gnupg") ||
                   resource.contains(".aws") ||
                   resource.contains("password") ||
                   resource.contains("secret") ||
                   resource.contains("key") {
                    RiskLevel::Critical
                } else if resource.starts_with("/etc") ||
                          resource.starts_with("/root") ||
                          resource.starts_with("~/.config") {
                    RiskLevel::High
                } else if resource.starts_with("~") {
                    RiskLevel::Medium
                } else {
                    RiskLevel::Low
                }
            }
            PermissionType::CommandExecution => {
                let cmd_lower = resource.to_lowercase();
                if cmd_lower.contains("sudo") || 
                   cmd_lower.contains("rm -rf") ||
                   cmd_lower.contains("dd") ||
                   cmd_lower.contains("mkfs") {
                    RiskLevel::Critical
                } else if cmd_lower.contains("chmod") ||
                          cmd_lower.contains("chown") ||
                          cmd_lower.contains("kill") {
                    RiskLevel::High
                } else if cmd_lower.contains("curl") ||
                          cmd_lower.contains("wget") {
                    RiskLevel::Medium
                } else {
                    RiskLevel::Low
                }
            }
            PermissionType::NetworkAccess => RiskLevel::Medium,
            PermissionType::BrowserAccess => RiskLevel::Medium,
            PermissionType::SystemConfig => RiskLevel::High,
        }
    }
    
    pub fn check_permission(&self, permission_type: &PermissionType, resource: &str) -> Result<PermissionLevel> {
        {
            let rules = self.rules.read()
                .map_err(|e| CactusError::Tool(format!("获取权限锁失败: {}", e)))?;
            
            let key = format!("{:?}:{}", permission_type, resource);
            
            if let Some(rule) = rules.get(&key) {
                if rule.level == PermissionLevel::AlwaysAllowed {
                    return Ok(PermissionLevel::AlwaysAllowed);
                }
            }
            
            for (rule_key, rule) in rules.iter() {
                if rule_key.starts_with(&format!("{:?}:", permission_type)) {
                    let pattern = rule_key.split(':').nth(1).unwrap_or("");
                    if Self::match_pattern(resource, pattern) {
                        if rule.level == PermissionLevel::AlwaysAllowed {
                            return Ok(PermissionLevel::AlwaysAllowed);
                        }
                    }
                }
            }
        }
        
        {
            let temp_perms = self.temp_permissions.read()
                .map_err(|e| CactusError::Tool(format!("获取临时权限锁失败: {}", e)))?;
            
            for temp in temp_perms.iter() {
                if temp.permission_type == *permission_type && temp.resource == resource {
                    return Ok(PermissionLevel::Allowed);
                }
            }
        }
        
        Ok(PermissionLevel::Ask)
    }
    
    fn match_pattern(text: &str, pattern: &str) -> bool {
        if pattern.ends_with('*') {
            let prefix = &pattern[..pattern.len()-1];
            text.starts_with(prefix)
        } else if pattern.starts_with('*') {
            let suffix = &pattern[1..];
            text.ends_with(suffix)
        } else {
            text == pattern
        }
    }
    
    pub fn create_request(
        &self,
        permission_type: PermissionType,
        resource: String,
        reason: String,
    ) -> Result<PermissionRequest> {
        let risk_level = self.assess_risk(&permission_type, &resource);
        
        let request = PermissionRequest {
            id: uuid::Uuid::new_v4().to_string(),
            permission_type,
            resource,
            reason,
            risk_level,
            created_at: Utc::now(),
            status: PermissionStatus::Pending,
        };
        
        let mut pending = self.pending_requests.write()
            .map_err(|e| CactusError::Tool(format!("获取待处理锁失败: {}", e)))?;
        pending.insert(request.id.clone(), request.clone());
        
        Ok(request)
    }
    
    pub fn grant_permission(&self, request_id: &str, always_allow: bool) -> Result<PermissionRequest> {
        let mut pending = self.pending_requests.write()
            .map_err(|e| CactusError::Tool(format!("获取待处理锁失败: {}", e)))?;
        
        if let Some(mut request) = pending.remove(request_id) {
            request.status = PermissionStatus::Granted;
            
            if always_allow {
                let rule = PermissionRule {
                    resource: request.resource.clone(),
                    permission_type: request.permission_type.clone(),
                    level: PermissionLevel::AlwaysAllowed,
                    created_at: Utc::now(),
                    granted_count: 1,
                };
                
                {
                    let mut rules = self.rules.write()
                        .map_err(|e| CactusError::Tool(format!("获取规则锁失败: {}", e)))?;
                    let key = format!("{:?}:{}", request.permission_type, request.resource);
                    rules.insert(key, rule.clone());
                }
                
                let rules = self.rules.read()
                    .map_err(|e| CactusError::Tool(format!("获取规则锁失败: {}", e)))?;
                let permanent_rules: Vec<PermissionRule> = rules.values()
                    .filter(|r| r.level == PermissionLevel::AlwaysAllowed)
                    .cloned()
                    .collect();
                drop(rules);
                
                self.save_permanent_rules_sync(&permanent_rules)?;
            } else {
                let temp_perm = TempPermission {
                    resource: request.resource.clone(),
                    permission_type: request.permission_type.clone(),
                    granted_at: Utc::now(),
                    session_id: self.session_id.clone(),
                };
                
                {
                    let mut temp_perms = self.temp_permissions.write()
                        .map_err(|e| CactusError::Tool(format!("获取临时权限锁失败: {}", e)))?;
                    temp_perms.push(temp_perm);
                }
                
                self.save_temp_permissions_sync()?;
            }
            
            return Ok(request);
        }
        
        Err(CactusError::Tool(format!("找不到权限请求: {}", request_id)))
    }
    
    pub fn deny_permission(&self, request_id: &str) -> Result<()> {
        let mut pending = self.pending_requests.write()
            .map_err(|e| CactusError::Tool(format!("获取待处理锁失败: {}", e)))?;
        
        if let Some(mut request) = pending.remove(request_id) {
            request.status = PermissionStatus::Denied;
        }
        
        Ok(())
    }
    
    pub fn get_pending_requests(&self) -> Vec<PermissionRequest> {
        let pending = self.pending_requests.read().unwrap();
        pending.values().cloned().collect()
    }
    
    pub fn get_request(&self, request_id: &str) -> Option<PermissionRequest> {
        let pending = self.pending_requests.read().unwrap();
        pending.get(request_id).cloned()
    }
    
    pub fn list_permanent_permissions(&self) -> Vec<PermissionRule> {
        let rules = self.rules.read().unwrap();
        rules.values()
            .filter(|r| r.level == PermissionLevel::AlwaysAllowed)
            .cloned()
            .collect()
    }
    
    pub fn list_temp_permissions(&self) -> Vec<TempPermission> {
        let temp_perms = self.temp_permissions.read().unwrap();
        temp_perms.clone()
    }
    
    pub fn has_temp_permission(&self, permission_type: &PermissionType, resource: &str) -> bool {
        let temp_perms = self.temp_permissions.read().unwrap();
        temp_perms.iter().any(|p| {
            p.permission_type == *permission_type && p.resource == resource
        })
    }
    
    pub fn clear_temp_permissions(&self) -> Result<()> {
        {
            let mut temp_perms = self.temp_permissions.write()
                .map_err(|e| CactusError::Tool(format!("获取临时权限锁失败: {}", e)))?;
            temp_perms.clear();
        }
        self.save_temp_permissions_sync()
    }
}

impl Default for PermissionManager {
    fn default() -> Self {
        Self::new()
    }
}

pub fn format_permission_request(request: &PermissionRequest) -> String {
    let risk_icon = match request.risk_level {
        RiskLevel::Low => "🟢",
        RiskLevel::Medium => "🟡",
        RiskLevel::High => "🟠",
        RiskLevel::Critical => "🔴",
    };
    
    format!(
        "🔐 权限申请请求\n\n\
        📋 请求ID: {}\n\
        📁 资源: {}\n\
        📝 类型: {}\n\
        ⚠️ 风险等级: {} {}\n\
        💬 原因: {}\n\
        🕐 时间: {}\n\n\
        💡 请使用以下命令授权或拒绝:\n\
        - 临时授权: permission_grant(request_id=\"{}\")\n\
        - 永久授权: permission_grant(request_id=\"{}\", always_allow=true)\n\
        - 拒绝: permission_deny(request_id=\"{}\")\n\n\
        ⏳ AI将等待您的授权后继续执行...",
        request.id,
        request.resource,
        request.permission_type,
        risk_icon, request.risk_level,
        request.reason,
        request.created_at.format("%Y-%m-%d %H:%M:%S"),
        request.id,
        request.id,
        request.id
    )
}
