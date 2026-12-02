export type PublicSettingsCategory = "appearance" | "network" | "diagnostics" | "backup" | "about";
type Text = readonly [string, string];
export const settingsCategoryTitles: Record<PublicSettingsCategory, Text> = {
  appearance: ["常规", "General"],
  network: ["网络", "Network"],
  diagnostics: ["日志", "Logs"],
  backup: ["备份", "Backup"],
  about: ["关于", "About"],
};
export type SettingsItem = {
  id: string;
  category: PublicSettingsCategory;
  title: Text;
  choices?: readonly Text[];
  choiceLayout?: "segmented";
  input?: string;
  action?: Text;
  group?: Text;
};
const offOn = [["关闭", "Off"], ["开启", "On"]] as const;

/** Static presentation metadata only. Never index tokens, addresses, drafts or account names. */
export const settingsCatalog: readonly SettingsItem[] = [
  { id: "locale", category: "appearance", title: ["语言", "Language"] },
  { id: "theme", category: "appearance", title: ["主题", "Theme"] },
  { id: "close", category: "appearance", title: ["关闭到系统托盘", "Close to system tray"], choices: offOn },
  { id: "startup", category: "appearance", title: ["开机自动启动", "Launch at startup"], choices: offOn },
  { id: "endpoint", category: "network", title: ["API 接入地址", "API endpoint"] },
  {
    id: "proxy",
    category: "network",
    title: ["代理模式", "Proxy mode"],
    choices: [["跟随系统", "Follow system"], ["自定义", "Custom"], ["不使用代理", "No proxy"]],
    action: ["测试", "Test"],
  },
  { id: "lan", category: "network", title: ["局域网共享", "LAN sharing"], choices: offOn },
  { id: "log-directory", category: "diagnostics", title: ["日志目录", "Log directory"] },
  { id: "log-retention", category: "diagnostics", title: ["自动清理策略", "Auto-cleanup policy"] },
  { id: "diagnostic-export", category: "diagnostics", title: ["故障排查导出", "Troubleshooting export"] },
  { id: "backup-export", category: "backup", title: ["本地加密备份", "Local encrypted backup"] },
  {
    id: "sync",
    category: "backup",
    title: ["云端同步", "Cloud sync"],
    choices: [["WebDAV", "WebDAV"], ["S3", "S3"], ["GitHub", "GitHub"]],
    action: ["配置同步…", "Configure sync…"],
  },
  { id: "version", category: "about", title: ["当前版本", "Current version"] },
  { id: "auto-update", category: "about", title: ["自动检查更新", "Automatic update checks"], choices: offOn },
  { id: "config-directory", category: "about", title: ["数据配置目录", "Data directory"], action: ["打开目录", "Open folder"] },
  { id: "website", category: "about", title: ["开源与支持", "Open source & support"] },
];

const searchAliases: Record<string, string> = {
  theme: "外观 深色 浅色 跟随系统 appearance dark light",
  close: "桌面 托盘 最小化 关闭窗口 tray minimize",
  startup: "桌面 开机启动 自启 autostart",
  endpoint: "连接方式 本机 远程 服务端口 远程地址 网关地址 port backend url v1",
  proxy: "代理服务器 代理地址 跟随系统 不使用代理 http https socks5",
  lan: "局域网 共享 内网 lan share",
  "log-directory": "日志保存位置 文件夹 路径 log folder",
  "log-retention": "日志保留天数 日志占用上限 保留 上限 retention limit",
  "diagnostic-export": "导出运行日志 导出诊断包 导出诊断信息 logs diagnostics report",
  "backup-export": "导出 导入 恢复 备份 ngbk export import restore",
  sync: "WebDAV S3 GitHub 同步 上传备份 下载备份",
  version: "版本 检查更新 version check update",
  "auto-update": "自动更新 automatic updates",
  "config-directory": "配置目录 本地目录 .ng folder",
  website: "GitHub 项目主页 更新日志 更新内容 问题反馈 社区 开源许可 MIT license issues releases",
};

export function matchesSetting(item: SettingsItem, query: string) {
  return [...item.title, ...settingsCategoryTitles[item.category], searchAliases[item.id] ?? ""]
    .join(" ")
    .toLocaleLowerCase()
    .includes(query.trim().toLocaleLowerCase());
}
