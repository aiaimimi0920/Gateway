import contextlib
import json
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"tools"/"perf"))
from ingress_http import connection, load, upstream
from ingress_instance import binary


class IngressContracts(unittest.TestCase):
    def test_reserved_ports_and_invalid_manifest(self):
        for port in (0,-1,65536,4200):
            with self.assertRaises(ValueError):
                connection(port)
        with tempfile.TemporaryDirectory() as d:
            path=Path(d)
            (path/"gateway.exe").write_bytes(b"fixture")
            _,sha=binary(path/"gateway.exe")
            record={"path":"gateway.exe","bytes":7,"sha256":sha}
            (path/"manifest.json").write_text(json.dumps({"app":"Gateway","files":[record]}))
            self.assertEqual(binary(path)[1],sha)
            (path/"gateway.exe").write_bytes(b"changed")
            with self.assertRaises(ValueError):
                binary(path)

    def test_sse_first_text_and_closed_and_open_loop_counts(self):
        with upstream() as peer:
            for rate in (0,50):
                stats=load(peer.server_port,"fixture",True,2,4,rate)
                self.assertEqual(stats["requests"],4)
                self.assertEqual(stats["cold_requests"],2)
                self.assertGreater(stats["content_ms"]["p50"],stats["header_ms"]["p50"])
            self.assertEqual(peer.calls,12)
