"""Verify the independently pinned Rust action and compiler inputs."""

import re
from pathlib import Path


def assert_ci_toolchain(test, root: Path, channel: str) -> None:
    installer = "516c5a67e611cdaf2ef0bb5d78620e3c7d245fe6"
    formatter = "4dfd137a5aecc12897f37a01818006f58cf58347"
    for name in ("ci.yml", "build-windows.yml", "release-tag.yml"):
        with test.subTest(workflow=name):
            text = (root / ".github" / "workflows" / name).read_text(encoding="utf-8")
            refs = re.findall(r"uses: dtolnay/rust-toolchain@([^\s]+)", text)
            test.assertIn(installer, refs)
            if name == "ci.yml":
                test.assertIn(formatter, refs)
                test.assertIn(f"@{formatter} # Rust {channel}", text)
            test.assertLessEqual(set(refs), {installer, formatter} if name == "ci.yml" else {installer})
            versions = re.findall(
                rf"uses: dtolnay/rust-toolchain@{installer}[^\n]*\n"
                r'[ ]+with:\s*\n[ ]+toolchain: "([^"]+)"',
                text,
            )
            test.assertEqual(versions, [channel] * refs.count(installer))
