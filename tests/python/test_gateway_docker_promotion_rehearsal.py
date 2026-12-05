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
CONFIG_DIGEST = "sha256:" + "4" * 64
BODY = json.dumps({"config": {"digest": CONFIG_DIGEST}}).encode()
DIGEST = "sha256:" + hashlib.sha256(BODY).hexdigest()
MEDIA = "application/vnd.oci.image.manifest.v1+json"
INDEX_MEDIA = "application/vnd.oci.image.index.v1+json"
LABELS = {"org.opencontainers.image.revision": SHA, "org.opencontainers.image.title": "Gateway"}
ENV = {"GITHUB_EVENT_NAME": "workflow_dispatch", "PUBLISH_IMAGE": "false",
       "GITHUB_REF": "refs/heads/ci/compile-optimization-validation",
       "GITHUB_SHA": SHA, "BUILD_DIGEST": DIGEST, "VERIFY_TAG": f"verify-{SHA[:12]}",
       "EXPECTED_IMAGE_METADATA": json.dumps({"labels": LABELS})}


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

    def run_scenario(self, *, index=False, classic=False, failed_smoke=False, failed_publish=False,
                     mismatched_image=None):
        aliases = {}
        candidate, content_type = BODY, MEDIA
        if index:
            candidate = json.dumps({"manifests": [
                {"digest": DIGEST, "platform": {"os": "linux", "architecture": "amd64"}},
                {"digest": "sha256:" + "0" * 64,
                 "platform": {"os": "unknown", "architecture": "unknown"}},
            ]}).encode()
            content_type = INDEX_MEDIA
        candidate_digest = "sha256:" + hashlib.sha256(candidate).hexdigest()

        def registry(method, ref, body=None, media_type=None):
            if method == "PUT":
                self.assertEqual((body, media_type), (candidate, content_type))
                self.assertEqual(native.call_count, 2, "Registry writes must follow real smoke")
                aliases[ref] = candidate_digest
                return b"", None, candidate_digest if not failed_publish else CONFIG_DIGEST
            if ref == DIGEST:
                return BODY, MEDIA, DIGEST
            return candidate, content_type, candidate_digest if ref == "candidate" else aliases[ref]

        immutable = f"127.0.0.1:5000/gateway-rehearsal@{candidate_digest}"

        def execute(command, **_):
            if command[0] == "pwsh":
                expected = ["-SourceImage", immutable, "-ExpectedPlatformManifest", DIGEST]
                if classic:
                    expected += ["-ExpectedImageConfig", CONFIG_DIGEST]
                self.assertEqual(command[6:], expected)
                if failed_smoke:
                    raise subprocess.CalledProcessError(1, command)
            else:
                self.assertEqual(command, ["docker", "pull", "--platform", "linux/amd64", immutable])

        image = {"Id": CONFIG_DIGEST if classic else DIGEST,
                 "Os": "linux", "Architecture": "amd64", "Config": {"Labels": LABELS}}
        if not classic:
            image["Descriptor"] = {"mediaType": MEDIA, "digest": DIGEST, "size": len(BODY),
                                   "platform": {"architecture": "amd64", "os": "linux"}}
        if mismatched_image:
            image.update(mismatched_image)
        with (tempfile.TemporaryDirectory() as output,
              patch.dict(os.environ, ENV | {"BUILD_DIGEST": candidate_digest}, clear=True),
              patch.object(PROMOTION, "registry_request", side_effect=registry),
              patch.object(PROMOTION, "docker_inspect", return_value=[image]) as inspect,
              patch.object(PROMOTION.subprocess, "run", side_effect=execute) as native,
              patch.object(PROMOTION.pathlib, "Path", return_value=Path(output) / "receipt.json"),
              contextlib.redirect_stdout(io.StringIO())):
            if failed_smoke or failed_publish or mismatched_image:
                with self.assertRaises(subprocess.CalledProcessError if failed_smoke else ValueError):
                    PROMOTION.run()
                self.assertFalse((Path(output) / "receipt.json").exists())
            else:
                PROMOTION.run()
                receipt = json.loads((Path(output) / "receipt.json").read_text(encoding="utf-8"))
                self.assertEqual(receipt["tags"], dict.fromkeys((f"sha-{SHA[:7]}", "latest"), candidate_digest))
                self.assertEqual(receipt["platform_manifest_digest"], DIGEST)
                self.assertEqual(receipt["image_config_digest"], CONFIG_DIGEST)
                self.assertEqual(receipt["running_image_identity"], "config_id" if classic else "platform_manifest")
                self.assertFalse(receipt["ghcr_written"])
            inspect.assert_called_once_with(immutable, "--platform", "linux/amd64")
            if mismatched_image:
                self.assertEqual(native.call_count, 1, "Do not start Compose for the wrong image")
        return aliases

    def test_only_promotes_the_post_smoke_manifest(self):
        for index, classic in ((False, False), (True, False), (True, True)):
            with self.subTest(index=index, classic=classic):
                self.assertEqual(set(self.run_scenario(index=index, classic=classic)),
                                 {f"sha-{SHA[:7]}", "latest"})

    def test_wrong_local_descriptor_platform_or_labels_never_promote(self):
        for mismatch in ({"Descriptor": {}}, {"Descriptor": {"digest": CONFIG_DIGEST}, "Id": CONFIG_DIGEST},
                         {"Descriptor": {"Digest": DIGEST}},
                         {"Architecture": "arm64"}, {"Config": {"Labels": LABELS | {
                             "org.opencontainers.image.title": "Not Gateway",
                         }}}):
            with self.subTest(mismatch=mismatch):
                self.assertEqual(self.run_scenario(index=True, mismatched_image=mismatch), {})

    def test_classic_store_rejects_missing_or_incorrect_config_id(self):
        for image_id in (None, "", DIGEST):
            with self.subTest(image_id=image_id):
                self.assertEqual(self.run_scenario(index=True, classic=True, mismatched_image={"Id": image_id}), {})

    def test_failed_stack_has_no_tag_writes(self):
        for classic in False, True:
            with self.subTest(classic=classic):
                self.assertEqual(self.run_scenario(index=True, classic=classic, failed_smoke=True), {})

    def test_digest_mismatch_stops_before_latest(self):
        self.assertNotIn("latest", self.run_scenario(failed_publish=True))
