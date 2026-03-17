#[cfg(test)]
mod tests {
    use crate::{SessionManager, Session, Message, Role};
    use tempfile::tempdir;
    use std::env;
    use tokio;
    
    #[tokio::test]
    async fn test_session_manager_creation() {
        // 创建临时目录
        let temp_dir = tempdir().unwrap();
        
        // 创建.cactus目录
        let cactus_dir = temp_dir.path().join(".cactus");
        std::fs::create_dir_all(&cactus_dir).unwrap();
        
        // 确保目录存在且可写
        assert!(cactus_dir.exists());
        assert!(cactus_dir.is_dir());
        
        // 设置当前目录为临时目录
        env::set_current_dir(temp_dir.path()).unwrap();
        
        let manager = SessionManager::new().await.unwrap();
        assert!(manager.is_valid());
    }
    
    #[tokio::test]
    async fn test_session_creation() {
        // 创建临时目录
        let temp_dir = tempdir().unwrap();
        
        // 创建.cactus目录
        let cactus_dir = temp_dir.path().join(".cactus");
        std::fs::create_dir_all(&cactus_dir).unwrap();
        
        // 确保目录存在且可写
        assert!(cactus_dir.exists());
        assert!(cactus_dir.is_dir());
        
        // 设置当前目录为临时目录
        env::set_current_dir(temp_dir.path()).unwrap();
        
        let mut manager = SessionManager::new().await.unwrap();
        let session_id = manager.create_session(Some("test_session")).await.unwrap();
        assert!(!session_id.is_empty());
    }
    
    #[tokio::test]
    async fn test_session_listing() {
        // 创建临时目录
        let temp_dir = tempdir().unwrap();
        
        // 创建.cactus目录
        let cactus_dir = temp_dir.path().join(".cactus");
        std::fs::create_dir_all(&cactus_dir).unwrap();
        
        // 确保目录存在且可写
        assert!(cactus_dir.exists());
        assert!(cactus_dir.is_dir());
        
        // 设置当前目录为临时目录
        env::set_current_dir(temp_dir.path()).unwrap();
        
        let manager = SessionManager::new().await.unwrap();
        let sessions = manager.list_sessions(10).await.unwrap();
        assert!(!sessions.is_empty());
    }
    
    #[tokio::test]
    async fn test_message_saving() {
        // 创建临时目录
        let temp_dir = tempdir().unwrap();
        
        // 创建.cactus目录
        let cactus_dir = temp_dir.path().join(".cactus");
        std::fs::create_dir_all(&cactus_dir).unwrap();
        
        // 确保目录存在且可写
        assert!(cactus_dir.exists());
        assert!(cactus_dir.is_dir());
        
        // 设置当前目录为临时目录
        env::set_current_dir(temp_dir.path()).unwrap();
        
        let mut manager = SessionManager::new().await.unwrap();
        let session_id = manager.create_session(Some("test_session")).await.unwrap();
        
        let message = Message::user("Test message".to_string());
        manager.save_message(&message).await.unwrap();
        
        let messages = manager.load_session(&session_id).await.unwrap();
        assert!(!messages.is_empty());
    }
    
    #[tokio::test]
    async fn test_session_deletion() {
        // 创建临时目录
        let temp_dir = tempdir().unwrap();
        
        // 创建.cactus目录
        let cactus_dir = temp_dir.path().join(".cactus");
        std::fs::create_dir_all(&cactus_dir).unwrap();
        
        // 确保目录存在且可写
        assert!(cactus_dir.exists());
        assert!(cactus_dir.is_dir());
        
        // 设置当前目录为临时目录
        env::set_current_dir(temp_dir.path()).unwrap();
        
        let mut manager = SessionManager::new().await.unwrap();
        let session_id = manager.create_session(Some("test_session")).await.unwrap();
        
        manager.delete_session(&session_id).await.unwrap();
        let sessions = manager.list_sessions(10).await.unwrap();
        let session_exists = sessions.iter().any(|s| s.id == session_id);
        assert!(!session_exists);
    }
}
