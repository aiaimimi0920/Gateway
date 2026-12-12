# Gemini API：官方图像编辑扩展

状态：**已实现未实测**。此处只指 `gemini-nano-banana-3` 的图像编辑，不以 Gemini 聊天、
AI Studio 网页或其他生图模型的验收推断能力。参考 [Google 图像 API](https://ai.google.dev/gemini-api/docs/image-generation)。

## 调用与边界

- 按现有规则鉴权并显式配置官方 API Key、模型和协议准入。需要 `line-aistudio-official`，
  官方直连 `https://generativelanguage.googleapis.com/v1beta` 及 `x-goog-api-key`；
  不新增默认账号、目录条目、价格或配额，不接受替换模型、凭据覆盖或改走网页。
- 入口 `POST /v1/images/edits`，仅限 JSON 扩展。传 `model`、`response_format: "b64_json"`、
  `image_operation`、`prompt` 和 `images`。每项是 `mime_type: "image/png"` 与
  `base64`；主图在首位，最多四张按序参考图。只允许 `mask` 操作额外携带同尺寸的
  `mask` 图片字段；透明表示编辑、不透明表示保留，适配时转换成白改黑留的二值 PNG。
  不把蒙版当参考图，不接受带扩展的 multipart。未带扩展的普通请求不使用本协议。
- 上游仅一次 `POST /v1beta/interactions`，`Api-Revision: 2026-05-20`，`store: false`。
  请求体不可克隆；不重定向、不自动重放、不回退。
  请求仍受现有账号、预算、队列及超时约束。复杂拆层可能耗时数分钟；超时不等于上游没有执行。
  控制端或日志不得保存图片、完整指令、密钥或上游错误正文。

| 操作 | 结果与判据 |
| --- | --- |
| `edit` / `reference` | 一张编辑图；后者至少一张有序参考图 |
| `mask` | 同画布编辑图，允许额外参考图；调用方还须在本地还原选区外像素 |
| `extract` | 同画布、具有透明区和有效前景的单张对象 |
| `layers` | 一次获得 3–6 张按 z 序的全画布栅格，首层不透明背景，其余透明前景 |
| `extract_and_fill` | 校验同一组原生层后保留首层，按原序合成前景对象，返回两张而非两次生成 |

蒙版、提取、拆层与补背景只用文档列出的 1K 档注册画布。主图每边至少 16 像素；
从能容纳原图的规格中选宽高比最接近的一种（蒙版网格短边至少 512），居中补白、
蒙版同步补黑。仅接受该网格的输出，裁回原始范围再验透明度与内容。不拉伸、不自动升档：
例如 1279×719 可用 1344×756，1920×1080 暂不能做注册编辑，在请求供应商前拒绝。
自由修改和多图融合可以返回不同分辨率。平台传输上限不是模型的有效输出规格。

拒绝错误模型、重复像素、输入回显、损坏或错位图层、普通多候选和 URL。
定向回归：`cargo nextest run --locked --offline --lib --no-default-features --features runtime-defaults -E 'test(gemini_image_edits)' --no-tests=fail`。
它构造官方请求并校验合成响应，不证明某个运行中的网关已升级、模型已上架或账号已有权限。
