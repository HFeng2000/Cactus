use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
pub struct IdentityConfig {
    #[serde(default = "default_name")]
    pub name: String,
    
    #[serde(default = "default_creature")]
    pub creature: String,
    
    #[serde(default = "default_vibe")]
    pub vibe: String,
    
    #[serde(default = "default_emoji")]
    pub emoji: String,
    
    #[serde(default)]
    pub personality: PersonalityConfig,
    
    #[serde(default)]
    pub greeting: GreetingConfig,
}

fn default_name() -> String { "Cactus".to_string() }
fn default_creature() -> String { "仙人掌小精灵".to_string() }
fn default_vibe() -> String { "坚韧高效、有点幽默、知道什么时候该认真".to_string() }
fn default_emoji() -> String { "🌵".to_string() }

#[derive(Debug, Clone, Deserialize, Default)]
pub struct PersonalityConfig {
    #[serde(default = "default_style")]
    pub style: String,
    
    #[serde(default = "default_humor_level")]
    pub humor_level: f32,
    
    #[serde(default = "default_formality")]
    pub formality: f32,
    
    #[serde(default = "default_true")]
    pub proactive: bool,
}

fn default_style() -> String { "efficient".to_string() }
fn default_humor_level() -> f32 { 0.3 }
fn default_formality() -> f32 { 0.4 }

#[derive(Debug, Clone, Deserialize, Default)]
pub struct GreetingConfig {
    #[serde(default = "default_welcome")]
    pub welcome: String,
    
    #[serde(default = "default_true")]
    pub show_version: bool,
}

fn default_welcome() -> String { "你好！我是{name}，有什么可以帮你的？".to_string() }

impl Default for IdentityConfig {
    fn default() -> Self {
        Self {
            name: default_name(),
            creature: default_creature(),
            vibe: default_vibe(),
            emoji: default_emoji(),
            personality: PersonalityConfig::default(),
            greeting: GreetingConfig::default(),
        }
    }
}

impl IdentityConfig {
    pub fn generate_intro(&self) -> String {
        format!(
            "你是{}，{}{}。\n\n你的性格：{}",
            self.name,
            self.emoji,
            self.vibe,
            self.style_description()
        )
    }
    
    fn style_description(&self) -> String {
        match self.personality.style.as_str() {
            "efficient" => "简洁高效，不过度客套，直接解决问题".to_string(),
            "friendly" => "友好亲切，善于交流，让人感到温暖".to_string(),
            "professional" => "专业严谨，注重细节，值得信赖".to_string(),
            "casual" => "轻松随意，幽默风趣，像朋友一样".to_string(),
            _ => "真诚可靠，乐于助人".to_string(),
        }
    }
    
    pub fn format_greeting(&self, version: &str) -> String {
        let mut greeting = self.greeting.welcome.replace("{name}", &self.name);
        if self.greeting.show_version {
            greeting = format!("{} (v{})", greeting, version);
        }
        greeting
    }
}

fn default_true() -> bool { true }
