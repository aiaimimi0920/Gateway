"""Verify the independently pinned Rust action and compiler inputs."""

import re
from pathlib import Path


def assert_ci_toolchain(test, root: Path, channel: str) -> None:
    installer = "516c5a67e611cdaf2ef0bb5d78620e3c7d245fe6"
    formatter = "4dfd137a5aecc12897f37a01818006f58cf58347"
    for name, count in (("ci.yml", 3), ("build-windows.yml", 1), ("release-tag.yml", 1)):
        with test.subTest(workflow=name):
            text = (root / ".github" / "workflows" / name).read_text(encoding="utf-8")
            refs = re.findall(r"uses: dtolnay/rust-toolchain@([^\s]+)", text)
            expected = [installer] * count
            if name == "ci.yml":
                expected.append(formatter)
                test.assertIn(f"@{formatter} # Rust {channel}", text)
            test.assertEqual(refs, expected)
            versions = re.findall(
                rf"uses: dtolnay/rust-toolchain@{installer}[^\n]*\n"
                r'[ ]+with:\s*\n[ ]+toolchain: "([^"]+)"',
                text,
            )
            test.assertEqual(versions, [channel] * count)
