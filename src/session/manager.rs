use crate::{CactusError, Message, Result, Role};
use chrono::{DateTime, Utc};
use deadpool_sqlite::{Config, Manager, Pool};
use rusqlite::{params, Connection};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

pub struct SessionManager {
    pool: Pool,
    current_session_id: Arc<Mutex<Option<String>>>,
}

#[derive(Debug, Clone)]
pub struct Session {
    pub id: String,
    pub name: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl SessionManager {
    pub async fn new() -> Result<Self> {
        let db_path = Self::get_db_path()?;
        if let Some(parent) = db_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        
        // 创建数据库管理器和连接池
        let config = deadpool_sqlite::Config {
            path: db_path,
            ..Default::default()
        };
        let manager = deadpool_sqlite::Manager::from_config(&config, deadpool_sqlite::Runtime::Tokio1);
        let pool = deadpool_sqlite::Pool::builder(manager)
            .max_size(5)
            .build()
            .map_err(|e| CactusError::Storage(e.to_string()))?;
        
        // 初始化数据库 schema
        let conn = pool.get().await.map_err(|e| CactusError::Storage(e.to_string()))?;
        conn.interact(|conn| {
            conn.execute_batch(r#"
            CREATE TABLE IF NOT EXISTS schema_version (version INTEGER PRIMARY KEY);
            
            CREATE TABLE IF NOT EXISTS sessions (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );
            
            CREATE TABLE IF NOT EXISTS messages (
                id TEXT PRIMARY KEY,
                session_id TEXT NOT NULL,
                role TEXT NOT NULL,
                content TEXT NOT NULL,
                timestamp TEXT NOT NULL,
                FOREIGN KEY (session_id) REFERENCES sessions(id)
            );
            
            CREATE INDEX IF NOT EXISTS idx_messages_session ON messages(session_id);
            
            INSERT OR IGNORE INTO schema_version (version) VALUES (1);
        "#).map_err(|e| CactusError::Storage(e.to_string()))
        }).await.map_err(|e| CactusError::Storage(e.to_string()))??;
        
        let manager = Self { 
            pool,
            current_session_id: Arc::new(Mutex::new(None))
        };
        
        // 自动恢复最近会话或创建新会话
        let sessions = manager.list_sessions(1).await?;
        if let Some(session) = sessions.first() {
            *manager.current_session_id.lock().unwrap() = Some(session.id.clone());
        } else {
            manager.create_session(Some("默认会话")).await?;
        }
        
        Ok(manager)
    }
    
    fn get_db_path() -> Result<PathBuf> {
        // 优先使用当前目录的 .cactus 文件夹
        if let Ok(cwd) = std::env::current_dir() {
            let local_path = cwd.join(".cactus/sessions.db");
            if let Some(parent) = local_path.parent() {
                if std::fs::create_dir_all(parent).is_ok() {
                    return Ok(local_path);
                }
            }
        }
        
        // 否则使用用户主目录
        Ok(PathBuf::from(shellexpand::tilde("~/.cactus/sessions.db").as_ref()))
    }
    
    pub async fn create_session(&self, name: Option<&str>) -> Result<String> {
        let id = uuid::Uuid::new_v4().to_string();
        let name = name.unwrap_or("新会话").to_string();
        let now = Utc::now().to_rfc3339();
        
        let conn = self.pool.get().await.map_err(|e| CactusError::Storage(e.to_string()))?;
        let id_clone = id.clone();
        let name_clone = name.clone();
        let now_clone = now.clone();
        conn.interact(move |conn| {
            conn.execute(
                "INSERT INTO sessions (id, name, created_at, updated_at) VALUES (?, ?, ?, ?)",
                params![id_clone, name_clone, now_clone, now_clone],
            ).map_err(|e| CactusError::Storage(e.to_string()))
        }).await.map_err(|e| CactusError::Storage(e.to_string()))??;
        
        *self.current_session_id.lock().unwrap() = Some(id.clone());
        Ok(id)
    }
    
    pub async fn list_sessions(&self, limit: usize) -> Result<Vec<Session>> {
        let conn = self.pool.get().await.map_err(|e| CactusError::Storage(e.to_string()))?;
        let limit_clone = limit;
        let sessions = conn.interact(move |conn| {
            let mut stmt = conn.prepare(
                "SELECT id, name, created_at, updated_at FROM sessions ORDER BY updated_at DESC LIMIT ?"
            ).map_err(|e| CactusError::Storage(e.to_string()))?;
            
            let sessions_result = stmt.query_map(params![limit_clone], |row| {
                Ok(Session {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    created_at: DateTime::parse_from_rfc3339(&row.get::<_, String>(2)?)
                        .map(|d| d.with_timezone(&Utc)).unwrap_or_else(|_| Utc::now()),
                    updated_at: DateTime::parse_from_rfc3339(&row.get::<_, String>(3)?)
                        .map(|d| d.with_timezone(&Utc)).unwrap_or_else(|_| Utc::now()),
                })
            }).map_err(|e| CactusError::Storage(e.to_string()))?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(|e| CactusError::Storage(e.to_string()));
            
            // 确保stmt在返回前被销毁
            drop(stmt);
            sessions_result
        }).await.map_err(|e| CactusError::Storage(e.to_string()))??;
        
        Ok(sessions)
    }
    
    pub async fn load_session(&self, session_id: &str) -> Result<Vec<Message>> {
        *self.current_session_id.lock().unwrap() = Some(session_id.to_string());
        
        let conn = self.pool.get().await.map_err(|e| CactusError::Storage(e.to_string()))?;
        let session_id_clone = session_id.to_string();
        let messages = conn.interact(move |conn| {
            let mut stmt = conn.prepare(
                "SELECT role, content, timestamp FROM messages WHERE session_id = ? ORDER BY timestamp ASC"
            ).map_err(|e| CactusError::Storage(e.to_string()))?;
            
            let messages_result = stmt.query_map(params![session_id_clone], |row| {
                let role_str: String = row.get(0)?;
                let role = match role_str.as_str() {
                    "user" => Role::User,
                    "assistant" => Role::Assistant,
                    "system" => Role::System,
                    "tool" => Role::Tool,
                    _ => Role::User,
                };
                Ok(Message {
                    role,
                    content: row.get(1)?,
                    timestamp: DateTime::parse_from_rfc3339(&row.get::<_, String>(2)?)
                        .map(|d| d.with_timezone(&Utc)).unwrap_or_else(|_| Utc::now()),
                })
            }).map_err(|e| CactusError::Storage(e.to_string()))?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(|e| CactusError::Storage(e.to_string()));
            
            // 确保stmt在返回前被销毁
            drop(stmt);
            messages_result
        }).await.map_err(|e| CactusError::Storage(e.to_string()))??;
        
        Ok(messages)
    }
    
    pub async fn save_message(&self, message: &Message) -> Result<()> {
        let current_id = self.current_session_id.lock().unwrap();
        let session_id = current_id.as_ref()
            .ok_or_else(|| CactusError::Storage("没有活动会话".into()))?;
        
        let id = uuid::Uuid::new_v4().to_string();
        let timestamp = message.timestamp.to_rfc3339();
        let now = Utc::now().to_rfc3339();
        
        let conn = self.pool.get().await.map_err(|e| CactusError::Storage(e.to_string()))?;
        let session_id_clone = session_id.clone();
        let id_clone = id.clone();
        let role_str = message.role.to_string();
        let content_clone = message.content.clone();
        let timestamp_clone = timestamp.clone();
        let now_clone = now.clone();
        conn.interact(move |conn| {
            conn.execute(
                "INSERT INTO messages (id, session_id, role, content, timestamp) VALUES (?, ?, ?, ?, ?)",
                params![id_clone, session_id_clone, role_str, content_clone, timestamp_clone],
            ).map_err(|e| CactusError::Storage(e.to_string()))?;
            
            conn.execute(
                "UPDATE sessions SET updated_at = ? WHERE id = ?",
                params![now_clone, session_id_clone],
            ).map_err(|e| CactusError::Storage(e.to_string()))
        }).await.map_err(|e| CactusError::Storage(e.to_string()))??;
        
        Ok(())
    }
    
    pub async fn delete_session(&self, session_id: &str) -> Result<()> {
        let conn = self.pool.get().await.map_err(|e| CactusError::Storage(e.to_string()))?;
        let session_id_clone = session_id.to_string();
        conn.interact(move |conn| {
            conn.execute("DELETE FROM messages WHERE session_id = ?", params![session_id_clone])
                .map_err(|e| CactusError::Storage(e.to_string()))?;
            conn.execute("DELETE FROM sessions WHERE id = ?", params![session_id_clone])
                .map_err(|e| CactusError::Storage(e.to_string()))
        }).await.map_err(|e| CactusError::Storage(e.to_string()))??;
        Ok(())
    }
    
    pub fn current_session_id(&self) -> Option<String> {
        self.current_session_id.lock().unwrap().clone()
    }
    
    pub fn is_valid(&self) -> bool {
        true
    }
    
    pub async fn export_current_session(&self, filename: &str) -> Result<()> {
        let current_id = self.current_session_id.lock().unwrap();
        let session_id = current_id.as_ref()
            .ok_or_else(|| CactusError::Storage("没有活动会话".into()))?;
        
        let messages = self.get_session_messages_internal(session_id).await?;
        let export_data = serde_json::to_string_pretty(&messages)
            .map_err(|e| CactusError::Storage(format!("导出序列化失败: {}", e)))?;
        
        std::fs::write(filename, export_data)?;
        Ok(())
    }
    
    pub async fn import_session(&self, filename: &str) -> Result<Vec<Message>> {
        let content = std::fs::read_to_string(filename)?;
        let messages: Vec<Message> = serde_json::from_str(&content)
            .map_err(|e| CactusError::Storage(format!("导入解析失败: {}", e)))?;
        
        let id = self.create_session(Some(&format!("导入_{}", filename))).await?;
        for msg in &messages {
            self.save_message(msg).await?;
        }
        
        Ok(messages)
    }
    
    async fn get_session_messages_internal(&self, session_id: &str) -> Result<Vec<Message>> {
        let conn = self.pool.get().await.map_err(|e| CactusError::Storage(e.to_string()))?;
        let session_id_clone = session_id.to_string();
        let messages = conn.interact(move |conn| {
            let mut stmt = conn.prepare(
                "SELECT role, content, timestamp FROM messages WHERE session_id = ? ORDER BY timestamp ASC"
            ).map_err(|e| CactusError::Storage(e.to_string()))?;
            
            let messages_result = stmt.query_map(params![session_id_clone], |row| {
                let role_str: String = row.get(0)?;
                let role = match role_str.as_str() {
                    "user" => Role::User,
                    "assistant" => Role::Assistant,
                    "system" => Role::System,
                    "tool" => Role::Tool,
                    _ => Role::User,
                };
                Ok(Message {
                    role,
                    content: row.get(1)?,
                    timestamp: DateTime::parse_from_rfc3339(&row.get::<_, String>(2)?)
                        .map(|d| d.with_timezone(&Utc)).unwrap_or_else(|_| Utc::now()),
                })
            }).map_err(|e| CactusError::Storage(e.to_string()))?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(|e| CactusError::Storage(e.to_string()));
            
            // 确保stmt在返回前被销毁
            drop(stmt);
            messages_result
        }).await.map_err(|e| CactusError::Storage(e.to_string()))??;
        
        Ok(messages)
    }
}
