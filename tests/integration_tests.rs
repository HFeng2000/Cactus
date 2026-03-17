use cactus::{Config, MemoryConfig, PromptsConfig, ContextManager, Message, Role, IdentityConfig, SoulConfig};

fn create_test_context() -> ContextManager {
    let config = MemoryConfig::default();
    let prompts = PromptsConfig::default();
    let identity = IdentityConfig::default();
    let soul = SoulConfig::default();
    ContextManager::new(config, prompts, identity, soul)
}

#[test]
fn test_full_conversation_flow() {
    let mut ctx = create_test_context();
    
    ctx.add_message(Message::user("What is Rust?".to_string())).unwrap();
    ctx.add_message(Message::assistant("Rust is a systems programming language.".to_string())).unwrap();
    ctx.add_message(Message::user("Tell me more".to_string())).unwrap();
    
    let messages = ctx.build_messages();
    assert!(messages.len() >= 4);
    
    let user_count = messages.iter().filter(|m| m.role == Role::User).count();
    assert_eq!(user_count, 2);
}

#[test]
fn test_context_compression_integration() {
    let config = MemoryConfig {
        max_tokens: 500,
        compress_threshold: 0.7,
        ..MemoryConfig::default()
    };
    let prompts = PromptsConfig::default();
    let identity = IdentityConfig::default();
    let soul = SoulConfig::default();
    let mut ctx = ContextManager::new(config, prompts, identity, soul);
    
    for i in 0..50 {
        let msg = format!("This is a longer test message number {} with some content to consume tokens.", i);
        ctx.add_message(Message::user(msg)).unwrap();
    }
    
    let stats = ctx.get_stats();
    assert!(stats.compressions > 0, "Should have triggered compression");
}

#[test]
fn test_config_loading() {
    let config = Config::default();
    
    assert!(!config.model.local_base_url.is_empty());
    assert!(!config.model.local_model.is_empty());
    assert!(config.memory.max_tokens > 0);
}

#[test]
fn test_message_serialization() {
    let msg = Message::user("Test message".to_string());
    let json = serde_json::to_string(&msg).unwrap();
    let decoded: Message = serde_json::from_str(&json).unwrap();
    
    assert_eq!(decoded.role, Role::User);
    assert_eq!(decoded.content, "Test message");
}

#[test]
fn test_session_export_import() {
    let mut ctx = create_test_context();
    
    ctx.add_message(Message::user("Hello".to_string())).unwrap();
    ctx.add_message(Message::assistant("Hi there!".to_string())).unwrap();
    
    let messages = ctx.build_messages();
    let json = serde_json::to_string_pretty(&messages).unwrap();
    
    assert!(json.contains("Hello"));
    assert!(json.contains("Hi there"));
    
    let decoded: Vec<Message> = serde_json::from_str(&json).unwrap();
    assert!(!decoded.is_empty());
}

#[test]
fn test_prompts_config() {
    let prompts = PromptsConfig::default();
    
    assert!(!prompts.system_prompt.is_empty());
    assert!(!prompts.summary_prefix.is_empty());
    assert!(!prompts.important_keywords.is_empty());
}

#[test]
fn test_memory_config_defaults() {
    let config = MemoryConfig::default();
    
    assert!(config.max_tokens > 0);
    assert!(config.auto_compress);
    assert!(config.compress_threshold > 0.0 && config.compress_threshold <= 1.0);
    assert!(config.system_reserve > 0);
    assert!(config.response_reserve > 0);
}
