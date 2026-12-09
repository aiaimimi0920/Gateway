# Cursor SDK 本机检查

`python -B tools/probe-cursor-sdk-account.py check` 仅检查固定版本 SDK 可在隔离进程中加载，
不登录、不推理。源码工具读取本目录下未入库、也不进入发布包的 `dist/`。
其中放置 `sdk-1.4.2.tgz` 及 `../cursor_sdk_public_dist.py` 的 `DEPS` 所列六个公开依赖包。
工具按既定哈希校验输入，不自动下载或安装；不要把账号凭据、会话或运行回执放入 `dist/`。
