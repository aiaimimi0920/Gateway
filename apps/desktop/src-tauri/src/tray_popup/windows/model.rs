pub(super) use super::geometry::*;

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum TrayAction {
    Open,
    Settings,
    Exit,
    Language(bool),
    Autostart(bool),
}

#[derive(Clone)]
pub(super) struct TrayMenuItem {
    pub label: &'static str,
    pub enabled: bool,
    pub checked: bool,
    pub radio: bool,
    pub action: Option<TrayAction>,
    pub children: Option<Vec<Self>>,
}

pub(super) fn menu(en: bool, startup: Option<bool>) -> Vec<TrayMenuItem> {
    use TrayAction::*;
    let text = |zh, english| if en { english } else { zh };
    let row = |label, action| TrayMenuItem {
        label,
        action,
        enabled: true,
        checked: false,
        radio: false,
        children: None,
    };
    vec![
        row(text("打开", "Open"), Some(Open)),
        TrayMenuItem {
            children: Some(
                [("简体中文", false), ("English", true)]
                    .map(|(label, value)| TrayMenuItem {
                        checked: en == value,
                        radio: true,
                        ..row(label, Some(Language(value)))
                    })
                    .into(),
            ),
            ..row(text("语言", "Language"), None)
        },
        row(text("设置", "Settings"), Some(Settings)),
        TrayMenuItem {
            checked: startup == Some(true),
            enabled: startup.is_some(),
            ..row(text("自启动", "Autostart"), startup.map(|v| Autostart(!v)))
        },
        row(text("退出", "Exit"), Some(Exit)),
    ]
}
