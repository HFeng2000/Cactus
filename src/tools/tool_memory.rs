use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::fs;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolStats {
    pub total_uses: u32,
    pub successes: u32,
    pub avg_response_length: f64,
}

impl Default for ToolStats {
    fn default() -> Self {
        Self {
            total_uses: 0,
            successes: 0,
            avg_response_length: 0.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolExperience {
    pub tool_name: String,
    pub task_type: String,
    pub success: bool,
    pub response_length: usize,
    pub timestamp: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolMemory {
    pub tool_stats: HashMap<String, ToolStats>,
    pub experiences: Vec<ToolExperience>,
}

impl ToolMemory {
    pub fn load() -> crate::Result<Self> {
        let path = Self::get_memory_path();
        if path.exists() {
            let content = fs::read_to_string(&path)?;
            let memory: ToolMemory = serde_json::from_str(&content).unwrap_or_default();
            Ok(memory)
        } else {
            Ok(ToolMemory::default())
        }
    }
    
    pub fn record(&mut self, tool: &str, task: &str, success: bool, len: usize) {
        let stats = self.tool_stats.entry(tool.to_string()).or_default();
        stats.total_uses += 1;
        if success { stats.successes += 1; }
        stats.avg_response_length = (stats.avg_response_length * (stats.total_uses - 1) as f64 + len as f64) / stats.total_uses as f64;
        
        self.experiences.push(ToolExperience {
            tool_name: tool.to_string(),
            task_type: task.to_string(),
            success,
            response_length: len,
            timestamp: Utc::now(),
        });
        
        if self.experiences.len() > 100 {
            self.experiences.drain(0..self.experiences.len() - 100);
        }
        
        let _ = self.save();
    }
    
    pub fn get_best_tool(&self, _task: &str) -> Option<String> {
        let mut best: Option<(String, f64)> = None;
        
        for (tool_name, stats) in &self.tool_stats {
            if stats.total_uses == 0 {
                continue;
            }
            let success_rate = stats.successes as f64 / stats.total_uses as f64;
            
            if best.is_none() || success_rate > best.as_ref().unwrap().1 {
                best = Some((tool_name.clone(), success_rate));
            }
        }
        
        best.map(|(name, _)| name)
    }
    
    pub fn generate_guidance(&self, task: &str) -> String {
        let mut g = String::new();
        g.push_str("## 智能工具选择\n\n");
        
        if task.contains("网页") || task.contains("网站") || task.contains("http") {
            g.push_str("**网页任务推荐:**\n");
            g.push_str("1. web_fetch(url, extract=\"text\") - 获取文本\n");
            g.push_str("2. web_fetch(url, extract=\"links\") - 获取链接\n");
            g.push_str("3. web_fetch(url, extract=\"all\") - 完整信息\n\n");
        }
        
        if task.contains("搜索") {
            g.push_str("**搜索任务推荐:**\n");
            g.push_str("1. web_search(query, engine=\"bing\")\n\n");
        }
        
        if !self.tool_stats.is_empty() {
            g.push_str("**历史成功率:**\n");
            for (tool, stats) in &self.tool_stats {
                let rate = stats.successes as f64 / stats.total_uses as f64 * 100.0;
                g.push_str(&format!("- {}: {:.0}%\n", tool, rate));
            }
        }
        
        g
    }
    
    fn save(&self) -> crate::Result<()> {
        let path = Self::get_memory_path();
        if let Some(p) = path.parent() { fs::create_dir_all(p)?; }
        fs::write(&path, serde_json::to_string_pretty(self)?)?;
        Ok(())
    }
    
    fn get_memory_path() -> PathBuf {
        let cwd = std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from("."));
        cwd.join(".cactus/tool_memory.json")
    }
}

impl Default for ToolMemory {
    fn default() -> Self {
        Self {
            tool_stats: HashMap::new(),
            experiences: Vec::new(),
        }
    }
}
