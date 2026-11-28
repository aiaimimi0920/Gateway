//! Fixed operator commands; HTTP cannot select any CLI argument.
use super::QUESTION;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Call {
    SandboxEnable,
    SandboxCheck,
    Status,
    About,
    Question,
}

impl Call {
    pub(super) fn args(self) -> &'static [&'static str] {
        match self {
            // Only invoked with the disposable offline config, never the operator's config.
            Self::SandboxEnable => &["sandbox", "enable"],
            // /d disables cmd.exe AutoRun; no request or environment text becomes a command.
            Self::SandboxCheck => &[
                "sandbox",
                "run",
                "--",
                r"C:\Windows\System32\cmd.exe",
                "/d",
                "/c",
                "exit",
                "0",
            ],
            Self::Status => &["status", "--format", "json"],
            Self::About => &["about", "--format", "json"],
            Self::Question => &[
                "--mode",
                "ask",
                "--model",
                "auto",
                "--sandbox",
                "enabled",
                "--print",
                "--output-format",
                "stream-json",
                QUESTION,
            ],
        }
    }
}

pub(super) fn error_marker(bytes: &[u8]) -> &'static str {
    if bytes.is_empty() {
        return "empty";
    }
    let message = String::from_utf8_lossy(bytes).to_ascii_lowercase();
    [
        (
            "sandbox requires macos or linux",
            "sandbox_platform_unsupported",
        ),
        (
            "windows sandbox helper only provides network proxy, not filesystem isolation",
            "windows_sandbox_no_filesystem",
        ),
        (
            "cannot read properties of undefined (reading 'split')",
            "undefined_split",
        ),
        ("failed to reach the cursor api", "api_unreachable"),
        ("unknown option", "unsupported_option"),
        ("not trusted", "workspace_trust"),
        ("workspace trust", "workspace_trust"),
        ("usage limit", "usage_limit"),
        ("rate limit", "rate_limit"),
        ("quota", "quota"),
        ("unauthenticated", "authentication"),
        ("log in", "authentication"),
        ("timed out", "timeout"),
        ("enoent", "missing_dependency"),
        ("sandbox", "sandbox"),
        ("connect", "connection"),
    ]
    .into_iter()
    .find(|(marker, _)| message.contains(marker))
    .map_or("unclassified", |(_, label)| label)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diagnostics_only_expose_fixed_markers() {
        for (text, marker) in [
            ("Error: Sandbox is not available on this system. Sandbox requires macOS or Linux.", "sandbox_platform_unsupported"),
            ("SandboxUnsupportedError: Windows sandbox helper only provides network proxy, not filesystem isolation", "windows_sandbox_no_filesystem"),
            ("Failed to execute command: TypeError: Cannot read properties of undefined (reading 'split')", "undefined_split"),
            ("Failed to reach the Cursor API. Check that your proxy is reachable.", "api_unreachable"),
            ("other synthetic diagnostic with arbitrary text", "unclassified"),
        ] {
            assert_eq!(error_marker(text.as_bytes()), marker);
        }
    }
}
