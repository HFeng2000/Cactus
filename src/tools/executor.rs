use crate::{CactusError, Result, ToolCallResponse, ToolRegistry};
use crate::tools::Sandbox;
use crate::tools::knowledge::{Knowledge, KnowledgeExtractor};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Semaphore;

pub struct ToolExecutor {
    registry: Arc<ToolRegistry>,
    sandbox: Sandbox,
    timeout: Duration,
    semaphore: Arc<Semaphore>,
    knowledge_extractor: KnowledgeExtractor,
}

pub struct ExecutionResult {
    pub tool_id: String,
    pub content: String,
    pub knowledge: Option<Knowledge>,
}

impl ToolExecutor {
    pub fn new(
        registry: Arc<ToolRegistry>,
        sandbox_enabled: bool,
        read_only: bool,
        allowed_paths: Vec<String>,
        allowed_commands: Vec<String>,
        timeout_secs: u64,
        max_concurrent: usize,
    ) -> Self {
        Self {
            registry,
            sandbox: Sandbox::new(sandbox_enabled, read_only, allowed_paths, allowed_commands),
            timeout: Duration::from_secs(timeout_secs),
            semaphore: Arc::new(Semaphore::new(max_concurrent)),
            knowledge_extractor: KnowledgeExtractor::new(),
        }
    }
    
    pub async fn execute_all(&self, tool_calls: Vec<ToolCallResponse>) -> Result<Vec<(String, String)>> {
        let mut handles = Vec::new();
        
        for tc in tool_calls {
            let permit = self.semaphore.clone().acquire_owned().await
                .map_err(|e| CactusError::ResourceExhausted(e.to_string()))?;
            
            let registry = self.registry.clone();
            let sandbox = self.sandbox.clone();
            let timeout = self.timeout;
            
            let handle = tokio::spawn(async move {
                let _permit = permit;
                let result = tokio::time::timeout(timeout, async {
                    let args: serde_json::Value = serde_json::from_str(&tc.function.arguments)?;
                    let handler = registry.get_handler(&tc.function.name)
                        .ok_or_else(|| CactusError::Tool(format!("未知工具: {}", tc.function.name)))?;
                    handler.execute(args, &sandbox).await
                }).await;
                
                match result {
                    Ok(Ok(content)) => Ok((tc.id.clone(), content)),
                    Ok(Err(e)) => Err(e),
                    Err(_) => Err(CactusError::ToolTimeout(tc.function.name.clone())),
                }
            });
            
            handles.push(handle);
        }
        
        let mut results = Vec::new();
        for handle in handles {
            results.push(handle.await.map_err(|e| CactusError::Tool(e.to_string()))??);
        }
        
        Ok(results)
    }
    
    pub async fn execute_with_knowledge(&self, tool_calls: Vec<ToolCallResponse>) -> Result<Vec<ExecutionResult>> {
        let results = self.execute_all(tool_calls).await?;
        
        let mut execution_results = Vec::new();
        for (tool_id, content) in results {
            let knowledge = self.knowledge_extractor.extract_knowledge("tool", &content);
            execution_results.push(ExecutionResult {
                tool_id,
                content,
                knowledge,
            });
        }
        
        Ok(execution_results)
    }
    
    pub fn is_valid(&self) -> bool {
        true
    }
}
