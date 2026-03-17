#[cfg(test)]
mod tests {
    use crate::{Message, Role, ContextManager, MemoryConfig, PromptsConfig, IdentityConfig, SoulConfig};
    
    fn create_test_context() -> ContextManager {
        let config = MemoryConfig::default();
        let prompts = PromptsConfig::default();
        let identity = IdentityConfig::default();
        let soul = SoulConfig::default();
        ContextManager::new(config, prompts, identity, soul)
    }
    
    #[test]
    fn test_message_creation() {
        let user_msg = Message::user("Hello".to_string());
        assert_eq!(user_msg.role, Role::User);
        assert_eq!(user_msg.content, "Hello");
        
        let assistant_msg = Message::assistant("Hi there".to_string());
        assert_eq!(assistant_msg.role, Role::Assistant);
        assert_eq!(assistant_msg.content, "Hi there");
        
        let system_msg = Message::system("You are helpful".to_string());
        assert_eq!(system_msg.role, Role::System);
        assert_eq!(system_msg.content, "You are helpful");
    }
    
    #[test]
    fn test_role_display() {
        assert_eq!(format!("{}", Role::User), "user");
        assert_eq!(format!("{}", Role::Assistant), "assistant");
        assert_eq!(format!("{}", Role::System), "system");
        assert_eq!(format!("{}", Role::Tool), "tool");
    }
    
    #[test]
    fn test_role_from_str() {
        use std::str::FromStr;
        
        assert_eq!(Role::from_str("user").unwrap(), Role::User);
        assert_eq!(Role::from_str("assistant").unwrap(), Role::Assistant);
        assert_eq!(Role::from_str("system").unwrap(), Role::System);
        assert_eq!(Role::from_str("tool").unwrap(), Role::Tool);
        assert!(Role::from_str("unknown").is_err());
    }
    
    #[test]
    fn test_message_token_estimation() {
        let english_msg = Message::user("Hello world".to_string());
        let english_tokens = english_msg.estimate_tokens();
        assert!(english_tokens > 0);
        
        let chinese_msg = Message::user("你好世界".to_string());
        let chinese_tokens = chinese_msg.estimate_tokens();
        assert!(chinese_tokens > 0);
        assert!(chinese_tokens > english_tokens);
    }
    
    #[test]
    fn test_context_manager_creation() {
        let ctx = create_test_context();
        
        let stats = ctx.get_stats();
        assert_eq!(stats.total_messages, 0);
        assert_eq!(stats.estimated_tokens, 0);
    }
    
    #[test]
    fn test_context_manager_add_message() {
        let mut ctx = create_test_context();
        
        ctx.add_message(Message::user("Test".to_string())).unwrap();
        
        let stats = ctx.get_stats();
        assert_eq!(stats.total_messages, 1);
        assert!(stats.estimated_tokens > 0);
    }
    
    #[test]
    fn test_context_manager_build_messages() {
        let mut ctx = create_test_context();
        
        ctx.add_message(Message::user("Hello".to_string())).unwrap();
        
        let messages = ctx.build_messages();
        assert!(messages.len() >= 2);
        assert_eq!(messages[0].role, Role::System);
    }
    
    #[test]
    fn test_context_manager_clear() {
        let mut ctx = create_test_context();
        
        ctx.add_message(Message::user("Test".to_string())).unwrap();
        ctx.clear();
        
        let stats = ctx.get_stats();
        assert_eq!(stats.total_messages, 0);
    }
    
    #[test]
    fn test_context_manager_compress() {
        let config = MemoryConfig {
            max_tokens: 1000,
            ..MemoryConfig::default()
        };
        let prompts = PromptsConfig::default();
        let identity = IdentityConfig::default();
        let soul = SoulConfig::default();
        let mut ctx = ContextManager::new(config, prompts, identity, soul);
        
        for i in 0..20 {
            ctx.add_message(Message::user(format!("Message number {}", i))).unwrap();
        }
        
        ctx.compress();
        
        let stats = ctx.get_stats();
        assert!(stats.compressions > 0);
        assert!(stats.messages_removed > 0);
    }
}
