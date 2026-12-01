//! 协议形状标记：OpenAI 族工具用 `function` 包裹，Anthropic Messages 用扁平工具定义。
//!
//! 只用于请求体改写（`rewrite`）与官方工具渲染（`envelope`）之间的类型区分。

/// 请求体的工具定义形状。
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum ToolShape {
    OpenAi,
    Anthropic,
}
