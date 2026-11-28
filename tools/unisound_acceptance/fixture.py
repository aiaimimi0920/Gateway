"""Read-only MCP fixture; the second filename and its content are unpredictable."""
import json
import sys
from pathlib import Path


def main(base):
    second = (base / "first.txt").read_text(encoding="utf-8")
    for line in sys.stdin:
        msg = json.loads(line)
        if "id" not in msg:
            continue
        method = msg["method"]
        if method == "initialize":
            result = dict(protocolVersion=msg["params"]["protocolVersion"], capabilities={"tools": {}},
                          serverInfo={"name": "fixture", "version": "1"})
        elif method == "tools/list":
            result = {"tools": [{"name": "read_fixture", "description": "Read an acceptance file by name.",
                                 "inputSchema": {"type": "object", "properties": {"name": {"type": "string"}},
                                                 "required": ["name"], "additionalProperties": False},
                                 "annotations": {"readOnlyHint": True, "openWorldHint": False}}]}
        elif method == "tools/call":
            params = msg["params"]
            name = params.get("arguments", {}).get("name")
            ok = params.get("name") == "read_fixture" and name in ("first.txt", second)
            text = (base / name).read_text(encoding="utf-8") if ok else "unknown fixture"
            if ok:
                with (base.parent / "reads").open("a", encoding="utf-8") as log:
                    log.write(name + "\n")
            result = {"content": [{"type": "text", "text": text}], "isError": not ok}
        else:
            print(json.dumps({"jsonrpc": "2.0", "id": msg["id"],
                              "error": {"code": -32601, "message": "Method not found"}}), flush=True)
            continue
        print(json.dumps({"jsonrpc": "2.0", "id": msg["id"], "result": result}), flush=True)


if __name__ == "__main__":
    main(Path(sys.argv[1]))
