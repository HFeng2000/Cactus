use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::fs;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MemoryType {
    Working,    // 工作记忆 - 当前会话
    Daily,      // 日常记忆 - 按日期存储
    LongTerm,   // 长期记忆 - 重要信息
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Memory {
    pub id: String,
    pub memory_type: MemoryType,
    pub content: String,
    pub importance: f32,
    pub created_at: DateTime<Utc>,
    pub last_accessed: DateTime<Utc>,
    pub access_count: u32,
    pub tags: Vec<String>,
}

impl Memory {
    pub fn new(content: String, memory_type: MemoryType, importance: f32) -> Self {
        Self {
            id: uuid::Uuid::new_v4().to_string(),
            memory_type,
            content,
            importance,
            created_at: Utc::now(),
            last_accessed: Utc::now(),
            access_count: 0,
            tags: Vec::new(),
        }
    }
    
    pub fn access(&mut self) {
        self.last_accessed = Utc::now();
        self.access_count += 1;
    }
    
    pub fn with_tags(mut self, tags: Vec<String>) -> Self {
        self.tags = tags;
        self
    }
}

pub struct MemorySystem {
    working: Vec<Memory>,
    daily: Vec<Memory>,
    long_term: Vec<Memory>,
    base_path: PathBuf,
    max_working: usize,
    max_daily: usize,
    max_long_term: usize,
}

impl MemorySystem {
    pub fn new() -> crate::Result<Self> {
        let base_path = Self::get_memory_path()?;
        fs::create_dir_all(&base_path)?;
        
        let mut system = Self {
            working: Vec::new(),
            daily: Vec::new(),
            long_term: Vec::new(),
            base_path,
            max_working: 100,
            max_daily: 1000,
            max_long_term: 500,
        };
        
        system.load_daily()?;
        system.load_long_term()?;
        
        Ok(system)
    }
    
    fn get_memory_path() -> crate::Result<PathBuf> {
        if let Ok(cwd) = std::env::current_dir() {
            let local_path = cwd.join(".cactus/memory");
            if fs::create_dir_all(&local_path).is_ok() {
                return Ok(local_path);
            }
        }
        
        Ok(PathBuf::from(shellexpand::tilde("~/.cactus/memory").as_ref()))
    }
    
    pub fn add(&mut self, content: &str, importance: f32) -> crate::Result<()> {
        if self.is_duplicate(content) {
            eprintln!("📝 [记忆] 跳过重复记忆: {}", &content.chars().take(50).collect::<String>());
            return Ok(());
        }
        
        let memory = Memory::new(content.to_string(), MemoryType::Working, importance);
        
        self.working.push(memory.clone());
        
        if importance > 0.7 {
            let mut long_term_mem = Memory::new(content.to_string(), MemoryType::LongTerm, importance);
            long_term_mem.tags = self.extract_tags(content);
            self.long_term.push(long_term_mem);
            self.save_long_term()?;
        }
        
        let mut daily_mem = Memory::new(content.to_string(), MemoryType::Daily, importance);
        daily_mem.tags = self.extract_tags(content);
        self.daily.push(daily_mem);
        self.save_daily()?;
        
        self.enforce_limits()?;
        
        Ok(())
    }
    
    fn is_duplicate(&self, content: &str) -> bool {
        let content_lower = content.to_lowercase();
        let content_trimmed: String = content_lower.chars().take(100).collect();
        
        self.working.iter().any(|m| {
            let m_lower = m.content.to_lowercase();
            let m_trimmed: String = m_lower.chars().take(100).collect();
            m_trimmed == content_trimmed || m.content == content
        }) ||
        self.long_term.iter().any(|m| {
            let m_lower = m.content.to_lowercase();
            let m_trimmed: String = m_lower.chars().take(100).collect();
            m_trimmed == content_trimmed || m.content == content
        }) ||
        self.daily.iter().any(|m| {
            let m_lower = m.content.to_lowercase();
            let m_trimmed: String = m_lower.chars().take(100).collect();
            m_trimmed == content_trimmed || m.content == content
        })
    }
    
    pub fn recall(&mut self, query: &str, limit: usize) -> Vec<Memory> {
        let mut results = Vec::new();
        let query_lower = query.to_lowercase();
        
        for mem in &mut self.long_term {
            if mem.content.to_lowercase().contains(&query_lower) {
                mem.access();
                results.push(mem.clone());
            }
            if results.len() >= limit / 2 {
                break;
            }
        }
        
        for mem in &mut self.daily.iter_mut().rev().take(100) {
            if mem.content.to_lowercase().contains(&query_lower) {
                mem.access();
                results.push(mem.clone());
            }
            if results.len() >= limit {
                break;
            }
        }
        
        results.sort_by(|a, b| b.importance.partial_cmp(&a.importance).unwrap());
        results.truncate(limit);
        
        results
    }
    
    pub fn consolidate(&mut self) -> crate::Result<()> {
        let important: Vec<&Memory> = self.working.iter()
            .filter(|m| m.importance > 0.6)
            .collect();
        
        for mem in important {
            let mut long_term_mem = mem.clone();
            long_term_mem.memory_type = MemoryType::LongTerm;
            self.long_term.push(long_term_mem);
        }
        
        self.save_long_term()?;
        
        self.working.clear();
        
        Ok(())
    }
    
    pub fn get_stats(&self) -> MemoryStats {
        MemoryStats {
            working_count: self.working.len(),
            daily_count: self.daily.len(),
            long_term_count: self.long_term.len(),
        }
    }
    
    fn extract_tags(&self, content: &str) -> Vec<String> {
        let mut tags = Vec::new();
        
        if content.contains("```") { tags.push("code".to_string()); }
        if content.contains("错误") || content.contains("error") { tags.push("error".to_string()); }
        if content.contains("决定") || content.contains("选择") { tags.push("decision".to_string()); }
        if content.contains("完成") || content.contains("成功") { tags.push("success".to_string()); }
        
        tags
    }
    
    fn enforce_limits(&mut self) -> crate::Result<()> {
        if self.working.len() > self.max_working {
            self.working.drain(0..self.working.len() - self.max_working);
        }
        
        if self.daily.len() > self.max_daily {
            self.daily.drain(0..self.daily.len() - self.max_daily);
            self.save_daily()?;
        }
        
        if self.long_term.len() > self.max_long_term {
            self.long_term.sort_by(|a, b| b.importance.partial_cmp(&a.importance).unwrap());
            self.long_term.truncate(self.max_long_term);
            self.save_long_term()?;
        }
        
        Ok(())
    }
    
    fn daily_path(&self) -> PathBuf {
        let today = Utc::now().format("%Y-%m-%d").to_string();
        self.base_path.join("daily").join(format!("{}.json", today))
    }
    
    fn long_term_path(&self) -> PathBuf {
        self.base_path.join("long_term.json")
    }
    
    fn load_daily(&mut self) -> crate::Result<()> {
        let path = self.daily_path();
        if path.exists() {
            let content = fs::read_to_string(&path)?;
            if !content.is_empty() {
                self.daily = serde_json::from_str(&content).unwrap_or_default();
            }
        }
        Ok(())
    }
    
    fn load_long_term(&mut self) -> crate::Result<()> {
        let path = self.long_term_path();
        if path.exists() {
            let content = fs::read_to_string(&path)?;
            if !content.is_empty() {
                self.long_term = serde_json::from_str(&content).unwrap_or_default();
            }
        }
        Ok(())
    }
    
    fn save_daily(&self) -> crate::Result<()> {
        let path = self.daily_path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let content = serde_json::to_string_pretty(&self.daily)?;
        fs::write(&path, content)?;
        Ok(())
    }
    
    fn save_long_term(&self) -> crate::Result<()> {
        let path = self.long_term_path();
        let content = serde_json::to_string_pretty(&self.long_term)?;
        fs::write(&path, content)?;
        Ok(())
    }
}

#[derive(Debug, Clone)]
pub struct MemoryStats {
    pub working_count: usize,
    pub daily_count: usize,
    pub long_term_count: usize,
}

impl Default for MemorySystem {
    fn default() -> Self {
        Self::new().expect("Failed to initialize memory system")
    }
}
