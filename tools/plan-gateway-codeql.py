"""Select CodeQL languages for reviewed source-only changes; uncertainty analyzes all."""

import json
import os
import pathlib
import subprocess

from gateway_ci_diff import changed_files, event_base, is_documentation


ALL = {"actions", "javascript-typescript", "rust"}
UI_PATHS = ("apps/desktop/src/", "apps/desktop/e2e/", "apps/desktop/public/")
UI_SUFFIXES = {".tsx", ".ts", ".css", ".svg", ".png", ".ico"}


def languages_for(paths):
    if not paths:
        return ALL
    selected = set()
    for path in paths:
        suffix = pathlib.PurePosixPath(path).suffix
        if is_documentation(path):
            continue
        if path.startswith(UI_PATHS) and suffix in UI_SUFFIXES:
            selected.add("javascript-typescript")
        elif path.startswith("src/") and suffix == ".rs":
            selected.add("rust")
        else:
            # Cargo/npm/build inputs, generated config, workflows and unknown
            # ownership can affect more than the language in their extension.
            return ALL
    return selected


def plan(event_name, event, head):
    try:
        base = event_base(event_name, event)
        return ALL if base is None else languages_for(changed_files(base, head))
    except (AttributeError, KeyError, TypeError, ValueError, OSError, subprocess.SubprocessError):
        return ALL


def main():
    try:
        event = json.loads(pathlib.Path(os.environ["GITHUB_EVENT_PATH"]).read_text(encoding="utf-8"))
    except (KeyError, ValueError, OSError):
        event = {}
    languages = sorted(plan(os.environ.get("GITHUB_EVENT_NAME"), event, os.environ.get("GITHUB_SHA")))
    matrix = {"include": [{"language": lang, "build-mode": "none"} for lang in languages]}
    with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8", newline="\n") as out:
        out.write(f"run_analysis={str(bool(languages)).lower()}\nmatrix={json.dumps(matrix)}\n")
    with open(os.environ["GITHUB_STEP_SUMMARY"], "a", encoding="utf-8", newline="\n") as out:
        out.write("CodeQL languages: " + (", ".join(languages) or "none (reviewed documentation only)") + "\n")


if __name__ == "__main__":
    main()
