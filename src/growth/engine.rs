use crate::{Result, CactusError};
use crate::skills::{SkillRegistry, Skill};
use crate::memory::{MemorySystem, MemoryType};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::fs;
use chrono::{DateTime, Utc, Duration};
use std::collections::{HashMap, HashSet};
use std::f32;
use std::sync::Arc;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActionStep {
    pub step_number: u32,
    pub action_type: String,
    pub tool_name: Option<String>,
    pub parameters: HashMap<String, serde_json::Value>,
    pub result_summary: String,
    pub success: bool,
    pub duration_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Experience {
    pub id: String,
    pub task_type: String,
    pub task_description: String,
    pub success: bool,
    pub steps: Vec<ActionStep>,
    pub tools_used: Vec<String>,
    pub patterns: Vec<String>,
    pub key_decisions: Vec<String>,
    pub error_encountered: Option<String>,
    pub error_solution: Option<String>,
    pub total_duration_ms: u64,
    pub retry_count: u32,
    pub created_at: DateTime<Utc>,
    pub last_reused: Option<DateTime<Utc>>,
    pub reuse_count: u32,
    pub usefulness_score: f32,
    pub learning_value: f32,
    pub key_insights: Vec<String>,
    pub application_scenarios: Vec<String>,
    pub difficulty_level: String,
    pub estimated_time: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SuccessTemplate {
    pub id: String,
    pub task_type: String,
    pub task_description: String,
    pub steps: Vec<ActionStep>,
    pub tools_used: Vec<String>,
    pub key_decisions: Vec<String>,
    pub success_rate: f32,
    pub use_count: u32,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FailurePattern {
    pub id: String,
    pub task_type: String,
    pub error_type: String,
    pub error_message: String,
    pub failed_step: Option<String>,
    pub solution: Option<String>,
    pub occurrence_count: u32,
    pub last_occurred: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GrowthStats {
    pub total_experiences: usize,
    pub successful_tasks: usize,
    pub failed_tasks: usize,
    pub skills_created: usize,
    pub patterns_learned: usize,
    pub templates_created: usize,
    pub templates_reused: u32,
    pub failures_avoided: u32,
    pub total_learning_value: f32,
    pub insights_gained: usize,
    pub skills_improved: usize,
    pub average_task_completion_time: f32,
    pub success_rate: f32,
    pub last_learning_update: DateTime<Utc>,
}

use crate::config::GrowthConfig;

pub struct GrowthEngine {
    experiences: Vec<Experience>,
    success_templates: Vec<SuccessTemplate>,
    failure_patterns: Vec<FailurePattern>,
    growth_path: PathBuf,
    stats: GrowthStats,
    config: GrowthConfig,
}

impl GrowthEngine {
    pub fn new(config: Option<GrowthConfig>) -> Result<Self> {
        let growth_path = Self::get_growth_path()?;
        let config = config.unwrap_or_default();
        let mut engine = Self {
            experiences: Vec::new(),
            success_templates: Vec::new(),
            failure_patterns: Vec::new(),
            growth_path,
            stats: GrowthStats {
                total_experiences: 0,
                successful_tasks: 0,
                failed_tasks: 0,
                skills_created: 0,
                patterns_learned: 0,
                templates_created: 0,
                templates_reused: 0,
                failures_avoided: 0,
                total_learning_value: 0.0,
                insights_gained: 0,
                skills_improved: 0,
                average_task_completion_time: 0.0,
                success_rate: 0.0,
                last_learning_update: Utc::now(),
            },
            config,
        };
        
        engine.load_all()?;
        Ok(engine)
    }
    
    fn get_growth_path() -> Result<PathBuf> {
        if let Ok(cwd) = std::env::current_dir() {
            let local_path = cwd.join(".cactus/growth");
            if fs::create_dir_all(&local_path).is_ok() {
                return Ok(local_path);
            }
        }
        
        let path = PathBuf::from(shellexpand::tilde("~/.cactus/growth").as_ref());
        fs::create_dir_all(&path)?;
        Ok(path)
    }
    
    fn load_all(&mut self) -> Result<()> {
        self.load_experiences()?;
        self.load_success_templates()?;
        self.load_failure_patterns()?;
        self.update_stats();
        self.deduplicate_experiences();
        Ok(())
    }
    
    fn load_experiences(&mut self) -> Result<()> {
        let path = self.growth_path.join("experiences.json");
        if path.exists() {
            let content = fs::read_to_string(&path)?;
            if !content.is_empty() {
                self.experiences = serde_json::from_str(&content).unwrap_or_default();
            }
        }
        Ok(())
    }
    
    fn load_success_templates(&mut self) -> Result<()> {
        let path = self.growth_path.join("success_templates.json");
        if path.exists() {
            let content = fs::read_to_string(&path)?;
            if !content.is_empty() {
                self.success_templates = serde_json::from_str(&content).unwrap_or_default();
            }
        }
        Ok(())
    }
    
    fn load_failure_patterns(&mut self) -> Result<()> {
        let path = self.growth_path.join("failure_patterns.json");
        if path.exists() {
            let content = fs::read_to_string(&path)?;
            if !content.is_empty() {
                self.failure_patterns = serde_json::from_str(&content).unwrap_or_default();
            }
        }
        Ok(())
    }
    
    fn save_experiences(&self) -> Result<()> {
        let path = self.growth_path.join("experiences.json");
        let content = serde_json::to_string_pretty(&self.experiences)?;
        fs::write(&path, content)?;
        Ok(())
    }
    
    fn save_success_templates(&self) -> Result<()> {
        let path = self.growth_path.join("success_templates.json");
        let content = serde_json::to_string_pretty(&self.success_templates)?;
        fs::write(&path, content)?;
        Ok(())
    }
    
    fn save_failure_patterns(&self) -> Result<()> {
        let path = self.growth_path.join("failure_patterns.json");
        let content = serde_json::to_string_pretty(&self.failure_patterns)?;
        fs::write(&path, content)?;
        Ok(())
    }
    
    fn update_stats(&mut self) {
        self.stats.total_experiences = self.experiences.len();
        self.stats.successful_tasks = self.experiences.iter().filter(|e| e.success).count();
        self.stats.failed_tasks = self.experiences.iter().filter(|e| !e.success).count();
        self.stats.templates_created = self.success_templates.len();
        
        // 计算总学习价值
        self.stats.total_learning_value = self.experiences.iter()
            .map(|e| e.learning_value)
            .sum();
        
        // 计算总洞察数量
        self.stats.insights_gained = self.experiences.iter()
            .map(|e| e.key_insights.len())
            .sum();
        
        // 计算平均任务完成时间
        if !self.experiences.is_empty() {
            let total_time: u64 = self.experiences.iter()
                .map(|e| e.total_duration_ms)
                .sum();
            self.stats.average_task_completion_time = total_time as f32 / self.experiences.len() as f32;
        } else {
            self.stats.average_task_completion_time = 0.0;
        }
        
        // 计算成功率
        if !self.experiences.is_empty() {
            self.stats.success_rate = self.stats.successful_tasks as f32 / self.experiences.len() as f32;
        } else {
            self.stats.success_rate = 0.0;
        }
        
        // 更新最后学习时间
        self.stats.last_learning_update = Utc::now();
    }
    
    pub fn record_experience(
        &mut self,
        task_type: String,
        task_description: String,
        success: bool,
        steps: Vec<ActionStep>,
        key_decisions: Vec<String>,
        error_encountered: Option<String>,
        error_solution: Option<String>,
    ) -> Result<String> {
        let tools_used: Vec<String> = steps.iter()
            .filter_map(|s| s.tool_name.clone())
            .collect();
        
        let total_duration_ms: u64 = steps.iter().map(|s| s.duration_ms).sum();
        
        let retry_count = steps.iter()
            .filter(|s| !s.success)
            .count() as u32;
        
        let patterns = self.extract_patterns(&steps, success);
        let insights = self.extract_insights(&steps, success, error_encountered.as_deref(), error_solution.as_deref());
        let scenarios = self.extract_application_scenarios(&task_type, &tools_used);
        let difficulty = self.assess_difficulty(&steps, retry_count);
        
        let experience = Experience {
            id: uuid::Uuid::new_v4().to_string(),
            task_type: task_type.clone(),
            task_description: task_description.clone(),
            success,
            steps: steps.clone(),
            tools_used,
            patterns,
            key_decisions: key_decisions.clone(),
            error_encountered: error_encountered.clone(),
            error_solution: error_solution.clone(),
            total_duration_ms,
            retry_count,
            created_at: Utc::now(),
            last_reused: None,
            reuse_count: 0,
            usefulness_score: if success { 1.0 } else { 0.0 },
            learning_value: self.calculate_learning_value(&steps, success, retry_count),
            key_insights: insights,
            application_scenarios: scenarios,
            difficulty_level: difficulty,
            estimated_time: self.estimate_task_time(&steps),
        };
        
        let id = experience.id.clone();
        self.experiences.push(experience);
        
        if success {
            self.maybe_create_template(&task_type, &task_description, &steps, &key_decisions)?;
        } else if let Some(error) = &error_encountered {
            self.record_failure_pattern(&task_type, error, error_solution.as_deref())?;
        }
        
        self.enforce_limits()?;
        self.deduplicate_experiences();
        self.update_stats();
        self.save_experiences()?;
        
        Ok(id)
    }
    
    fn extract_patterns(&self, steps: &[ActionStep], success: bool) -> Vec<String> {
        let mut patterns = Vec::new();
        
        if success {
            let successful_steps: Vec<&ActionStep> = steps.iter()
                .filter(|s| s.success)
                .collect();
            
            if successful_steps.len() == steps.len() {
                patterns.push("所有步骤一次性成功".to_string());
            }
            
            let tool_sequence: Vec<String> = steps.iter()
                .filter_map(|s| s.tool_name.clone())
                .collect();
            if tool_sequence.len() > 1 {
                patterns.push(format!("工具序列: {}", tool_sequence.join(" -> ")));
            }
        }
        
        patterns
    }
    
    fn calculate_learning_value(&self, steps: &[ActionStep], success: bool, retry_count: u32) -> f32 {
        let mut value = 0.0;
        
        // 成功的任务有基础价值
        if success {
            value += self.config.learning_base_value;
        }
        
        // 步骤数量越多，学习价值越高
        value += (steps.len() as f32) * self.config.learning_step_weight;
        
        // 重试次数越多，学习价值越高（因为从错误中学习）
        value += (retry_count as f32) * self.config.learning_retry_weight;
        
        // 使用的工具种类越多，学习价值越高
        let unique_tools: HashSet<&String> = steps.iter()
            .filter_map(|s| s.tool_name.as_ref())
            .collect();
        value += (unique_tools.len() as f32) * self.config.learning_tool_weight;
        
        // 限制最大值为1.0
        value.min(1.0)
    }
    
    fn extract_insights(&self, steps: &[ActionStep], success: bool, error: Option<&str>, solution: Option<&str>) -> Vec<String> {
        let mut insights = Vec::new();
        
        // 从成功的步骤中提取洞察
        if success {
            let successful_tools: Vec<&String> = steps.iter()
                .filter(|s| s.success && s.tool_name.is_some())
                .map(|s| s.tool_name.as_ref().unwrap())
                .collect();
            
            if !successful_tools.is_empty() {
                insights.push(format!("成功使用的工具: {}", successful_tools.iter().map(|s| s.to_string()).collect::<Vec<_>>().join(", ")));
            }
        }
        
        // 从失败中提取洞察
        if let (Some(error), Some(solution)) = (error, solution) {
            insights.push(format!("错误处理: {} -> 解决方案: {}", error, solution));
        }
        
        // 从步骤中提取模式
        let step_types: HashSet<&String> = steps.iter()
            .map(|s| &s.action_type)
            .collect();
        if step_types.len() > 1 {
            insights.push(format!("执行模式: {}", step_types.iter().map(|t| t.as_str()).collect::<Vec<_>>().join(", ")));
        }
        
        insights
    }
    
    fn extract_application_scenarios(&self, task_type: &str, tools_used: &[String]) -> Vec<String> {
        let mut scenarios = Vec::new();
        
        // 基于任务类型推断应用场景
        match task_type.to_lowercase().as_str() {
            "write" | "编写" => {
                scenarios.push("文档编写".to_string());
                scenarios.push("代码开发".to_string());
                scenarios.push("脚本创建".to_string());
            }
            "read" | "读取" => {
                scenarios.push("文件分析".to_string());
                scenarios.push("数据提取".to_string());
                scenarios.push("配置检查".to_string());
            }
            "execute" | "执行" => {
                scenarios.push("系统管理".to_string());
                scenarios.push("任务自动化".to_string());
                scenarios.push("测试验证".to_string());
            }
            _ => {
                scenarios.push("通用任务".to_string());
                scenarios.push("问题解决".to_string());
            }
        }
        
        // 基于使用的工具推断应用场景
        if tools_used.contains(&"file_write".to_string()) {
            scenarios.push("内容创建".to_string());
        }
        if tools_used.contains(&"file_read".to_string()) {
            scenarios.push("信息获取".to_string());
        }
        if tools_used.contains(&"shell".to_string()) {
            scenarios.push("系统操作".to_string());
        }
        if tools_used.contains(&"script_exec".to_string()) {
            scenarios.push("脚本开发".to_string());
        }
        
        scenarios
    }
    
    fn assess_difficulty(&self, steps: &[ActionStep], retry_count: u32) -> String {
        let complexity = steps.len();
        let failed_steps = steps.iter().filter(|s| !s.success).count();
        
        match (complexity, failed_steps + retry_count as usize) {
            (0..=2, 0) => "简单".to_string(),
            (0..=2, 1..=2) => "中等".to_string(),
            (0..=2, _) => "困难".to_string(),
            (3..=5, 0..=1) => "中等".to_string(),
            (3..=5, 2..=3) => "困难".to_string(),
            (3..=5, _) => "非常困难".to_string(),
            (_, 0..=2) => "中等".to_string(),
            (_, 3..=5) => "困难".to_string(),
            _ => "非常困难".to_string(),
        }
    }
    
    fn estimate_task_time(&self, steps: &[ActionStep]) -> u64 {
        let avg_step_time: u64 = steps.iter()
            .map(|s| s.duration_ms)
            .filter(|&t| t > 0)
            .collect::<Vec<_>>()
            .into_iter()
            .sum::<u64>() / (steps.len() as u64).max(1);
        
        // 基于步骤数量和平均步骤时间估计总时间
        let estimated_time = steps.len() as u64 * avg_step_time;
        
        // 添加一些缓冲时间
        estimated_time + (estimated_time / 10) // 10% 缓冲
    }
    
    fn maybe_create_template(
        &mut self,
        task_type: &str,
        task_description: &str,
        steps: &[ActionStep],
        key_decisions: &[String],
    ) -> Result<()> {
        let existing_idx = self.success_templates.iter()
            .position(|t| t.task_type == task_type);
        
        if let Some(idx) = existing_idx {
            let (existing_steps, existing_rate, existing_count) = {
                let template = &self.success_templates[idx];
                (template.steps.clone(), template.success_rate, template.use_count)
            };
            
            if existing_rate < 0.9 {
                let new_steps = Self::merge_steps(&existing_steps, steps);
                let template = &mut self.success_templates[idx];
                template.steps = new_steps;
                template.use_count = existing_count + 1;
                template.success_rate = (existing_rate * existing_count as f32 + 1.0) / template.use_count as f32;
                template.updated_at = Utc::now();
            }
        } else {
            let tools_used: Vec<String> = steps.iter()
                .filter_map(|s| s.tool_name.clone())
                .collect();
            
            let template = SuccessTemplate {
                id: uuid::Uuid::new_v4().to_string(),
                task_type: task_type.to_string(),
                task_description: task_description.to_string(),
                steps: steps.to_vec(),
                tools_used,
                key_decisions: key_decisions.to_vec(),
                success_rate: 1.0,
                use_count: 1,
                created_at: Utc::now(),
                updated_at: Utc::now(),
            };
            
            self.success_templates.push(template);
            self.stats.templates_created += 1;
        }
        
        self.save_success_templates()?;
        Ok(())
    }
    
    fn merge_steps(existing: &[ActionStep], new: &[ActionStep]) -> Vec<ActionStep> {
        if new.iter().all(|s| s.success) && new.len() < existing.len() {
            new.to_vec()
        } else {
            existing.to_vec()
        }
    }
    
    fn record_failure_pattern(
        &mut self,
        task_type: &str,
        error: &str,
        solution: Option<&str>,
    ) -> Result<()> {
        let error_type = self.classify_error(error);
        
        if let Some(pattern) = self.failure_patterns.iter_mut()
            .find(|p| p.task_type == task_type && p.error_type == error_type)
        {
            pattern.occurrence_count += 1;
            pattern.last_occurred = Utc::now();
            if solution.is_some() {
                pattern.solution = solution.map(|s| s.to_string());
            }
        } else {
            let pattern = FailurePattern {
                id: uuid::Uuid::new_v4().to_string(),
                task_type: task_type.to_string(),
                error_type: error_type.clone(),
                error_message: error.to_string(),
                failed_step: None,
                solution: solution.map(|s| s.to_string()),
                occurrence_count: 1,
                last_occurred: Utc::now(),
            };
            
            self.failure_patterns.push(pattern);
        }
        
        self.save_failure_patterns()?;
        Ok(())
    }
    
    fn classify_error(&self, error: &str) -> String {
        let error_lower = error.to_lowercase();
        
        if error_lower.contains("timeout") || error_lower.contains("超时") {
            "timeout".to_string()
        } else if error_lower.contains("connection") || error_lower.contains("连接") {
            "connection".to_string()
        } else if error_lower.contains("permission") || error_lower.contains("权限") {
            "permission".to_string()
        } else if error_lower.contains("not found") || error_lower.contains("未找到") || error_lower.contains("不存在") {
            "not_found".to_string()
        } else if error_lower.contains("invalid") || error_lower.contains("无效") || error_lower.contains("格式") {
            "invalid_input".to_string()
        } else if error_lower.contains("memory") || error_lower.contains("内存") {
            "memory".to_string()
        } else {
            "unknown".to_string()
        }
    }
    
    fn deduplicate_experiences(&mut self) {
        let mut seen: HashMap<String, usize> = HashMap::new();
        let mut to_remove: Vec<usize> = Vec::new();
        
        for (i, exp) in self.experiences.iter().enumerate() {
            let key = format!("{}|{}|{:?}", exp.task_type, exp.success, exp.tools_used);
            
            if let Some(&prev_idx) = seen.get(&key) {
                let prev = &self.experiences[prev_idx];
                if exp.success == prev.success && exp.steps.len() <= prev.steps.len() {
                    to_remove.push(i);
                }
            } else {
                seen.insert(key, i);
            }
        }
        
        for i in to_remove.into_iter().rev() {
            self.experiences.remove(i);
        }
        
        self.success_templates.sort_by(|a, b| b.success_rate.partial_cmp(&a.success_rate).unwrap());
        self.success_templates.truncate(self.config.max_templates);
        
        self.failure_patterns.sort_by(|a, b| b.occurrence_count.cmp(&a.occurrence_count));
        self.failure_patterns.truncate(self.config.max_failure_patterns);
    }
    
    fn enforce_limits(&mut self) -> Result<()> {
        if self.experiences.len() > self.config.max_experiences {
            self.experiences.sort_by(|a, b| {
                let score_a = a.usefulness_score + (a.reuse_count as f32 * 0.1);
                let score_b = b.usefulness_score + (b.reuse_count as f32 * 0.1);
                score_b.partial_cmp(&score_a).unwrap()
            });
            self.experiences.truncate(self.config.max_experiences);
        }
        
        Ok(())
    }
    
    pub fn get_template_for_task(&self, task_description: &str) -> Option<&SuccessTemplate> {
        let task_lower = task_description.to_lowercase();
        
        self.success_templates.iter()
            .filter(|t| task_lower.contains(&t.task_type.to_lowercase()))
            .max_by(|a, b| a.success_rate.partial_cmp(&b.success_rate).unwrap())
    }
    
    pub fn get_quick_actions(&self, task_description: &str) -> Vec<ActionStep> {
        if let Some(template) = self.get_template_for_task(task_description) {
            return template.steps.clone();
        }
        Vec::new()
    }
    
    pub fn check_potential_failure(&self, task_type: &str) -> Vec<&FailurePattern> {
        self.failure_patterns.iter()
            .filter(|p| p.task_type == task_type && p.solution.is_none())
            .collect()
    }
    
    pub fn get_solution_for_error(&self, task_type: &str, error: &str) -> Option<String> {
        let error_type = self.classify_error(error);
        
        self.failure_patterns.iter()
            .find(|p| p.task_type == task_type && p.error_type == error_type && p.solution.is_some())
            .and_then(|p| p.solution.clone())
    }
    
    pub fn record_template_reuse(&mut self, template_id: &str) -> Result<()> {
        if let Some(template) = self.success_templates.iter_mut().find(|t| t.id == template_id) {
            template.use_count += 1;
            self.stats.templates_reused += 1;
            self.save_success_templates()?;
        }
        Ok(())
    }
    
    pub fn analyze_and_learn(&mut self, skill_registry: &mut SkillRegistry, memory_system: &mut MemorySystem) -> Result<Vec<String>> {
        let mut new_skills = Vec::new();
        
        // 分析成功模板，创建新技能
        for template in &self.success_templates {
            if template.use_count >= 3 && skill_registry.get(&template.task_type).is_none() {
                let skill_name = format!("auto_{}", template.task_type.replace(' ', "_").to_lowercase());
                let skill_desc = format!("自动学习的{}技能", template.task_type);
                
                let instructions = self.build_skill_instructions(template);
                
                if let Ok(_) = skill_registry.create(&skill_name, &skill_desc, &instructions) {
                    new_skills.push(skill_name.clone());
                    self.stats.skills_created += 1;
                    
                    memory_system.add(
                        &format!("学会新技能: {} - 基于成功经验自动生成", skill_name),
                        0.8
                    )?;
                }
            }
        }
        
        // 分析经验，改进现有技能
        self.improve_existing_skills(skill_registry, memory_system)?;
        
        // 发现新的模式和机会
        self.discover_new_patterns(memory_system)?;
        
        // 总结学习成果
        self.summarize_learning(memory_system)?;
        
        Ok(new_skills)
    }
    
    fn improve_existing_skills(&mut self, skill_registry: &mut SkillRegistry, memory_system: &mut MemorySystem) -> Result<()>
    {
        let mut improved_skills = 0;
        
        // 先收集所有技能信息
        let skills = skill_registry.list();
        let mut improvements_to_apply = Vec::new();
        
        // 分析每个技能，寻找改进机会
        for skill in &skills {
            let task_type = &skill.meta.name;
            
            // 查找与技能相关的成功经验
            let relevant_experiences: Vec<&Experience> = self.experiences.iter()
                .filter(|e| e.success && e.task_type == *task_type)
                .collect();
            
            if relevant_experiences.len() >= 2 {
                // 提取改进建议
                let improvements = self.extract_improvements(&relevant_experiences);
                
                if !improvements.is_empty() {
                    // 构建改进后的技能指令
                    let improved_instructions = self.build_improved_skill_instructions(skill, &improvements);
                    improvements_to_apply.push((skill.meta.name.clone(), improved_instructions));
                }
            }
        }
        
        // 现在应用改进
        for (skill_name, improved_instructions) in improvements_to_apply {
            if skill_registry.update_skill(&skill_name, &improved_instructions).is_ok() {
                improved_skills += 1;
                
                memory_system.add(
                    &format!("改进技能: {} - 基于新的成功经验", skill_name),
                    0.7
                )?;
            }
        }
        
        self.stats.skills_improved += improved_skills;
        Ok(())
    }
    
    fn extract_improvements(&self, experiences: &[&Experience]) -> Vec<String> {
        let mut improvements = Vec::new();
        
        // 分析工具使用模式
        let mut tool_usage: HashMap<String, usize> = HashMap::new();
        for exp in experiences {
            for tool in &exp.tools_used {
                *tool_usage.entry(tool.clone()).or_insert(0) += 1;
            }
        }
        
        // 找出最常用的工具
        let mut tool_ranking: Vec<(String, usize)> = tool_usage.into_iter().collect();
        tool_ranking.sort_by(|a, b| b.1.cmp(&a.1));
        
        if !tool_ranking.is_empty() {
            let top_tools: Vec<String> = tool_ranking.into_iter().take(3).map(|(tool, _)| tool).collect();
            improvements.push(format!("推荐工具: {}", top_tools.join(", ")));
        }
        
        // 分析执行步骤
        let mut step_patterns: HashMap<String, usize> = HashMap::new();
        for exp in experiences {
            for step in &exp.steps {
                if step.success {
                    *step_patterns.entry(step.action_type.clone()).or_insert(0) += 1;
                }
            }
        }
        
        if !step_patterns.is_empty() {
            let mut step_ranking: Vec<(String, usize)> = step_patterns.into_iter().collect();
            step_ranking.sort_by(|a, b| b.1.cmp(&a.1));
            
            let top_steps: Vec<String> = step_ranking.into_iter().take(3).map(|(step, _)| step).collect();
            improvements.push(format!("高效步骤: {}", top_steps.join(", ")));
        }
        
        // 分析关键洞察
        let mut insights: HashSet<String> = HashSet::new();
        for exp in experiences {
            for insight in &exp.key_insights {
                insights.insert(insight.clone());
            }
        }
        
        for insight in insights {
            improvements.push(insight);
        }
        
        improvements
    }
    
    fn build_improved_skill_instructions(&self, skill: &Skill, improvements: &[String]) -> String {
        let improvements_str = improvements.join("\n- ");
        
        format!(
            r#"{}

## 改进建议
- {}

## 持续优化
此技能会根据新的成功经验自动更新和改进。
"#,
            skill.instructions,
            improvements_str
        )
    }
    
    fn discover_new_patterns(&self, memory_system: &mut MemorySystem) -> Result<()>
    {
        // 分析工具组合模式
        let mut tool_combinations: HashMap<Vec<String>, usize> = HashMap::new();
        
        for exp in &self.experiences {
            if exp.success && exp.tools_used.len() >= 2 {
                let mut tools = exp.tools_used.clone();
                tools.sort();
                *tool_combinations.entry(tools).or_insert(0) += 1;
            }
        }
        
        // 找出频繁使用的工具组合
        for (tools, count) in tool_combinations {
            if count >= 2 {
                memory_system.add(
                    &format!("发现工具组合模式: {} (使用{}次)", tools.join(" + "), count),
                    0.6
                )?;
            }
        }
        
        // 分析任务类型模式
        let mut task_patterns: HashMap<String, usize> = HashMap::new();
        for exp in &self.experiences {
            if exp.success {
                *task_patterns.entry(exp.task_type.clone()).or_insert(0) += 1;
            }
        }
        
        // 找出高频任务
        for (task, count) in task_patterns {
            if count >= 3 {
                memory_system.add(
                    &format!("高频任务: {} (完成{}次)", task, count),
                    0.7
                )?;
            }
        }
        
        Ok(())
    }
    
    fn summarize_learning(&self, memory_system: &mut MemorySystem) -> Result<()>
    {
        let recent_experiences = self.get_recent_experiences(self.config.pattern_analysis_limit);
        if recent_experiences.is_empty() {
            return Ok(());
        }
        
        let successful_count = recent_experiences.iter().filter(|e| e.success).count();
        let total_count = recent_experiences.len();
        
        let avg_learning_value: f32 = recent_experiences.iter()
            .map(|e| e.learning_value)
            .sum::<f32>() / total_count as f32;
        
        let summary = format!(
            "最近学习总结: 完成{}个任务，成功{}个，平均学习价值{:.2}。\n主要学习内容: 工具使用、错误处理和执行模式。\n持续优化方向: 技能改进和模式发现。",
            total_count, successful_count, avg_learning_value
        );
        
        memory_system.add(&summary, 0.9)?;
        Ok(())
    }
    
    fn build_skill_instructions(&self, template: &SuccessTemplate) -> String {
        let steps_str: String = template.steps.iter()
            .enumerate()
            .map(|(i, s)| format!("{}. {} - {}", i + 1, s.action_type, s.result_summary))
            .collect::<Vec<_>>()
            .join("\n");
        
        let tools_str = template.tools_used.join(", ");
        let decisions_str = template.key_decisions.join("\n- ");
        
        format!(
            r#"# 自动学习技能

## 任务描述
{}

## 推荐工具
{}

## 操作步骤
{}

## 关键决策
- {}

## 成功率
{:.1}%

## 使用建议
1. 按步骤顺序执行
2. 注意关键决策点
3. 根据实际情况灵活调整
"#,
            template.task_description,
            tools_str,
            steps_str,
            decisions_str,
            template.success_rate * 100.0
        )
    }
    
    pub fn get_stats(&self) -> &GrowthStats {
        &self.stats
    }
    
    pub fn is_valid(&self) -> bool {
        true
    }
    
    pub fn get_recent_experiences(&self, limit: usize) -> Vec<&Experience> {
        self.experiences.iter().rev().take(limit).collect()
    }
    
    pub fn get_successful_experiences(&self, task_type: &str) -> Vec<&Experience> {
        self.experiences.iter()
            .filter(|e| e.success && e.task_type == task_type)
            .collect()
    }
    
    pub fn get_failed_experiences(&self, task_type: &str) -> Vec<&Experience> {
        self.experiences.iter()
            .filter(|e| !e.success && e.task_type == task_type)
            .collect()
    }
    
    pub fn suggest_tools_for_task(&self, task_description: &str) -> Vec<String> {
        let task_lower = task_description.to_lowercase();
        
        let mut tool_scores: HashMap<String, usize> = HashMap::new();
        
        for exp in self.experiences.iter().filter(|e| e.success) {
            if task_lower.contains(&exp.task_type.to_lowercase()) {
                for tool in &exp.tools_used {
                    *tool_scores.entry(tool.clone()).or_insert(0) += 1;
                }
            }
        }
        
        let mut suggestions: Vec<(String, usize)> = tool_scores.into_iter().collect();
        suggestions.sort_by(|a, b| b.1.cmp(&a.1));
        
        suggestions.into_iter().take(self.config.tool_recommendation_limit).map(|(tool, _)| tool).collect()
    }
    
    pub fn cleanup_old_experiences(&mut self, days: u32) -> Result<usize> {
        let cutoff = Utc::now() - chrono::Duration::days(days as i64);
        let before_count = self.experiences.len();
        
        self.experiences.retain(|e| {
            e.created_at > cutoff || e.success || e.reuse_count > 0
        });
        
        let removed = before_count - self.experiences.len();
        if removed > 0 {
            self.save_experiences()?;
            self.update_stats();
        }
        
        Ok(removed)
    }
}

impl Default for GrowthEngine {
    fn default() -> Self {
        Self::new(None).expect("Failed to initialize growth engine")
    }
}
