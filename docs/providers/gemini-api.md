# Gemini API：官方图像编辑扩展

状态：**真实请求通过**（分项，见下）。此处只指 `gemini-nano-banana-3` 的图像编辑，不以 Gemini 聊天、
AI Studio 网页或其他生图模型的验收推断能力。参考 [Google 图像 API](https://ai.google.dev/gemini-api/docs/image-generation)。

2026-12-13，Otter 合成样图经 Loom 和本机 4200 `gateway-devtest-flow-read-20261213-01`：
`edit`、`mask`、`reference`、`extract`、`layers` 各一次成功，均为相同目标模型、
`gemini_canvas_images`、200、一次路由尝试；拆层返回 3 张。仅验传输与结果结构，未做人工效果验收。
`extract_and_fill` 首次请求在 Gateway 校验响应时被拒绝（502 `invalid_gemini_image_interaction`）；
原包无具体失败分类，不断言上游只返回两张。

同日 `gateway-devtest-otter-image-20261213-01` 仅复验 `extract_and_fill`：三次独立请求，
各一次路由尝试。第一次 502（`interaction format`），后两次 200，均命中官方
`gemini_canvas_images` 和原模型，Gateway 耗时 21530、25644 ms；Otter 各验收背景和透明对象两张
1024×1024 图片。不能认定间歇失败已解决或对象边缘无接缝。不要自动重放失败请求。

随后试用透明提取和原生拆层时，16:32、16:35（UTC+8）有两次相同的 502。
旧审计无法逐条区分操作和触发字段。新版按 [Interactions 的步骤及输出类型](https://ai.google.dev/api/interactions-api)
处理服务端媒体分析步骤和带 JSON 转义的内联数据。测试包 `-02` 在显式指定
`delivery: inline` 后收到上游 400；保持原有请求字段，不依赖该可选参数。
只从 `model_output` 按序取 PNG，不把分析步骤、思考图或链接当作结果。错误码仍为
`invalid_gemini_image_interaction`，摘要区分操作和静态拒绝原因；不得记录原始回包。

同日本机 4200 切至 `gateway-devtest-otter-image-20261213-03` 后，经 Otter 宿主探针和 Loom
交替复验两轮：`extract` 两次各返回一张透明对象（Gateway 11542、10337 ms），
`layers` 两次各返回背景和两个透明前景（21471、21724 ms）。四条均为原模型、
`gemini_canvas_images`、200、一次路由尝试。仅验证 1024×1024 合成样图的协议与图层结构，
不代表已复现原图故障或消除所有间歇失败。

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
| `extract_and_fill` | 一次请求明确要求背景及所选对象左右两部分；仍校验原生 3–6 层，保留首层并按原序合成透明前景，返回两张而非两次生成 |

蒙版、提取、拆层与补背景只用文档列出的 1K 档注册画布。主图每边至少 16 像素；
从能容纳原图的规格中选宽高比最接近的一种（蒙版网格短边至少 512），居中补白、
蒙版同步补黑。仅接受该网格的输出，裁回原始范围再验透明度与内容。不拉伸、不自动升档：
例如 1279×719 可用 1344×756，1920×1080 暂不能做注册编辑，在请求供应商前拒绝。
自由修改和多图融合可以返回不同分辨率。平台传输上限不是模型的有效输出规格。

拒绝错误模型、重复像素、输入回显、损坏或错位图层、普通多候选和 URL。
定向回归：`cargo nextest run --locked --offline --lib --no-default-features --features runtime-defaults -E 'test(gemini_image_edits)' --no-tests=fail`。
它构造官方请求并校验合成响应，不证明某个运行中的网关已升级、模型已上架或账号已有权限。
