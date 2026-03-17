#[cfg(test)]
mod tests {
    use crate::{ToolRegistry, ToolExecutor, Config};
    use crate::tools::Sandbox;
    use std::sync::Arc;
    
    #[test]
    fn test_tool_registry_creation() {
        let registry = ToolRegistry::new();
        let tools = registry.get_definitions();
        assert!(!tools.is_empty());
    }
    
    #[test]
    fn test_tool_executor_creation() {
        let config = Arc::new(Config::default());
        let registry = Arc::new(ToolRegistry::new());
        let executor = ToolExecutor::new(
            registry,
            config.tools.sandbox,
            config.tools.read_only,
            config.tools.allowed_paths.clone(),
            config.tools.allowed_commands.clone(),
            config.tools.timeout,
            config.tools.max_concurrent,
        );
        assert!(executor.is_valid());
    }
    
    #[test]
    fn test_sandbox_path_check() {
        // 创建临时目录并设置为当前目录
        let temp_dir = tempfile::tempdir().unwrap();
        std::env::set_current_dir(temp_dir.path()).unwrap();
        
        let sandbox = Sandbox::new(
            true,
            false,
            vec![".".to_string()],
            vec!["ls".to_string()]
        );
        
        // 测试合法路径
        let valid_path = std::path::Path::new(".");
        assert!(sandbox.check_path(valid_path, false).is_ok());
        
        // 测试路径遍历攻击
        let traversal_path = std::path::Path::new("../etc/passwd");
        assert!(sandbox.check_path(traversal_path, false).is_err());
    }
}
