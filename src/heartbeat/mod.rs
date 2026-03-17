use chrono::{DateTime, Utc, Duration};
use serde::Deserialize;
use std::collections::HashMap;

#[derive(Debug, Clone, Deserialize)]
pub struct HeartbeatConfig {
    #[serde(default = "default_enabled")]
    pub enabled: bool,
    
    #[serde(default = "default_interval_minutes")]
    pub interval_minutes: i64,
    
    #[serde(default)]
    pub tasks: Vec<HeartbeatTask>,
}

fn default_enabled() -> bool { true }
fn default_interval_minutes() -> i64 { 30 }

#[derive(Debug, Clone, Deserialize)]
pub struct HeartbeatTask {
    #[serde(rename = "type")]
    pub task_type: String,
    pub description: String,
    #[serde(default = "default_interval_hours")]
    pub interval_hours: i64,
}

fn default_interval_hours() -> i64 { 24 }

impl Default for HeartbeatConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            interval_minutes: 30,
            tasks: vec![
                HeartbeatTask {
                    task_type: "auto_save".to_string(),
                    description: "自动保存会话".to_string(),
                    interval_hours: 1,
                },
                HeartbeatTask {
                    task_type: "memory_cleanup".to_string(),
                    description: "清理过期记忆".to_string(),
                    interval_hours: 24,
                },
            ],
        }
    }
}

pub struct HeartbeatManager {
    config: HeartbeatConfig,
    last_run: HashMap<String, DateTime<Utc>>,
}

impl HeartbeatManager {
    pub fn new(config: HeartbeatConfig) -> Self {
        Self {
            config,
            last_run: HashMap::new(),
        }
    }
    
    pub fn should_run(&self) -> bool {
        if !self.config.enabled {
            return false;
        }
        
        let now = Utc::now();
        let last_global = self.last_run.get("_global").copied().unwrap_or(DateTime::UNIX_EPOCH);
        let elapsed = now - last_global;
        
        elapsed.num_minutes() >= self.config.interval_minutes
    }
    
    pub fn tick(&mut self) -> Vec<HeartbeatAction> {
        if !self.config.enabled {
            return Vec::new();
        }
        
        let mut actions = Vec::new();
        let now = Utc::now();
        
        for task in &self.config.tasks {
            if self.should_run_task(&task.task_type, task.interval_hours) {
                actions.push(HeartbeatAction {
                    task_type: task.task_type.clone(),
                    description: task.description.clone(),
                });
                self.last_run.insert(task.task_type.clone(), now);
            }
        }
        
        self.last_run.insert("_global".to_string(), now);
        actions
    }
    
    fn should_run_task(&self, task_type: &str, interval_hours: i64) -> bool {
        let now = Utc::now();
        let last = self.last_run.get(task_type).copied().unwrap_or(DateTime::UNIX_EPOCH);
        let elapsed = now - last;
        
        elapsed.num_hours() >= interval_hours
    }
    
    pub fn get_next_run(&self) -> Option<DateTime<Utc>> {
        if !self.config.enabled {
            return None;
        }
        
        let last = self.last_run.get("_global").copied().unwrap_or(DateTime::UNIX_EPOCH);
        Some(last + Duration::minutes(self.config.interval_minutes))
    }
}

#[derive(Debug, Clone)]
pub struct HeartbeatAction {
    pub task_type: String,
    pub description: String,
}

impl Default for HeartbeatManager {
    fn default() -> Self {
        Self::new(HeartbeatConfig::default())
    }
}
