use cactus::{Cli, Config, init_logging};
use std::sync::Arc;

#[tokio::main]
async fn main() {
    // 初始化日志系统
    if let Err(e) = init_logging() {
        eprintln!("日志初始化失败: {}", e);
        std::process::exit(1);
    }
    
    let config = match Config::load() {
        Ok(c) => Arc::new(c),
        Err(e) => {
            eprintln!("配置加载失败: {}", e);
            std::process::exit(1);
        }
    };
    
    let mut cli = match Cli::new(config).await {
        Ok(c) => c,
        Err(e) => {
            eprintln!("初始化失败: {}", e);
            std::process::exit(1);
        }
    };
    
    if let Err(e) = cli.run().await {
        eprintln!("运行错误: {}", e);
        std::process::exit(1);
    }
}
