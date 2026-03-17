# Cactus 智能体框架

Cactus 是一个轻量级的AI智能体框架，专注于本地优先、云端回退的模型策略，提供丰富的工具和技能系统，支持AI自我总结、学习和成长。

## 核心特性

- **身份定义系统**：可配置的智能体身份和性格
- **三层记忆系统**：工作记忆、日常记忆、长期记忆
- **心跳机制**：自动保存会话、清理过期记忆
- **浏览器自动化**：支持网页抓取、快照和交互
- **工具系统**：丰富的工具集，支持脚本编写和执行
- **技能系统**：可扩展的技能注册和执行机制
- **成长系统**：AI自我总结、学习和成长能力
- **配置驱动**：所有功能可通过配置文件调整

## 项目结构

```
Cactus/
├── src/                # 源代码
│   ├── cli/            # 命令行界面
│   ├── config/         # 配置系统
│   ├── context/        # 上下文管理
│   ├── growth/         # AI成长系统
│   ├── heartbeat/      # 心跳机制
│   ├── memory/         # 记忆系统
│   ├── message/        # 消息处理
│   ├── model/          # 模型客户端
│   ├── permission/     # 权限管理
│   ├── session/        # 会话管理
│   ├── skills/         # 技能系统
│   ├── tools/          # 工具系统
│   ├── error.rs        # 错误定义
│   ├── lib.rs          # 库入口
│   └── main.rs         # 主入口
├── examples/           # 示例代码
├── .cactus/            # 数据目录
│   ├── growth/         # 成长数据
│   ├── memory/         # 记忆数据
│   ├── skills/         # 技能数据
│   └── sessions.db     # 会话数据库
├── Cargo.toml          # 项目配置
├── cactus.toml         # 智能体配置
├── cactus.toml.example # 配置示例
├── DEVELOPMENT_LOG.md  # 开发日志
├── optimization_tasks.md # 优化任务
└── README.md           # 项目说明
```

## 安装

### 前提条件

- Rust 1.70+ 
- Chrome 浏览器（用于浏览器自动化工具）

### 安装步骤

1. 克隆项目：

```bash
git clone https://github.com/yourusername/cactus.git
cd cactus
```

2. 构建项目：

```bash
cargo build --release
```

3. 配置智能体：

```bash
cp cactus.toml.example cactus.toml
# 编辑 cactus.toml 配置文件
```

4. 运行智能体：

```bash
cargo run --release
```

## 配置说明

### 身份定义

```toml
[identity]
name = "Cactus"
creature = "仙人掌小精灵"
vibe = "坚韧高效、有点幽默、知道什么时候该认真"
emoji = "🌵"

[identity.personality]
style = "efficient"  # efficient, friendly, professional, casual
humor_level = 0.3
formality = 0.4
proactive = true

[identity.greeting]
welcome = "你好！我是{name}，有什么可以帮你的？"
show_version = true
```

### 行为准则

```toml
[soul.principles]
be_genuinely_helpful = true
have_opinions = true
be_resourceful_first = true
earn_trust = true

[soul.boundaries]
private_stays_private = true
ask_before_external = true
no_half_baked_replies = true

[soul.red_lines]
no_exfiltrate_data = true
no_destructive_without_ask = true
prefer_trash_over_rm = true

[soul.interaction]
max_tool_iterations = 10
avoid_repetition = true
summarize_promptly = true
```

### 模型配置

```toml
[model]
local_base_url = "http://127.0.0.1:8000/v1"
local_model = "Qwen3.5-9B-MLX-4bit"
fallback_to_cloud = true
```

### 记忆配置

```toml
[memory]
max_tokens = 4096
auto_compress = true
compress_threshold = 0.8
```

### 心跳配置

```toml
[heartbeat]
enabled = true
interval_minutes = 30

[[heartbeat.tasks]]
type = "auto_save"
description = "自动保存会话"
interval_hours = 1

[[heartbeat.tasks]]
type = "memory_cleanup"
description = "清理过期记忆"
interval_hours = 24
```

## 工具系统

Cactus 提供了丰富的工具，包括：

### 核心工具

| 工具名称 | 功能 | 参数 |
|---------|------|------|
| `web_fetch` | 获取网页内容 | url, headers, timeout |
| `web_search` | 搜索网络 | query, count, lang |
| `browser_fetch` | 使用无头浏览器获取网页 | url, wait_time, extract |
| `browser_snapshot` | 获取页面快照 | url, wait_time |
| `browser_act` | 网页交互操作 | url, action, selector, value |
| `script` | 编写和执行脚本 | code, language, execute |
| `read` | 读取文件 | path |
| `write` | 写入文件 | path, content, append |
| `list_files` | 列出目录文件 | path, pattern |
| `execute` | 执行命令 | command, cwd, timeout |

### 自定义工具

您可以通过实现 `Tool` trait 来添加自定义工具：

```rust
use cactus::tools::Tool;

struct MyTool;

impl Tool for MyTool {
    fn name(&self) -> &str { "my_tool" }
    fn description(&self) -> &str { "我的自定义工具" }
    fn parameters(&self) -> serde_json::Value {
        // 定义参数 schema
    }
    fn execute(&self, args: serde_json::Value, sandbox: &Sandbox) -> Pin<Box<dyn Future<Output = Result<String>> + Send>> {
        // 实现工具逻辑
    }
}
```

## 技能系统

Cactus 的技能系统允许您定义和管理各种技能：

### 技能注册

```rust
use cactus::skills::Skill;

struct MySkill;

impl Skill for MySkill {
    fn name(&self) -> &str { "my_skill" }
    fn description(&self) -> &str { "我的技能" }
    fn execute(&self, context: &Context) -> Result<String> {
        // 实现技能逻辑
    }
}
```

### 技能目录

技能存储在 `.cactus/skills/` 目录中，每个技能都有自己的目录和 `SKILL.md` 文件。

## 成长系统

Cactus 的成长系统允许AI通过经验学习和自我改进：

### 经验记录

AI会记录每次交互的经验，包括：
- 任务类型
- 输入内容
- 执行步骤
- 结果
- 错误信息

### 学习周期

AI会定期分析经验，识别模式，改进技能，并更新知识存储。

## 命令行界面

### 基本命令

- `/help` - 显示帮助信息
- `/tools` - 列出可用工具
- `/config` - 显示配置信息
- `/version` - 显示版本信息
- `/export [path]` - 导出会话
- `/import [path]` - 导入会话
- `/quit` - 退出程序

### 示例对话

```
cactus>
🤖 你好！我是Cactus，有什么可以帮你的？

cactus> 帮我搜索一下 Rust 语言的最新特性
🤖 好的，我来帮你搜索 Rust 语言的最新特性。

🔧 执行工具...
  ✓ toolu_01: [
  {
    "title": "Rust 1.70.0 发布",
    "snippet": "Rust 1.70.0 发布，带来了许多新特性和改进...",
    "url": "https://blog.rust-lang.org/2023/06/01/Rust-1.70.0.html"
  }
]

Rust 1.70.0 带来了许多新特性，包括...
```

## 开发指南

### 项目结构

Cactus 采用模块化设计，每个模块都有明确的职责：

- **config** - 配置管理
- **context** - 上下文管理
- **growth** - AI成长系统
- **heartbeat** - 心跳机制
- **memory** - 记忆系统
- **model** - 模型客户端
- **session** - 会话管理
- **skills** - 技能系统
- **tools** - 工具系统

### 贡献

欢迎贡献代码、报告问题或提出建议！

1. Fork 项目
2. 创建特性分支
3. 提交更改
4. 推送到分支
5. 创建 Pull Request

## 许可证

MIT License

## 联系方式

- 项目主页：https://github.com/yourusername/cactus
- 问题反馈：https://github.com/yourusername/cactus/issues

---

*最后更新: 2026-03-17*