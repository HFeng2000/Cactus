use crate::{CactusError, Message, Result, ToolDefinition, ChatResponse};
use crate::model::ModelClient;
use futures::Stream;
use std::pin::Pin;
use tracing::{info, debug, warn, error};

pub struct ModelRouter {
    local: ModelClient,
    cloud: Option<ModelClient>,
    fallback_enabled: bool,
}

impl ModelRouter {
    pub fn new(
        local_base_url: String,
        local_model: String,
        cloud_base_url: Option<String>,
        cloud_model: Option<String>,
        cloud_api_key: Option<String>,
        timeout_secs: u64,
        max_retries: usize,
        fallback_enabled: bool,
    ) -> Self {
        let local = ModelClient::new(
            local_base_url,
            local_model,
            None,
            timeout_secs,
            max_retries,
        );
        
        let cloud = cloud_base_url.map(|url| {
            ModelClient::new(
                url,
                cloud_model.unwrap_or_default(),
                cloud_api_key,
                timeout_secs,
                max_retries,
            )
        });
        
        Self { local, cloud, fallback_enabled }
    }
    
    pub async fn health_check(&self) -> Result<()> {
        match self.local.health_check().await {
            Ok(()) => {
                info!("本地模型服务正常 ({})", self.local.model_name());
                Ok(())
            }
            Err(e) if self.cloud.is_some() => {
                warn!("本地模型不可用: {}", e);
                info!("将使用云端模型 ({})", self.cloud.as_ref().unwrap().model_name());
                Ok(())
            }
            Err(e) => {
                error!("本地模型不可用且无云端回退: {}", e);
                Err(CactusError::ModelConnection(format!(
                    "{}\n解决建议:\n  1. 确保本地模型服务已启动\n  2. 检查配置中的 local_base_url\n  3. 或配置云端模型作为回退",
                    e
                )))
            }
        }
    }
    
    pub async fn complete(&self, messages: Vec<Message>, tools: Vec<ToolDefinition>) -> Result<ChatResponse> {
        match self.local.complete(messages.clone(), tools.clone()).await {
            Ok(response) => Ok(response),
            Err(e) if self.should_fallback(&e) => {
                if let Some(cloud) = &self.cloud {
                    warn!("本地模型失败，切换到云端模型... 错误: {}", e);
                    cloud.complete(messages, tools).await
                } else {
                    Err(e)
                }
            }
            Err(e) => Err(e),
        }
    }
    
    pub async fn complete_stream(&self, messages: Vec<Message>, tools: Vec<ToolDefinition>) -> Result<Pin<Box<dyn Stream<Item = Result<String>> + Send>>> {
        match self.local.complete_stream(messages.clone(), tools.clone()).await {
            Ok(stream) => Ok(stream),
            Err(e) if self.should_fallback(&e) => {
                if let Some(cloud) = &self.cloud {
                    warn!("本地模型失败，切换到云端模型... 错误: {}", e);
                    cloud.complete_stream(messages, tools).await
                } else {
                    Err(e)
                }
            }
            Err(e) => Err(e),
        }
    }
    
    fn should_fallback(&self, error: &CactusError) -> bool {
        self.fallback_enabled && matches!(error, 
            CactusError::ModelConnection(_) | 
            CactusError::ModelTimeout |
            CactusError::ResourceExhausted(_)
        )
    }
}
