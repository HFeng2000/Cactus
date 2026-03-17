use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::fs;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolExperience {
    pub tool_name: String,
    pub task_type: String,
    pub success: bool,
    pub parameters: HashMap<String, String>,
    pub result_summary: String,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ToolMemory {
    experiences: Vec<ToolExperience>,
    tool_stats: HashMap<String, ToolStats>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ToolStats {
    pub total_uses: u32,
    pub successes: u32,
    pub avg_response_length: f64,
}

impl ToolMemory {
    pub fn new() -> crate::Result<Self> {
        let path = Self::get_memory_path();
        if path.exists() {
            let content = fs::read_to_string(&path).unwrap_or_default();
            if !content.is_empty() {
                if let Ok(memory) = serde_json::from_str(&content) {
                    return Ok(memory);
                }
            }
        }
        Ok(Self::default())
    }
    
    fn get_memory_path() -> PathBuf {
        if let Ok(cwd) = std::env::current_dir() {
            let local_path = cwd.join(".cactus/tool_memory.json");
            if fs::create_dir_all(local_path.parent().unwrap()).is_ok() {
                return local_path;
            }
        }
        PathBuf::from(shellexpand::tilde("~/.cactus/tool_memory.json").as_ref())
    }
    
    pub fn record(&mut self, experience: ToolExperience) -> crate::Result<()> {
        let stats = self.tool_stats.entry(experience.tool_name.clone()).or_default();
        stats.total_uses += 1;
        if experience.success {
            stats.successes += 1;
        }
        stats.avg_response_length = (stats.avg_response_length * (stats.total_uses - 1) as f64 
            + experience.result_summary.len() as f64) / stats.total_uses as f64;
        
        self.experiences.push(experience);
        self.save()?;
        Ok(())
    }
    
    pub fn get_best_tool(&self, task_type: &str) -> Option<&str> {
        let mut best: Option<(&str, f64)> = None;
        
        for (tool_name, stats) in &self.tool_stats {
            let success_rate = if stats.total_uses > 0 {
                stats.successes as f64 / stats.total_uses as f64
            } else {
                0.0
            };
            
            let relevant = self.experiences.iter()
                .filter(|e| e.tool_name == *tool_name && e.task_type.contains(task_type))
                .count();
            
            let score = success_rate * 0.7 + (relevant as f64 / 10.0).min(1.0) * 0.3;
            
            if best.map_or(true, |(_, s)| score > s) {
                best = Some((tool_name, score));
            }
        }
        
        best.map(|(name, _)| name)
    }
    
    pub fn get_recommendations(&self, task: &str) -> String {
        let mut recs = Vec::new();
        
        recs.push("## 工具选择建议".to_string());
        recs.push("".to_string());
        
        if task.contains("网页") || task.contains("网站") || task.contains("http") {
            recs.push("**网页相关任务**:".to_string());
            recs.push("- web_fetch: 获取网页内容（推荐）".to_string());
            recs.push("- web_search: 搜索相关信息".to_string());
            recs.push("- web_api: 调用API接口".to_string());
        }
        
        if task.contains("搜索") || task.contains("查找") {
            recs.push("**搜索任务**:".to_string());
            recs.push("- web_search: 使用搜索引擎".to_string());
        }
        
        if task.contains("文件") {
            recs.push("**文件操作**:".to_string());
            recs.push("- file_read: 读取文件".to_string());
            recs.push("- file_write: 写入文件".to_string());
        }
        
        if !self.tool_stats.is_empty() {
            recs.push("".to_string());
            recs.push("**历史成功率**:".to_string());
            for (tool, stats) in &self.tool_stats {
                let rate = if stats.total_uses > 0 {
                    stats.successes as f64 / stats.total_uses as f64 * 100.0
                } else {
                    0.0
                };
                recs.push(format!("- {}: {:.0}% ({}次)", tool, rate, stats.total_uses));
            }
        }
        
        recs.join("\n")
    }
    
    fn save(&self) -> crate::Result<()> {
        let path = Self::get_memory_path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let content = serde_json::to_string_pretty(self)?;
        fs::write(&path, content)?;
        Ok(())
    }
    
    pub fn generate_guidance(&self, task: &str) -> String {
        let mut guidance = String::new();
        
        guidance.push_str("## 智能工具选择指南\n\n");
        
        if task.contains("网页") || task.contains("网站") || task.contains("http") || task.contains("访问") {
            guidance.push_str("**检测到网页相关任务，推荐工具：**\n");
            guidance.push_str("1. `web_fetch` - 直接获取网页内容，支持提取文本/链接/图片\n");
            guidance.push_str("   - 示例: web_fetch(url=\"...\", extract=\"text\")\n");
            guidance.push_str("2. `web_search` - 如果需要搜索相关信息\n");
            guidance.push_str("3. `web_api` - 如果需要调用API\n\n");
            guidance.push_str("⚠️ 不要使用 shell_exec curl，web_fetch 更高效！\n\n");
        }
        
        if task.contains("搜索") || task.contains("查找") || task.contains("找") {
            guidance.push_str("**检测到搜索任务，推荐工具：**\n");
            guidance.push_str("1. `web_search` - 使用搜索引擎搜索\n");
            guidance.push_str("   - 示例: web_search(query=\"...\", engine=\"bing\")\n\n");
        }
        
        if let Some(best_tool) = self.get_best_tool(task) {
            guidance.push_str(&format!("**根据历史经验，推荐使用: {}**\n\n", best_tool));
        }
        
        guidance.push_str("**重要提醒：**\n");
        guidance.push_str("- 一次只调用一个工具，分析结果后再决定下一步\n");
        guidance.push_str("- 如果工具返回有用信息，立即总结给用户\n");
        guidance.push_str("- 不要重复调用相同参数的工具\n");
        
        guidance
    }
}
