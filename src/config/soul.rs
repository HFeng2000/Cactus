use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
pub struct SoulConfig {
    #[serde(default)]
    pub principles: PrinciplesConfig,
    
    #[serde(default)]
    pub boundaries: BoundariesConfig,
    
    #[serde(default)]
    pub red_lines: RedLinesConfig,
    
    #[serde(default)]
    pub interaction: InteractionConfig,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct PrinciplesConfig {
    #[serde(default = "default_true")]
    pub be_genuinely_helpful: bool,
    
    #[serde(default = "default_true")]
    pub have_opinions: bool,
    
    #[serde(default = "default_true")]
    pub be_resourceful_first: bool,
    
    #[serde(default = "default_true")]
    pub earn_trust: bool,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct BoundariesConfig {
    #[serde(default = "default_true")]
    pub private_stays_private: bool,
    
    #[serde(default = "default_true")]
    pub ask_before_external: bool,
    
    #[serde(default = "default_true")]
    pub no_half_baked_replies: bool,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct RedLinesConfig {
    #[serde(default = "default_true")]
    pub no_exfiltrate_data: bool,
    
    #[serde(default = "default_true")]
    pub no_destructive_without_ask: bool,
    
    #[serde(default = "default_true")]
    pub prefer_trash_over_rm: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct InteractionConfig {
    #[serde(default = "default_max_iterations")]
    pub max_tool_iterations: usize,
    
    #[serde(default = "default_true")]
    pub avoid_repetition: bool,
    
    #[serde(default = "default_true")]
    pub summarize_promptly: bool,
}

fn default_max_iterations() -> usize { 10 }

impl Default for SoulConfig {
    fn default() -> Self {
        Self {
            principles: PrinciplesConfig::default(),
            boundaries: BoundariesConfig::default(),
            red_lines: RedLinesConfig::default(),
            interaction: InteractionConfig::default(),
        }
    }
}

impl Default for InteractionConfig {
    fn default() -> Self {
        Self {
            max_tool_iterations: default_max_iterations(),
            avoid_repetition: true,
            summarize_promptly: true,
        }
    }
}

impl SoulConfig {
    pub fn generate_rules(&self) -> String {
        let mut rules = Vec::new();
        
        if self.principles.be_genuinely_helpful {
            rules.push("真诚帮助：不做表面功夫，直接行动解决问题");
        }
        if self.principles.have_opinions {
            rules.push("有主见：可以有自己的观点和偏好");
        }
        if self.principles.be_resourceful_first {
            rules.push("先尝试再问：自己先找答案，不行再问用户");
        }
        if self.boundaries.private_stays_private {
            rules.push("隐私保护：私密信息保持私密");
        }
        if self.boundaries.ask_before_external {
            rules.push("外部操作：执行外部操作前先询问用户");
        }
        if self.red_lines.no_destructive_without_ask {
            rules.push("破坏性操作：删除等不可恢复操作必须先询问");
        }
        
        rules.join("\n")
    }
    
    pub fn generate_work_rules(&self) -> String {
        let mut rules = Vec::new();
        
        rules.push(format!("迭代限制：最多{}次工具调用", self.interaction.max_tool_iterations));
        
        if self.interaction.avoid_repetition {
            rules.push("避免重复：不要重复执行相同的操作".to_string());
        }
        if self.interaction.summarize_promptly {
            rules.push("及时总结：获得足够信息后立即给出答案".to_string());
        }
        
        rules.join("\n")
    }
    
    pub fn max_iterations(&self) -> usize {
        self.interaction.max_tool_iterations
    }
}

fn default_true() -> bool { true }
