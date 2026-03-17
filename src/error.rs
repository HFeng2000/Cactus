use thiserror::Error;

#[derive(Debug, Error)]
pub enum CactusError {
    #[error("配置错误: {0}")]
    Config(String),
    
    #[error("模型调用错误: {0}")]
    Model(String),
    
    #[error("模型连接失败: {0}")]
    ModelConnection(String),
    
    #[error("模型响应超时")]
    ModelTimeout,
    
    #[error("工具执行错误: {0}")]
    Tool(String),
    
    #[error("工具执行超时: {0}")]
    ToolTimeout(String),
    
    #[error("工具被禁止: {0}")]
    ToolForbidden(String),
    
    #[error("存储错误: {0}")]
    Storage(String),
    
    #[error("IO错误: {0}")]
    Io(#[from] std::io::Error),
    
    #[error("JSON解析错误: {0}")]
    Json(#[from] serde_json::Error),
    
    #[error("HTTP错误: {0}")]
    Http(String),
    
    #[error("请求被取消")]
    Cancelled,
    
    #[error("资源不足: {0}")]
    ResourceExhausted(String),
    
    #[error("数据库错误: {0}")]
    Database(#[from] rusqlite::Error),
}

pub type Result<T> = std::result::Result<T, CactusError>;
