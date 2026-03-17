#[cfg(test)]
mod tests {
    use crate::{Message, Role, ContextManager, MemoryConfig, PromptsConfig};
    use chrono::Utc;

    #[test]
    fn test_message_creation() {
        let user_msg = Message::user("Hello".to_string());
        assert_eq!(user_msg.role, Role::User);
        assert_eq!(user_msg.content, "Hello");
        
        let assistant_msg = Message::assistant("Hi there".to_string());
        assert_eq!(assistant_msg.role, Role::Assistant);
        assert_eq!(assistant_msg.content, "Hi there");
        
        let system_msg = Message::system("System prompt".to_string());
        assert_eq!(system_msg.role, Role::System);
    }

    #[test]
    fn test_message_token_estimation() {
        let msg = Message::user("Hello world".to_string());
        let tokens = msg.estimate_tokens();
        assert!(tokens > 0);
        
        let chinese_msg = Message::user("你好世界".to_string());
        let chinese_tokens = chinese_msg.estimate_tokens();
        assert!(chinese_tokens > 0);
    }

    #[test]
    fn test_role_display() {
        assert_eq!(format!("{}", Role::User), "user");
        assert_eq!(format!("{}", Role::Assistant), "assistant");
        assert_eq!(format!("{}", Role::System), "system");
        assert_eq!(format!("{}", Role::Tool), "tool");
    }

    #[test]
    fn test_context_manager_creation() {
        let config = MemoryConfig::default();
        let prompts = PromptsConfig::default();
        let ctx = ContextManager::new(config, prompts);
        
        let stats = ctx.get_stats();
        assert_eq!(stats.total_messages, 0);
        assert_eq!(stats.estimated_tokens, 0);
    }

    #[test]
    fn test_context_manager_add_message() {
        let config = MemoryConfig::default();
        let prompts = PromptsConfig::default();
        let mut ctx = ContextManager::new(config, prompts);
        
        ctx.add_message(Message::user("Test".to_string())).unwrap();
        
        let stats = ctx.get_stats();
        assert_eq!(stats.total_messages, 1);
        assert!(stats.estimated_tokens > 0);
    }

    #[test]
    fn test_context_manager_build_messages() {
        let config = MemoryConfig::default();
        let prompts = PromptsConfig::default();
        let mut ctx = ContextManager::new(config, prompts);
        
        ctx.add_message(Message::user("Hello".to_string())).unwrap();
        
        let messages = ctx.build_messages();
        assert!(messages.len() >= 2);
        assert_eq!(messages[0].role, Role::System);
    }

    #[test]
    fn test_context_manager_clear() {
        let config = MemoryConfig::default();
        let prompts = PromptsConfig::default();
        let mut ctx = ContextManager::new(config, prompts);
        
        ctx.add_message(Message::user("Test".to_string())).unwrap();
        ctx.clear();
        
        let stats = ctx.get_stats();
        assert_eq!(stats.total_messages, 0);
    }

    #[test]
    fn test_context_manager_compress() {
        let config = MemoryConfig {
            max_tokens: 1000,
            compress: crate::config::CompressConfig {
                keep_messages: 2,
                ..Default::default()
            },
            ..Default::default()
        };
        let prompts = PromptsConfig::default();
        let mut ctx = ContextManager::new(config, prompts);
        
        for i in 0..15 {
            ctx.add_message(Message::user(format!("Message {}", i))).unwrap();
        }
        
        ctx.compress();
        
        let stats = ctx.get_stats();
        assert!(stats.compressions > 0);
        assert!(stats.messages_removed > 0);
    }
}
