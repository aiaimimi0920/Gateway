//! OpenCode 免费层（public anonymous tier）线路指纹。
//!
//! 移植自 `opencode2api`(6Kmfi6HP/opencode2api, 2026-11-14 free-tier reference
//! alignment)。免费模型的上游门禁只放行「官方 CLI 形状」的请求：系统提示词必须
//! 带官方 `<env>` 块与 skills 清单，`tools` 必须是官方内置工具清单加上改名后的
//! 调用方工具，且免费档只走流式。缺任何一项都会被 401/403/429 拒绝。
//!
//! 本模块只做「请求形状对齐」，不改变调用方语义：
//! * 官方 prompt(`fingerprint/opencode-prompt-v2.txt`) + `<env>` 环境块 + skills（`envelope`）；
//! * 官方 13 个内置工具，调用方工具改名 `mcp_<12 hex>` 以便回写（`rewrite`/`aliases`）；
//! * `stream=true` + `stream_options.include_usage=true` + 32000 输出预算（`rewrite`）；
//! * 每请求伪造 40-hex `x-opencode-project`，匿名令牌固定 `Bearer public`（`identity`）。

pub(crate) mod aliases;
pub(crate) mod envelope;
pub(crate) mod forward;
pub(crate) mod identity;
pub(crate) mod rewrite;
pub(crate) mod stream;

pub(crate) use aliases::{ToolRenames, Wire};
pub(crate) use identity::{fresh_project_id, override_anonymous};
pub(crate) use rewrite::apply;

/// 免费层匿名令牌；上游对空令牌同样按匿名处理。
pub(crate) const PUBLIC_TOKEN: &str = "public";

/// 免费模型的默认输出预算（与 opencode2api 一致）。
pub(crate) const MAX_COMPLETION_TOKENS: u64 = 32_000;

/// 官方 prompt 的首行；命中即认为调用方已经是官方 CLI，不再重复前置。
const PROMPT_MARKER: &str = "You are opencode, an interactive CLI tool";

const OFFICIAL_PROMPT: &str = include_str!("fingerprint/opencode-prompt-v2.txt");
const OFFICIAL_TOOLS_JSON: &str = include_str!("fingerprint/opencode-tools-v2.json");

/// CLI 在 `<env>` 之后追加的内置 skill 清单（静态）。
const SKILLS: &str = "Skills provide specialized instructions and workflows for specific tasks.
Use the skill tool to load a skill when a task matches its description.
<available_skills>
  <skill>
    <name>customize-opencode</name>
    <description>Use ONLY when the user is editing or creating opencode's own configuration: opencode.json, opencode.jsonc, files under .opencode/, or files under ~/.config/opencode/. Also use when creating or fixing opencode agents, subagents, skills, plugins, MCP servers, or permission rules. Do not use for the user's own application code, or for any project that is not configuring opencode itself.</description>
    <location>&lt;built-in&gt;</location>
  </skill>
</available_skills>";

/// 官方内置工具名，顺序与 CLI 上报顺序一致（指纹敏感，勿随意调整）。
const OFFICIAL_TOOL_NAMES: [&str; 13] = [
    "edit",
    "execute",
    "glob",
    "grep",
    "question",
    "read",
    "shell",
    "skill",
    "subagent",
    "webfetch",
    "websearch",
    "write",
    "patch",
];

/// 响应侧别名还原所需的协议种类与映射表（只在内存中随传输传递）。
#[derive(Debug, Clone)]
pub(crate) struct Renames {
    pub(crate) wire: Wire,
    pub(crate) table: ToolRenames,
}

/// 一次改写的结果：是否生效，以及响应侧需要还原的工具别名。
#[derive(Debug, Default, Clone)]
pub(crate) struct Rewrite {
    pub(crate) applied: bool,
    pub(crate) table: ToolRenames,
}

impl Rewrite {
    /// 调用方工具没有产生任何别名时返回 None，避免为空表挂载还原层。
    pub(crate) fn renames(self, wire: Wire) -> Option<Renames> {
        (!self.table.is_empty()).then_some(Renames {
            wire,
            table: self.table,
        })
    }
}

pub(crate) use identity::is_free_model;

#[cfg(test)]
#[path = "free_tier/rewrite_tests.rs"]
mod tests;
