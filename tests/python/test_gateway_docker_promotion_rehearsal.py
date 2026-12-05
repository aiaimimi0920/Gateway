import contextlib
import hashlib
import importlib.util
import io
import json
import os
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch


ROOT = Path(__file__).resolve().parents[2]
SPEC = importlib.util.spec_from_file_location(
    "promotion", ROOT / "tools/rehearse-gateway-docker-promotion.py",
)
PROMOTION = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(PROMOTION)
SHA = "1234567890abcdef" * 2 + "12345678"
IMAGE = "sha256:" + "4" * 64
BODY = json.dumps({"config": {"digest": IMAGE}}).encode()
DIGEST = "sha256:" + hashlib.sha256(BODY).hexdigest()
MEDIA = "application/vnd.oci.image.manifest.v1+json"
ENV = {"GITHUB_EVENT_NAME": "workflow_dispatch", "PUBLISH_IMAGE": "false",
       "GITHUB_REF": "refs/heads/ci/compile-optimization-validation",
       "GITHUB_SHA": SHA, "BUILD_DIGEST": DIGEST, "VERIFY_TAG": f"verify-{SHA[:12]}"}


class PromotionTest(unittest.TestCase):
    def test_requires_expected_validation_branch_and_no_production_publish(self):
        for overrides in ({"GITHUB_REF": "refs/heads/main"}, {"PUBLISH_IMAGE": "true"},
                          {"GITHUB_EVENT_NAME": "push"}, {"BUILD_DIGEST": "latest"}):
            with self.subTest(overrides=overrides), patch.dict(os.environ, ENV | overrides, clear=True):
                with patch.object(PROMOTION, "registry_request") as registry:
                    with self.assertRaises(ValueError):
                        PROMOTION.run()
                    registry.assert_not_called()

    def test_rejects_mismatched_bytes_even_when_digest_header_matches(self):
        with patch.object(PROMOTION, "registry_request", return_value=(BODY + b" ", MEDIA, DIGEST)):
            with self.assertRaisesRegex(ValueError, "Unverified manifest"):
                PROMOTION.read_manifest("candidate", DIGEST)

    def run_scenario(self, failed_smoke=False, failed_publish=False):
        aliases = {}

        def registry(method, ref, body=None, media_type=None):
            if method == "PUT":
                self.assertEqual((body, media_type), (BODY, MEDIA))
                self.assertEqual(native.call_count, 2, "Registry writes must follow real smoke")
                aliases[ref] = DIGEST
                return b"", None, DIGEST if not failed_publish else IMAGE
            return BODY, MEDIA, DIGEST if ref == "candidate" else aliases[ref]

        def execute(command, **_):
            if command[0] == "pwsh":
                self.assertEqual(command[-2:], ["-ExpectedImageId", IMAGE])
                self.assertIn(f"127.0.0.1:5000/gateway-rehearsal@{DIGEST}", command)
                if failed_smoke:
                    raise subprocess.CalledProcessError(1, command)

        image = {"Id": IMAGE, "Os": "linux", "Architecture": "amd64",
                 "Config": {"Labels": {"org.opencontainers.image.revision": SHA}}}
        with (tempfile.TemporaryDirectory() as output, patch.dict(os.environ, ENV, clear=True),
              patch.object(PROMOTION, "registry_request", side_effect=registry),
              patch.object(PROMOTION, "docker_inspect", return_value=[image]),
              patch.object(PROMOTION.subprocess, "run", side_effect=execute) as native,
              patch.object(PROMOTION.pathlib, "Path", return_value=Path(output) / "receipt.json"),
              contextlib.redirect_stdout(io.StringIO())):
            if failed_smoke or failed_publish:
                with self.assertRaises(subprocess.CalledProcessError if failed_smoke else ValueError):
                    PROMOTION.run()
                self.assertFalse((Path(output) / "receipt.json").exists())
            else:
                PROMOTION.run()
                receipt = json.loads((Path(output) / "receipt.json").read_text(encoding="utf-8"))
                self.assertEqual(receipt["tags"], {f"sha-{SHA[:7]}": DIGEST, "latest": DIGEST})
                self.assertFalse(receipt["ghcr_written"])
        return aliases

    def test_only_promotes_the_post_smoke_manifest(self):
        self.assertEqual(set(self.run_scenario()), {f"sha-{SHA[:7]}", "latest"})

    def test_failed_stack_has_no_tag_writes(self):
        self.assertEqual(self.run_scenario(failed_smoke=True), {})

    def test_digest_mismatch_stops_before_latest(self):
        self.assertNotIn("latest", self.run_scenario(failed_publish=True))
