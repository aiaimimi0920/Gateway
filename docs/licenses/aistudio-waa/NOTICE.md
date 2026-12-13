# Gateway AI Studio Web — 第三方组件与源码

Windows 版 `gateway.exe` 内置 WAA 宿主、脚本资源和静态链接的 SpiderMonkey。
以下许可适用于对应组件。完整许可文本位于发行包中本说明所在的目录。

## AIStudio2API（MIT）

Copyright (c) 2026 Mag1cFall。完整许可见 `AIStudio2API-MIT.txt`。
Gateway 将 [internal/waa](https://github.com/Mag1cFall/AIStudio2API/tree/9b694a6b7c6439db1767a577994dfcc87a3cf588/internal/waa)
的宿主逻辑移植为 Rust，复用并拆分脚本资源，使用同一版本的配置数据和
`mozjs` C++ 接口实现。

## SpiderMonkey（MPL-2.0 及适用的第三方许可）

Mozilla 及贡献者。完整的 Mozilla Public License 2.0 见 `MPL-2.0.txt`。
可通过以下链接免费取得受该许可约束的源码及构建补丁：

- [SpiderMonkey 源码](https://github.com/Mag1cFall/firefox/tree/e297ff009d3b9afee0e223c02ae3271ef24d51b6)
  基于 `FIREFOX_152_0_4_RELEASE`，已包含 `aistudio2api.patch`。
- [MSVC 静态库构建补丁](https://github.com/aiaimimi0920/spidermonkey-msvc-static/blob/v152.0.4-aistudio2api.1-msvc.1/patches/msvc-full-archives.patch)
  与 [Windows x64 静态库发行包](https://github.com/aiaimimi0920/spidermonkey-msvc-static/releases/tag/v152.0.4-aistudio2api.1-msvc.1)。
- [Mozilla 第三方许可汇编](https://github.com/Mag1cFall/firefox/blob/e297ff009d3b9afee0e223c02ae3271ef24d51b6/toolkit/content/license.html)
  也可在上述静态库发行包的 `licenses/Mozilla-third-party.html` 中查阅。

本文不授予使用 Mozilla 或 Firefox 商标的权利。
