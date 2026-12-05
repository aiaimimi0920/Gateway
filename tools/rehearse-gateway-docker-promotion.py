"""Verify a real Docker stack and retag exactly its OCI manifest within loopback."""

import hashlib
import http.client
import json
import os
import pathlib
import re
import subprocess


REGISTRY = "127.0.0.1:5000"
REPOSITORY = "gateway-rehearsal"
MEDIA_TYPES = {
    "application/vnd.oci.image.index.v1+json",
    "application/vnd.oci.image.manifest.v1+json",
    "application/vnd.docker.distribution.manifest.list.v2+json",
    "application/vnd.docker.distribution.manifest.v2+json",
}
MAX_MANIFEST = 2 * 1024 * 1024


def registry_request(method, ref, body=None, media_type=None):
    if not re.fullmatch(r"(sha256:[0-9a-f]{64}|candidate|latest|sha-[0-9a-f]{7})", ref):
        raise ValueError(f"Invalid loopback manifest reference: {ref}")
    path = f"/v2/{REPOSITORY}/manifests/{ref}"
    headers = {"Accept": ", ".join(sorted(MEDIA_TYPES))}
    if body is not None:
        headers["Content-Type"] = media_type
    connection = http.client.HTTPConnection(REGISTRY, timeout=30)
    try:
        connection.request(method, path, body=body, headers=headers)
        with connection.getresponse() as response:
            expected_status = 200 if method == "GET" else 201
            if response.status != expected_status:
                raise ValueError(f"Loopback registry {method} {ref}: HTTP {response.status}")
            data = response.read(MAX_MANIFEST + 1)
            if len(data) > MAX_MANIFEST:
                raise ValueError("OCI manifest exceeds receipt limit")
            return data, response.getheader("Content-Type"), response.getheader("Docker-Content-Digest")
    finally:
        connection.close()


def read_manifest(ref, expected_digest):
    data, media_type, reported_digest = registry_request("GET", ref)
    actual = f"sha256:{hashlib.sha256(data).hexdigest()}"
    if reported_digest != expected_digest or actual != expected_digest or media_type not in MEDIA_TYPES:
        raise ValueError(f"Unverified manifest for {ref}: {actual}, {reported_digest}, {media_type}")
    return data, media_type


def docker_inspect(ref, *args):
    return json.loads(subprocess.check_output(
        ["docker", "image", "inspect", *args, ref], encoding="utf-8", timeout=30,
    ))


def run():
    if (os.environ["GITHUB_EVENT_NAME"], os.environ["GITHUB_REF"], os.environ["PUBLISH_IMAGE"]) != (
        "workflow_dispatch", "refs/heads/ci/compile-optimization-validation", "false",
    ):
        raise ValueError("Refusing digest rehearsal outside the non-publishing validation branch")
    sha, digest, tag = (os.environ[name] for name in ("GITHUB_SHA", "BUILD_DIGEST", "VERIFY_TAG"))
    if (not re.fullmatch(r"[0-9a-f]{40}", sha) or not re.fullmatch(r"sha256:[0-9a-f]{64}", digest)
            or tag != f"verify-{sha[:12]}"):
        raise ValueError("Invalid source revision, build digest or smoke tag")
    candidate, media_type = read_manifest("candidate", digest)
    body = json.loads(candidate)
    child_digest = digest
    if "manifests" in body:
        platforms = [entry["digest"] for entry in body["manifests"]
                     if entry.get("platform", {}).get("os") == "linux"
                     and entry["platform"].get("architecture") == "amd64"]
        if len(platforms) != 1:
            raise ValueError(f"Expected a single linux/amd64 image, got {platforms}")
        child_digest = platforms[0]
        body = json.loads(read_manifest(child_digest, child_digest)[0])
    config_digest = body["config"]["digest"]
    if not re.fullmatch(r"sha256:[0-9a-f]{64}", config_digest):
        raise ValueError("Invalid config digest in the verified platform manifest")
    immutable_ref = f"{REGISTRY}/{REPOSITORY}@{digest}"
    subprocess.run(["docker", "pull", "--platform", "linux/amd64", immutable_ref], check=True, timeout=300)
    image, = docker_inspect(immutable_ref, "--platform", "linux/amd64")
    descriptor = image.get("Descriptor")
    # Classic stores identify the image by its config blob; containerd stores
    # expose the platform manifest and may use a manifest/index as the image ID.
    config_identity = descriptor is None
    if config_identity:
        if image.get("Id") != config_digest:
            raise ValueError(f"Local image config ID {image.get('Id')} does not match {config_digest}")
    # Descriptor is an OCI object: nested JSON keys (including digest) are lowercase.
    elif not isinstance(descriptor, dict) or descriptor.get("digest") != child_digest:
        raise ValueError(f"Local image descriptor {descriptor} does not match {child_digest}")
    if (image["Os"], image["Architecture"]) != ("linux", "amd64"):
        raise ValueError("Loaded image does not have the requested linux/amd64 platform")
    labels = image["Config"]["Labels"]
    expected_labels = json.loads(os.environ["EXPECTED_IMAGE_METADATA"])["labels"]
    if (expected_labels.get("org.opencontainers.image.revision") != sha
            or any(labels.get(key) != value for key, value in expected_labels.items())):
        raise ValueError("Loaded image OCI labels do not match the metadata for this source SHA")
    smoke = ["pwsh", "-NoProfile", "-File", "./tools/verify-gateway-docker-stack.ps1",
             "-ImageTag", tag, "-SourceImage", immutable_ref, "-ExpectedPlatformManifest", child_digest]
    if config_identity:
        smoke.extend(["-ExpectedImageConfig", config_digest])
    subprocess.run(smoke, check=True, timeout=900)
    tags = [f"sha-{sha[:7]}", "latest"]
    for alias in tags:
        _, _, written_digest = registry_request("PUT", alias, candidate, media_type)
        if written_digest != digest or read_manifest(alias, digest) != (candidate, media_type):
            raise ValueError(f"Promotion changed manifest for {alias}")
    receipt = {"source_sha": sha, "registry": REGISTRY, "manifest_digest": digest,
               "platform_manifest_digest": child_digest, "image_config_digest": config_digest,
               "platform": "linux/amd64", "smoke": "passed", "tags": dict.fromkeys(tags, digest),
               "running_image_identity": "config_id" if config_identity else "platform_manifest",
               "labels": labels, "ghcr_written": False}
    path = pathlib.Path("artifacts/docker-promotion-digest.json")
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(receipt, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(receipt), flush=True)


if __name__ == "__main__":
    run()
