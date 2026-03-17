use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::fs;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SkillMeta {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default = "default_version")]
    pub version: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub dependencies: Vec<String>,
    #[serde(default)]
    pub priority: i32,
}

fn default_version() -> String { "1.0.0".to_string() }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Skill {
    pub meta: SkillMeta,
    pub instructions: String,
    pub path: PathBuf,
    pub enabled: bool,
}

impl Skill {
    pub fn load(path: &Path) -> crate::Result<Self> {
        let content = fs::read_to_string(path)?;
        let (frontmatter, instructions) = parse_skill_md(&content)?;
        
        let meta: SkillMeta = serde_yaml::from_str(&frontmatter)
            .map_err(|e| crate::CactusError::Config(format!("解析技能元数据失败: {}", e)))?;
        
        Ok(Self {
            meta,
            instructions,
            path: path.to_path_buf(),
            enabled: true,
        })
    }
    
    pub fn to_prompt(&self) -> String {
        format!(
            "## 技能: {}\n\n{}\n\n描述: {}",
            self.meta.name, self.instructions, self.meta.description
        )
    }
}

fn parse_skill_md(content: &str) -> crate::Result<(String, String)> {
    if !content.starts_with("---") {
        return Ok((String::new(), content.to_string()));
    }
    
    let end = content[3..].find("---")
        .ok_or_else(|| crate::CactusError::Config("无效的 SKILL.md 格式".into()))?;
    
    let frontmatter = content[3..end + 3].to_string();
    let instructions = content[end + 6..].trim().to_string();
    
    Ok((frontmatter, instructions))
}

pub struct SkillRegistry {
    skills: HashMap<String, Skill>,
    skills_dir: PathBuf,
}

impl SkillRegistry {
    pub fn new() -> crate::Result<Self> {
        let skills_dir = Self::get_skills_path();
        let mut registry = Self {
            skills: HashMap::new(),
            skills_dir,
        };
        registry.load_all()?;
        Ok(registry)
    }
    
    fn get_skills_path() -> PathBuf {
        let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        let local_path = cwd.join(".cactus/skills");
        if fs::create_dir_all(&local_path).is_ok() {
            return local_path;
        }
        PathBuf::from(shellexpand::tilde("~/.cactus/skills").as_ref())
    }
    
    fn load_all(&mut self) -> crate::Result<()> {
        if !self.skills_dir.exists() {
            fs::create_dir_all(&self.skills_dir)?;
            return Ok(());
        }
        
        for entry in fs::read_dir(&self.skills_dir)? {
            let entry = entry?;
            let path = entry.path();
            
            if path.is_dir() {
                let skill_file = path.join("SKILL.md");
                if skill_file.exists() {
                    if let Ok(skill) = Skill::load(&skill_file) {
                        self.skills.insert(skill.meta.name.clone(), skill);
                    }
                }
            }
        }
        
        Ok(())
    }
    
    pub fn create(&mut self, name: &str, description: &str, instructions: &str) -> crate::Result<()> {
        let skill_dir = self.skills_dir.join(name);
        fs::create_dir_all(&skill_dir)?;
        
        let content = format!(
            "---\nname: {}\ndescription: {}\ncategory: general\npriority: 0\n---\n\n{}",
            name, description, instructions
        );
        
        let skill_path = skill_dir.join("SKILL.md");
        fs::write(&skill_path, content)?;
        
        let skill = Skill::load(&skill_path)?;
        self.skills.insert(name.to_string(), skill);
        
        Ok(())
    }
    
    pub fn get(&self, name: &str) -> Option<&Skill> {
        self.skills.get(name)
    }
    
    pub fn list(&self) -> Vec<&Skill> {
        let mut skills: Vec<&Skill> = self.skills.values().collect();
        // 按优先级排序
        skills.sort_by(|a, b| b.meta.priority.cmp(&a.meta.priority));
        skills
    }
    
    pub fn list_by_category(&self, category: &str) -> Vec<&Skill> {
        let mut skills: Vec<&Skill> = self.skills.values()
            .filter(|s| s.enabled && s.meta.category == category)
            .collect();
        skills.sort_by(|a, b| b.meta.priority.cmp(&a.meta.priority));
        skills
    }
    
    pub fn get_categories(&self) -> Vec<String> {
        let mut categories = std::collections::HashSet::new();
        for skill in self.skills.values() {
            if skill.enabled && !skill.meta.category.is_empty() {
                categories.insert(skill.meta.category.clone());
            }
        }
        categories.into_iter().collect()
    }
    
    pub fn enable(&mut self, name: &str) -> crate::Result<()> {
        // 先检查技能是否存在
        if let Some(skill) = self.skills.get(name) {
            // 收集依赖信息
            let dependencies = skill.meta.dependencies.clone();
            
            // 检查依赖关系
            for dep_name in &dependencies {
                if let Some(dep) = self.skills.get(dep_name) {
                    if !dep.enabled {
                        return Err(crate::CactusError::Config(format!("技能 {} 依赖于 {}，但该技能未启用", name, dep_name)));
                    }
                } else {
                    return Err(crate::CactusError::Config(format!("技能 {} 依赖于 {}，但该技能不存在", name, dep_name)));
                }
            }
            
            // 现在可以安全地修改技能状态
            if let Some(skill) = self.skills.get_mut(name) {
                skill.enabled = true;
            }
        }
        Ok(())
    }
    
    pub fn disable(&mut self, name: &str) -> crate::Result<()> {
        // 先检查是否有其他技能依赖于该技能
        let mut dependent_skills = Vec::new();
        for (skill_name, other_skill) in &self.skills {
            if other_skill.enabled && other_skill.meta.dependencies.contains(&name.to_string()) {
                dependent_skills.push(skill_name.clone());
            }
        }
        
        if !dependent_skills.is_empty() {
            return Err(crate::CactusError::Config(format!("技能 {} 被 {} 依赖，无法禁用", name, dependent_skills.join(", "))));
        }
        
        // 现在可以安全地修改技能状态
        if let Some(skill) = self.skills.get_mut(name) {
            skill.enabled = false;
        }
        Ok(())
    }
    
    pub fn generate_prompt(&self) -> String {
        if self.skills.is_empty() {
            return String::new();
        }
        
        let mut prompt = String::from("# 可用技能\n\n");
        
        // 按分类组织技能
        let categories = self.get_categories();
        for category in categories {
            let category_skills = self.list_by_category(&category);
            if !category_skills.is_empty() {
                prompt.push_str(&format!("## 分类: {}\n\n", category));
                for skill in category_skills {
                    prompt.push_str(&skill.to_prompt());
                    prompt.push_str("\n\n---\n\n");
                }
            }
        }
        
        prompt
    }
    
    pub fn execute_skill(&self, name: &str, context: &str) -> crate::Result<String> {
        let skill = self.skills.get(name)
            .ok_or_else(|| crate::CactusError::Config(format!("技能 {} 不存在", name)))?;
        
        if !skill.enabled {
            return Err(crate::CactusError::Config(format!("技能 {} 未启用", name)));
        }
        
        // 生成技能执行提示
        let prompt = format!(
            r#"# 技能执行: {}

## 技能描述
{}

## 技能指令
{}

## 执行上下文
{}

## 执行要求
请基于上述技能指令和执行上下文，生成具体的执行步骤和预期结果。
"#,
            skill.meta.name,
            skill.meta.description,
            skill.instructions,
            context
        );
        
        Ok(prompt)
    }
    
    pub fn generate_from_experience(
        &mut self,
        task_type: &str,
        tools: &[String],
        patterns: &[String],
    ) -> crate::Result<String> {
        let name = format!("auto_{}", task_type.replace(' ', "_").to_lowercase());
        let desc = format!("自动生成的{}技能", task_type);
        let category = task_type.to_lowercase();
        
        let instructions = format!(
            r#"# {} 技能

## 推荐工具
{}

## 成功模式
{}

## 使用建议
1. 优先使用上述推荐工具
2. 遵循成功模式中的步骤
3. 根据具体情况调整执行策略
"#,
            task_type,
            tools.iter().map(|t| format!("- {}", t)).collect::<Vec<_>>().join("\n"),
            patterns.iter().map(|p| format!("- {}", p)).collect::<Vec<_>>().join("\n")
        );
        
        // 创建技能目录
        let skill_dir = self.skills_dir.join(&name);
        fs::create_dir_all(&skill_dir)?;
        
        // 写入技能文件
        let content = format!(
            "---\nname: {}\ndescription: {}\ncategory: {}\npriority: 10\nauthor: Cactus AI\n---\n\n{}",
            name, desc, category, instructions
        );
        
        let skill_path = skill_dir.join("SKILL.md");
        fs::write(&skill_path, content)?;
        
        let skill = Skill::load(&skill_path)?;
        self.skills.insert(name.clone(), skill);
        
        Ok(name)
    }
    
    pub fn update_skill(&mut self, name: &str, instructions: &str) -> crate::Result<()> {
        let skill = self.skills.get(name)
            .ok_or_else(|| crate::CactusError::Config(format!("技能 {} 不存在", name)))?;
        
        let content = format!(
            "---\nname: {}\ndescription: {}\ncategory: {}\npriority: {}\nauthor: {}\ndependencies: {:?}\n---\n\n{}",
            skill.meta.name,
            skill.meta.description,
            skill.meta.category,
            skill.meta.priority,
            skill.meta.author,
            skill.meta.dependencies,
            instructions
        );
        
        let skill_path = skill.path.clone();
        fs::write(&skill_path, content)?;
        
        let updated_skill = Skill::load(&skill_path)?;
        self.skills.insert(name.to_string(), updated_skill);
        
        Ok(())
    }
}

impl Default for SkillRegistry {
    fn default() -> Self {
        Self::new().expect("Failed to initialize skill registry")
    }
}
