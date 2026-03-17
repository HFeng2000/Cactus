use crate::{Config, ContextManager, Message, ModelRouter, Result, SessionManager, ToolExecutor, ToolRegistry, MemorySystem, SkillRegistry, HeartbeatManager, GrowthEngine};
use std::sync::Arc;
use rustyline::error::ReadlineError;
use rustyline::history::DefaultHistory;
use rustyline::Editor;
use super::thinking::{ThinkingDisplay, toggle_thinking, print_thinking_status, is_thinking_enabled};
use tracing::{info, debug, warn, error};

pub struct Cli {
    agent: Agent,
    running: bool,
    config: Arc<Config>,
}

struct Agent {
    context: ContextManager,
    model_router: ModelRouter,
    tool_registry: Arc<ToolRegistry>,
    tool_executor: ToolExecutor,
    session: SessionManager,
    memory_system: MemorySystem,
    skill_registry: SkillRegistry,
    heartbeat: HeartbeatManager,
    growth_engine: GrowthEngine,
}

impl Agent {
    async fn new(config: Arc<Config>) -> Result<Self> {
        let model_router = ModelRouter::new(
            config.model.local_base_url.clone(),
            config.model.local_model.clone(),
            config.model.cloud_base_url.clone(),
            config.model.cloud_model.clone(),
            config.model.cloud_api_key.clone(),
            config.model.timeout_secs,
            config.model.max_retries,
            config.model.fallback_to_cloud,
        );
        
        let tool_registry = Arc::new(ToolRegistry::new());
        let tool_executor = ToolExecutor::new(
            tool_registry.clone(),
            config.tools.sandbox,
            config.tools.read_only,
            config.tools.allowed_paths.clone(),
            config.tools.allowed_commands.clone(),
            config.tools.timeout,
            config.tools.max_concurrent,
        );
        
        let mut context = ContextManager::new(
            config.memory.clone(), 
            config.prompts.clone(),
            config.identity.clone(),
            config.soul.clone(),
        );
        
        let session = SessionManager::new().await?;
        
        // 初始化记忆系统
        let memory_system = MemorySystem::new()?;
        
        // 初始化技能注册表
        let skill_registry = SkillRegistry::new()?;
        
        // 初始化心跳管理器
        let heartbeat = HeartbeatManager::default();
        
        // 初始化成长引擎
        let growth_engine = GrowthEngine::new(None)?;
        
        // 加载历史消息到上下文
        if let Some(sid) = session.current_session_id() {
            if let Ok(messages) = session.load_session(&sid).await {
                for msg in messages.iter().rev().take(20) {
                    // 过滤掉系统消息，因为系统消息会在build_messages时自动添加
                    if msg.role != crate::Role::System {
                        let _ = context.add_message(msg.clone());
                    }
                }
            }
        }
        
        Ok(Self { 
            context, 
            model_router, 
            tool_registry, 
            tool_executor, 
            session,
            memory_system,
            skill_registry,
            heartbeat,
            growth_engine,
        })
    }
    
    async fn health_check(&self) -> Result<()> {
        self.model_router.health_check().await
    }
    
    async fn process_with_tools(&mut self, input: String) -> Result<String> {
        self.context.add_message(Message::user(input.clone()))?;
        
        let max_iterations = 10;
        for _ in 0..max_iterations {
            let messages = self.context.build_messages();
            let tools = self.tool_registry.get_definitions();
            let response = self.model_router.complete(messages, tools).await?;
            
            if let Some(tool_calls) = &response.choices[0].message.tool_calls {
                if !tool_calls.is_empty() {
                    println!("\n🔧 执行工具...");
                    let results = self.tool_executor.execute_all(tool_calls.clone()).await?;
                    for (id, content) in results {
                        let truncated: String = content.chars().take(100).collect();
                        println!("  ✓ {}: {}...", id, truncated);
                        self.context.add_message(Message::tool(&id, content))?;
                    }
                    continue;
                }
            }
            
            let content = response.choices[0].message.content.clone().unwrap_or_default();
            self.context.add_message(Message::assistant(content.clone()))?;
            if let Some(last_msg) = self.context.messages().last() {
                self.session.save_message(last_msg).await?;
            }
            
            // 知识提取和持久化
            if !content.is_empty() {
                // 提取关键知识点并存储到记忆系统
                if let Err(e) = self.extract_and_store_knowledge(&input, &content) {
                    warn!("知识提取失败: {}", e);
                }
            }
            
            return Ok(content);
        }
        
        Ok("达到最大迭代次数".to_string())
    }
    
    fn extract_and_store_knowledge(&mut self, user_input: &str, response: &str) -> Result<()> {
        // 简单的知识提取：识别重要信息并存储
        let knowledge_patterns = [
            ("定义", r"(.+?)是(.+?)。"),
            ("步骤", r"首先(.+?)然后(.+?)最后(.+?)。"),
            ("要点", r"关键(是|在于)(.+?)。"),
        ];
        
        for (knowledge_type, _pattern) in &knowledge_patterns {
            // 简化实现：直接存储问答对作为知识
            if response.len() > 20 && user_input.len() > 5 {
                let knowledge = format!("Q: {} | A: {}", 
                    user_input.chars().take(100).collect::<String>(),
                    response.chars().take(200).collect::<String>()
                );
                self.memory_system.add(&knowledge, 0.7)?;
                break;
            }
        }
        
        Ok(())
    }
    
    async fn process_with_tools_stream(&mut self, input: String) -> Result<String> {
        let start_time = std::time::Instant::now();
        let mut tools_called = 0;
        
        ThinkingDisplay::header("开始处理任务");
        ThinkingDisplay::thinking_process(&input);
        
        self.context.add_message(Message::user(input))?;
        
        let mut iteration = 0;
        let safety_limit = 100;
        
        loop {
            iteration += 1;
            
            ThinkingDisplay::section(&format!("迭代 {}", iteration));
            ThinkingDisplay::iteration(iteration, safety_limit);
            
            let messages = self.context.build_messages();
            ThinkingDisplay::message_count(messages.len(), 100);
            
            let tools = self.tool_registry.get_definitions();
            ThinkingDisplay::thinking_process(&format!("准备调用模型，可用工具: {} 个", tools.len()));
            
            let response = self.model_router.complete(messages, tools).await?;
            
            if let Some(tool_calls) = &response.choices[0].message.tool_calls {
                if !tool_calls.is_empty() {
                    ThinkingDisplay::section("执行工具调用");
                    ThinkingDisplay::thinking_process(&format!("检测到 {} 个工具调用", tool_calls.len()));
                    
                    if let Some(content) = &response.choices[0].message.content {
                        if !content.is_empty() {
                            println!("{}", content);
                        }
                    }
                    
                    println!("\n🔧 执行工具...");
                    let tool_start = std::time::Instant::now();
                    let results = self.tool_executor.execute_all(tool_calls.clone()).await;
                    let tool_duration = tool_start.elapsed();
                    
                    for tc in tool_calls {
                        tools_called += 1;
                        let tool_name = &tc.function.name;
                        let call_id = &tc.id;
                        ThinkingDisplay::tool_call(tool_name, call_id);
                        
                        let args = &tc.function.arguments;
                        if !args.is_empty() {
                            ThinkingDisplay::tool_args(args);
                        }
                    }
                    
                    match results {
                        Ok(results) => {
                            for (id, content) in results {
                                let success = !content.starts_with("错误") && !content.starts_with("❌");
                                let preview = content.chars().take(100).collect::<String>();
                                ThinkingDisplay::tool_result(success, &preview);
                                ThinkingDisplay::tool_timing(tool_duration.as_millis() as u64);
                                println!("  ✓ {}: {}...", id, preview);
                                self.context.add_message(Message::tool(&id, content))?;
                            }
                        }
                        Err(e) => {
                            // 将错误信息添加到上下文中，让AI模型决定如何处理
                            let error_msg = format!("工具执行错误: {}", e);
                            ThinkingDisplay::tool_result(false, &error_msg);
                            ThinkingDisplay::tool_timing(tool_duration.as_millis() as u64);
                            println!("  ✗ 工具执行错误: {}", e);
                            // 为第一个工具调用添加错误信息
                            if let Some(first_call) = tool_calls.first() {
                                self.context.add_message(Message::tool(&first_call.id, error_msg))?;
                            }
                        }
                    }
                    
                    ThinkingDisplay::thinking_process("工具执行完成，准备下一轮迭代");
                    
                    if iteration >= safety_limit {
                        ThinkingDisplay::error("安全限制", &format!("达到最大迭代次数: {}", safety_limit));
                        break;
                    }
                    
                    continue;
                }
            }
            
            let content = response.choices[0].message.content.clone().unwrap_or_default();
            
            if !content.is_empty() {
                ThinkingDisplay::section("生成响应");
                ThinkingDisplay::thinking_process(&format!("生成最终响应，长度: {} 字符", content.len()));
                println!("{}", content);
                self.context.add_message(Message::assistant(content.clone()))?;
                if let Some(last_msg) = self.context.messages().last() {
                    self.session.save_message(last_msg).await?;
                }
                
                let total_time = start_time.elapsed();
                ThinkingDisplay::summary(total_time, iteration, tools_called, true);
                ThinkingDisplay::footer();
                
                return Ok(content);
            }
            
            let finish_reason = response.choices[0].finish_reason.clone().unwrap_or_default();
            
            if finish_reason.is_empty() {
                ThinkingDisplay::thinking_process("AI判断任务已完成");
                break;
            }
        }
        
        ThinkingDisplay::footer();
        Ok("达到安全限制".to_string())
    }
    
    fn context(&self) -> &ContextManager { &self.context }
    fn context_mut(&mut self) -> &mut ContextManager { &mut self.context }
    fn session(&self) -> &SessionManager { &self.session }
    fn session_mut(&mut self) -> &mut SessionManager { &mut self.session }
    fn tools(&self) -> &ToolRegistry { &self.tool_registry }
    fn heartbeat_mut(&mut self) -> &mut HeartbeatManager { &mut self.heartbeat }
    fn memory_system_mut(&mut self) -> &mut MemorySystem { &mut self.memory_system }
    fn growth_engine(&self) -> &GrowthEngine { &self.growth_engine }
    fn growth_engine_mut(&mut self) -> &mut GrowthEngine { &mut self.growth_engine }
    fn skill_registry(&self) -> &SkillRegistry { &self.skill_registry }
    fn skill_registry_mut(&mut self) -> &mut SkillRegistry { &mut self.skill_registry }
}

const VERSION: &str = env!("CARGO_PKG_VERSION");

impl Cli {
    pub async fn new(config: Arc<Config>) -> Result<Self> {
        let agent = Agent::new(config.clone()).await?;
        Ok(Self { agent, running: true, config })
    }
    
    pub async fn run(&mut self) -> Result<()> {
        self.print_welcome();
        
        if let Err(e) = self.agent.health_check().await {
            error!("健康检查失败: {}", e);
            return Err(e);
        }
        
        let mut rl: Editor<(), DefaultHistory> = Editor::new().expect("创建编辑器失败");
        let _ = rl.load_history(&std::path::PathBuf::from(shellexpand::tilde("~/.cactus/history").as_ref()));
        
        while self.running {
            // 检查心跳任务
            self.check_heartbeat();
            
            let prompt = format!("{}> ", self.config.agent.name.to_lowercase());
            match rl.readline(&prompt) {
                Ok(line) => {
                    let _ = rl.add_history_entry(line.as_str());
                    if line.starts_with('/') {
                        self.handle_command(&line).await?;
                    } else if !line.trim().is_empty() {
                        self.handle_message(&line).await?;
                    }
                }
                Err(ReadlineError::Interrupted) => {
                    println!("\n💡 使用 /quit 或 Ctrl+D 退出");
                }
                Err(ReadlineError::Eof) => {
                    self.handle_command("/quit").await?;
                }
                Err(err) => {
                    eprintln!("错误: {:?}", err);
                    break;
                }
            }
        }
        
        let _ = rl.save_history(&std::path::PathBuf::from(shellexpand::tilde("~/.cactus/history").as_ref()));
        Ok(())
    }
    
    async fn handle_command(&mut self, cmd: &str) -> Result<()> {
        let parts: Vec<&str> = cmd.split_whitespace().collect();
        if parts.is_empty() {
            return Ok(());
        }
        
        match parts[0] {
            "/help" | "/?" | "/h" => self.print_help(),
            "/status" | "/s" => self.print_status(),
            "/think" | "/thinking" => self.toggle_thinking(),
            "/compress" | "/c" => self.compress_context(),
            "/clear" => self.clear_context(),
            "/save" => self.save_session()?,
            "/new" => self.new_session(parts.get(1).copied()).await,
            "/sessions" | "/ls" => self.list_sessions().await,
            "/load" => self.load_session(parts.get(1).copied()).await,
            "/delete" => self.delete_session(parts.get(1).copied()).await,
            "/tools" => self.list_tools(),
            "/config" => self.show_config(),
            "/version" | "/v" => self.show_version(),
            "/export" => self.export_session(parts.get(1).copied()).await,
            "/import" => self.import_session(parts.get(1).copied()).await,
            "/quit" | "/exit" | "/q" => self.quit(),
            cmd => println!("❓ 未知命令: {}. 输入 /help 查看帮助", cmd),
        }
        Ok(())
    }
    
    async fn handle_message(&mut self, input: &str) -> Result<()> {
        let resume_keywords = ["好了", "完成", "继续", "可以了", "ok", "OK", "done", "finished", "resume", "继续吧", "行", "好的", "登录好了", "登录完成"];
        let should_resume = resume_keywords.iter().any(|kw| input.trim().contains(kw));
        
        if should_resume {
            let is_waiting = crate::tools::is_waiting();
            let is_paused = crate::tools::is_paused();
            
            if is_waiting || is_paused {
                info!("[人机协作] 检测到恢复信号，继续执行...");
                crate::tools::resume();
                
                let trimmed = input.trim();
                let is_only_resume_word = resume_keywords.iter().any(|kw| trimmed == *kw);
                
                if is_only_resume_word {
                    let waiting_reason = crate::tools::get_waiting_reason()
                        .unwrap_or_else(|| "人类操作".to_string());
                    
                    let continue_msg = format!(
                        "人类操作已完成（{}）。请继续执行之前的任务，不要执行其他无关操作。",
                        waiting_reason
                    );
                    let user_msg = Message::user(continue_msg.clone());
                    self.agent.session_mut().save_message(&user_msg).await?;
                    
                    print!("🤖 ");
                    std::io::Write::flush(&mut std::io::stdout()).unwrap();
                    
                    let _ = self.agent.process_with_tools_stream(continue_msg).await;
                    return Ok(());
                }
            }
        }
        
        let user_msg = Message::user(input.to_string());
        self.agent.session_mut().save_message(&user_msg).await?;
        
        print!("🤖 ");
        std::io::Write::flush(&mut std::io::stdout()).unwrap();
        
        // 记录开始时间
        let start_time = std::time::Instant::now();
        
        // 分类任务类型（提前计算，避免借用冲突）
        let task_type = self.classify_task(input);
        
        match self.agent.process_with_tools_stream(input.to_string()).await {
            Ok(response) => {
                println!();
                self.agent.context_mut().add_message(Message::assistant(response.clone()))?;
                let last_msg = self.agent.context().messages().last().cloned();
                if let Some(msg) = last_msg {
                    self.agent.session_mut().save_message(&msg).await?;
                }
                
                // 记录成功经验
                let duration = start_time.elapsed();
                let tools_used = self.agent.context().get_recent_tools();
                
                let steps = vec![
                    crate::growth::ActionStep {
                        step_number: 1,
                        action_type: "process".to_string(),
                        tool_name: None,
                        parameters: std::collections::HashMap::new(),
                        result_summary: format!("成功处理用户请求，耗时 {:?}", duration),
                        success: true,
                        duration_ms: duration.as_millis() as u64,
                    }
                ];
                
                self.agent.growth_engine_mut().record_experience(
                    task_type.clone(),
                    input.to_string(),
                    true,
                    steps,
                    vec![],
                    None,
                    None,
                )?;
                
                // 定期学习（每10次交互学习一次）
                let stats = self.agent.growth_engine().get_stats().clone();
                if stats.total_experiences % 10 == 0 {
                    self.learn_and_grow()?;
                }
            }
            Err(e) => {
                // 记录失败经验
                let duration = start_time.elapsed();
                let steps = vec![
                    crate::growth::ActionStep {
                        step_number: 1,
                        action_type: "process".to_string(),
                        tool_name: None,
                        parameters: std::collections::HashMap::new(),
                        result_summary: format!("处理失败: {}", e),
                        success: false,
                        duration_ms: duration.as_millis() as u64,
                    }
                ];
                
                self.agent.growth_engine_mut().record_experience(
                    task_type,
                    input.to_string(),
                    false,
                    steps,
                    vec![],
                    Some(e.to_string()),
                    None,
                )?;
            }
        }
        
        Ok(())
    }
    
    fn classify_task(&self, input: &str) -> String {
        let input_lower = input.to_lowercase();
        
        if input_lower.contains("文件") || input_lower.contains("file") {
            "文件操作".to_string()
        } else if input_lower.contains("搜索") || input_lower.contains("search") {
            "信息搜索".to_string()
        } else if input_lower.contains("代码") || input_lower.contains("code") {
            "代码相关".to_string()
        } else if input_lower.contains("网页") || input_lower.contains("web") {
            "网页浏览".to_string()
        } else if input_lower.contains("分析") || input_lower.contains("analyze") {
            "数据分析".to_string()
        } else {
            "一般对话".to_string()
        }
    }
    
    fn learn_and_grow(&mut self) -> Result<()> {
        println!("\n🧠 正在学习和成长...");
        
        // 1. 先收集所有需要的数据（避免在循环中借用）
        let experiences: Vec<_> = self.agent.growth_engine_mut()
            .get_recent_experiences(100)
            .into_iter()
            .filter(|e| e.success && e.tools_used.len() >= 2)
            .cloned()
            .collect();
        
        // 2. 获取已存在的技能列表
        let existing_skills: Vec<String> = self.agent.skill_registry()
            .list()
            .iter()
            .map(|s| s.meta.name.clone())
            .collect();
        
        // 3. 生成新技能
        let mut new_skills = Vec::new();
        for exp in &experiences {
            let skill_name = format!("auto_{}", exp.task_type.replace(' ', "_").to_lowercase());
            
            if !existing_skills.contains(&skill_name) {
                let instructions = format!(
                    "# 自动学习技能\n\n## 推荐工具\n{}\n\n## 成功模式\n{}\n",
                    exp.tools_used.iter().map(|t| format!("- {}", t)).collect::<Vec<_>>().join("\n"),
                    exp.patterns.iter().map(|p| format!("- {}", p)).collect::<Vec<_>>().join("\n")
                );
                
                if self.agent.skill_registry_mut()
                    .create(&skill_name, &format!("自动学习的{}技能", exp.task_type), &instructions)
                    .is_ok() 
                {
                    new_skills.push(skill_name);
                }
            }
        }
        
        // 4. 记录到长期记忆
        if !new_skills.is_empty() {
            for skill_name in &new_skills {
                self.agent.memory_system_mut()
                    .add(&format!("学会新技能: {}", skill_name), 0.8)?;
            }
            println!("✨ 学会了新技能: {}", new_skills.join(", "));
        }
        
        // 5. 显示成长统计
        let stats = self.agent.growth_engine().get_stats();
        println!("📊 成长统计:");
        println!("  总经验数: {}", stats.total_experiences);
        println!("  成功任务: {}", stats.successful_tasks);
        println!("  已学技能: {}", stats.skills_created);
        println!("  学习模式: {}", stats.patterns_learned);
        
        Ok(())
    }
    
    fn print_welcome(&self) {
        println!(r#"
  ______                __
 / ____/  ____  __  __ / /_   ____   _____
/ /      / __ \/ / / // __ \ / __ \ / ___/
/ /___   / /_/ / /_/ // /_/ // /_/ /(__  )
\____/  / .___/\__, //_.___// .___//____/
       /_/    /____/      /_/

🌵 {} v{} - 轻量级AI智能体
━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
输入 /help 查看帮助 | /quit 退出
"#, self.config.agent.name, VERSION);
    }
    
    fn print_help(&self) {
        println!(r#"
📖 可用命令:
━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
  会话管理:
    /new [name]     创建新会话
    /sessions       列出所有会话
    /load <id>      加载会话
    /delete <id>    删除会话
    /save           保存当前会话
    /export [file]  导出会话到文件
    /import <file>  从文件导入会话

  上下文管理:
    /status         查看上下文状态
    /compress       手动压缩上下文
    /clear          清空上下文

  工具:
    /tools          列出可用工具

  系统:
    /config         显示当前配置
    /version        显示版本信息
    /help           显示此帮助
    /quit           退出程序
━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
"#);
    }
    
    fn print_status(&self) {
        let stats = self.agent.context().get_stats();
        println!("\n📊 上下文状态:");
        println!("  消息数: {}", stats.total_messages);
        println!("  估算Token: {}", stats.estimated_tokens);
        println!("  压缩次数: {}", stats.compressions);
        println!("  已移除消息: {}", stats.messages_removed);
        
        if let Some(session_id) = self.agent.session().current_session_id() {
            println!("  当前会话: {}...", &session_id[..8.min(session_id.len())]);
        }
        
        // 显示思考状态
        print_thinking_status();
    }
    
    fn toggle_thinking(&self) {
        let new_state = toggle_thinking();
        println!("\n🧠 思考信息显示已{}", if new_state { "开启 ✅" } else { "关闭 ❌" });
        
        if new_state {
            println!("\n将显示以下信息:");
            println!("  • 迭代次数和进度");
            println!("  • 消息数量和Token统计");
            println!("  • 工具调用和参数");
            println!("  • 工具执行结果和耗时");
            println!("  • AI思考过程和决策");
            println!("  • 错误信息和重试");
            println!("  • 执行摘要");
        }
    }
    
    fn compress_context(&mut self) {
        println!("🔄 压缩上下文...");
        self.agent.context_mut().compress();
        let stats = self.agent.context().get_stats();
        println!("✅ 压缩完成，当前消息数: {}", stats.total_messages);
    }
    
    fn clear_context(&mut self) {
        self.agent.context_mut().clear();
        println!("🗑️ 上下文已清空");
    }
    
    fn save_session(&mut self) -> Result<()> {
        println!("💾 会话已自动保存");
        Ok(())
    }
    
    async fn new_session(&mut self, name: Option<&str>) {
        match self.agent.session_mut().create_session(name).await {
            Ok(id) => {
                self.agent.context_mut().clear();
                println!("✨ 创建新会话: {}...", &id[..8.min(id.len())]);
            }
            Err(e) => println!("❌ 创建失败: {}", e),
        }
    }
    
    async fn list_sessions(&self) {
        match self.agent.session().list_sessions(10).await {
            Ok(sessions) => {
                println!("\n📋 最近会话:");
                if sessions.is_empty() {
                    println!("  (暂无会话)");
                } else {
                    for s in sessions {
                        let cur = if Some(&s.id) == self.agent.session().current_session_id().as_ref() {
                            " ← 当前"
                        } else {
                            ""
                        };
                        let id_short = &s.id[..8.min(s.id.len())];
                        println!("  [{}] {}{}", id_short, s.name, cur);
                    }
                }
            }
            Err(e) => println!("❌ 获取失败: {}", e),
        }
    }
    
    async fn load_session(&mut self, id: Option<&str>) {
        if let Some(id) = id {
            match self.agent.session_mut().load_session(id).await {
                Ok(msgs) => {
                    self.agent.context_mut().clear();
                    for m in msgs {
                        let _ = self.agent.context_mut().add_message(m);
                    }
                    println!("📂 已加载会话: {}", id);
                }
                Err(e) => println!("❌ 加载失败: {}", e),
            }
        } else {
            println!("💡 用法: /load <会话ID>");
        }
    }
    
    async fn delete_session(&mut self, id: Option<&str>) {
        if let Some(id) = id {
            match self.agent.session().delete_session(id).await {
                Ok(()) => println!("🗑️ 已删除会话: {}", id),
                Err(e) => println!("❌ 删除失败: {}", e),
            }
        } else {
            println!("💡 用法: /delete <会话ID>");
        }
    }
    
    fn list_tools(&self) {
        let tools = self.agent.tools().get_definitions();
        println!("\n🔧 可用工具:");
        if tools.is_empty() {
            println!("  (暂无工具)");
        } else {
            for t in tools {
                println!("  • {} - {}", t.function.name, t.function.description);
            }
        }
    }
    
    fn show_config(&self) {
        println!("\n⚙️ 当前配置:");
        println!("  智能体: {} v{}", self.config.agent.name, self.config.agent.version);
        println!("  本地模型: {}", self.config.model.local_model);
        println!("  本地服务: {}", self.config.model.local_base_url);
        if let Some(cloud) = &self.config.model.cloud_model {
            println!("  云端模型: {} (回退: {})", cloud, self.config.model.fallback_to_cloud);
        }
        println!("  最大Token: {}", self.config.memory.max_tokens);
        println!("  压缩阈值: {:.0}%", self.config.memory.compress_threshold * 100.0);
        println!("  沙箱模式: {}", if self.config.tools.sandbox { "开启" } else { "关闭" });
    }
    
    fn check_heartbeat(&mut self) {
        let actions = self.agent.heartbeat_mut().tick();
        for action in actions {
            match action.task_type.as_str() {
                "auto_save" => {
                    if let Err(e) = self.auto_save_session() {
                        eprintln!("⚠️ 自动保存失败: {}", e);
                    }
                }
                "memory_cleanup" => {
                    if let Err(e) = self.cleanup_memory() {
                        eprintln!("⚠️ 记忆清理失败: {}", e);
                    }
                }
                _ => {}
            }
        }
    }
    
    fn auto_save_session(&mut self) -> Result<()> {
        // 自动保存当前会话
        println!("💾 自动保存会话...");
        Ok(())
    }
    
    fn cleanup_memory(&mut self) -> Result<()> {
        // 清理过期记忆
        println!("🧹 清理过期记忆...");
        self.agent.memory_system_mut().consolidate()?;
        Ok(())
    }
    
    fn show_version(&self) {
        println!("\n📌 {} v{}", self.config.agent.name, VERSION);
        println!("  轻量级AI智能体框架");
        println!("  让每个人都能在自己的电脑上运行AI助手");
    }
    
    async fn export_session(&mut self, file: Option<&str>) {
        let filename = file.unwrap_or("session_export.json");
        match self.agent.session().export_current_session(filename).await {
            Ok(()) => println!("📤 已导出到: {}", filename),
            Err(e) => println!("❌ 导出失败: {}", e),
        }
    }
    
    async fn import_session(&mut self, file: Option<&str>) {
        if let Some(filename) = file {
            match self.agent.session_mut().import_session(filename).await {
                Ok(msgs) => {
                    self.agent.context_mut().clear();
                    for m in msgs {
                        let _ = self.agent.context_mut().add_message(m);
                    }
                    println!("📥 已导入会话: {}", filename);
                }
                Err(e) => println!("❌ 导入失败: {}", e),
            }
        } else {
            println!("💡 用法: /import <文件名>");
        }
    }
    
    fn quit(&mut self) {
        println!("\n👋 再见! 感谢使用 {}!", self.config.agent.name);
        self.running = false;
    }
}
