"""Use real libtest plus negative Cargo artifact fixtures to test compile-once replay."""

import importlib.util
import json
import pathlib
import subprocess
import sys
import tempfile
import unittest


ROOT = pathlib.Path(__file__).resolve().parents[2]
RUNNER = ROOT / "tools/run-gateway-line-libtest.py"
SPEC = importlib.util.spec_from_file_location("gateway_line_libtest", RUNNER)
LIBTEST = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(LIBTEST)

SOURCE = """
#[cfg(all(test, feature = "selected"))]
mod tests {
    #[test]
    fn alpha() {
        assert!(std::path::Path::new("Cargo.toml").is_file());
        assert_eq!(std::env::var("GATEWAY_LINE_SAMPLE").unwrap(), "on");
    }

    #[test]
    fn beta() {}

    #[test]
    #[ignore]
    fn ignored_test() {}

    #[test]
    fn fails_when_selected() { panic!("runner must propagate failure"); }
}
"""


class GatewayLibtestReplayTests(unittest.TestCase):
    def test_artifact_parser_requires_one_real_successful_library_test_executable(self):
        target = ROOT / "target"
        target.mkdir(exist_ok=True)
        with tempfile.TemporaryDirectory(prefix="ci-line-artifact-", dir=target) as folder:
            fixture = pathlib.Path(folder)
            exe = fixture / "neuro_gateway-test"
            exe.touch()
            manifest = ROOT / "Cargo.toml"
            artifact = {"reason": "compiler-artifact", "manifest_path": str(manifest),
                        "profile": {"test": True}, "target": {"kind": ["lib"], "name": "neuro_gateway"},
                        "executable": str(exe)}
            finished = {"reason": "build-finished", "success": True}
            parse = lambda *items: LIBTEST.build_artifact(map(json.dumps, items), manifest, fixture)
            self.assertEqual(parse(artifact, finished)[0], exe)
            for wrong in [
                (finished,), (artifact,), (artifact, artifact, finished),
                ({**artifact, "manifest_path": str(fixture / "Cargo.toml")}, finished),
                ({**artifact, "profile": {"test": False}}, finished),
                ({**artifact, "executable": str(ROOT / "Cargo.toml")}, finished),
                (artifact, {**finished, "success": False}),
            ]:
                with self.subTest(wrong=wrong), self.assertRaises(ValueError):
                    parse(*wrong)

    def test_real_cargo_build_replays_filters_without_losing_libtest_semantics(self):
        target = ROOT / "target"
        target.mkdir(exist_ok=True)
        with tempfile.TemporaryDirectory(prefix="ci-line-replay-", dir=target) as folder:
            root = pathlib.Path(folder)
            manifest = root / "Cargo.toml"
            manifest.write_text(
                '[workspace]\n[package]\nname="gateway"\nversion="0.0.1"\nedition="2021"\n'
                '[lib]\nname="neuro_gateway"\npath="lib.rs"\n'
                '[features]\nselected=[]\n',
                encoding="utf-8",
            )
            (root / "lib.rs").write_text(SOURCE, encoding="utf-8")
            (root / ".cargo").mkdir()
            (root / ".cargo/config.toml").write_text('[env]\nGATEWAY_LINE_SAMPLE="on"\n', encoding="utf-8")
            subprocess.run(["cargo", "generate-lockfile", "--offline"], cwd=root, check=True, timeout=30)

            def invoke(*filters):
                return subprocess.run(
                    [sys.executable, str(RUNNER), "--manifest-path", str(manifest),
                     "--no-default-features", "--features", "selected",
                     *[value for term in filters for value in ("--filter", term)]],
                    cwd=root, capture_output=True, encoding="utf-8", timeout=60,
                )

            result = invoke("tests::alpha", "tests::beta")
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            self.assertEqual(result.stdout.count("[line-compile]"), 1)
            self.assertIn("filter=tests::alpha passed=1", result.stdout)
            self.assertIn("filter=tests::beta passed=1", result.stdout)
            for name in ("not_present", "ignored_test", "fails_when_selected"):
                with self.subTest(name=name):
                    result = invoke("tests::alpha", name)
                    self.assertNotEqual(result.returncode, 0, result.stdout + result.stderr)
                    self.assertIn("filter=tests::alpha passed=1", result.stdout)
                    self.assertIn(name, result.stderr)


if __name__ == "__main__":
    unittest.main()
