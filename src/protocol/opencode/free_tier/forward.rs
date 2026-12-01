//! 三种端点的工具定义各有独立 wire 形状，不能按 OpenAI 协议族合并。
//!
//! 只用于请求体改写（`rewrite`）与官方工具渲染（`envelope`）之间的类型区分。

/// 请求体的工具定义形状。
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum ToolShape {
    Chat,
    Responses,
    Messages,
}
