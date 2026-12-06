"""Offline contracts for the disposable managed-worker preflight; no account or DNS."""

import importlib.util
from pathlib import Path
import ssl
import subprocess
from types import SimpleNamespace
import unittest
from unittest.mock import patch


SOURCE = Path(__file__).resolve().parents[2] / "tools/probe-cursor-managed-egress.py"
SPEC = importlib.util.spec_from_file_location("cursor_managed_probe", SOURCE)
probe = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(probe)


class ManagedProbe(unittest.TestCase):
    def test_other_head_targets_do_not_create_a_connection(self):
        with patch.object(probe.http.client, "HTTPSConnection") as connection:
            with self.assertRaises(ValueError):
                probe.head("example.invalid", None, tunneled=True)
            connection.assert_not_called()

    def test_tunneled_head_has_fixed_authority_no_credentials_and_no_redirect(self):
        context = ssl.SSLContext(ssl.PROTOCOL_TLS_CLIENT)
        with patch.object(probe.http.client, "HTTPSConnection") as connection:
            conn = connection.return_value
            conn.getresponse.return_value.status = 302
            host = "api2.cursor.sh"
            self.assertEqual(probe.head(host, context, tunneled=True), 302)
            connection.assert_called_once_with(*probe.PROXY, context=context, timeout=5)
            conn.set_tunnel.assert_called_once_with(host, 443, headers={"Host": host + ":443"})
            conn.request.assert_called_once_with("HEAD", "/", headers={"Host": host, "Connection": "close"})
            conn.getresponse.return_value.read.assert_not_called()
            conn.close.assert_called_once()

    def test_failed_public_trust_is_not_retried_with_appliance_ca(self):
        with patch.object(probe.http.client, "HTTPSConnection") as connection:
            conn = connection.return_value
            conn.request.side_effect = ssl.SSLCertVerificationError()
            self.assertEqual(probe.head("cursor.com", object(), tunneled=True), "SSLCertVerificationError")
            connection.assert_called_once()
            conn.close.assert_called_once()

    def test_connect_200_and_plain_http_403_do_not_establish_https_denial(self):
        environment = {"PROBE_TEST_SENTINEL": "discard"}
        with patch.object(probe.sys, "argv", ["probe", "allow-official"]), \
             patch.object(probe, "os", SimpleNamespace(environ=environment)), \
             patch.object(probe, "check_worker"), \
             patch.object(probe, "public_trust"), patch.object(probe, "cli_controls", return_value=True), \
             patch.object(probe, "head", return_value=200), patch.object(probe, "report"), \
             patch.object(probe, "denied_probe", return_value=({"example.invalid": 200}, 403)):
            self.assertFalse(probe.main())
        self.assertEqual(environment, {})

    def test_command_echo_is_not_successful_helper_output(self):
        result = lambda rc, text: subprocess.CompletedProcess([], rc, text, b"")
        with patch.object(probe, "report"), patch.object(probe, "command", side_effect=[
            result(0, probe.VERSION.encode()), result(0, b""),
            result(0, b"Executing command: /usr/bin/echo CURSOR_MANAGED_OK\n"),
        ]) as command:
            self.assertFalse(probe.cli_controls())
            self.assertEqual(command.call_count, 3)

    def test_selective_egress_requires_direct_denial_in_the_same_policy_phase(self):
        for direct in ("ConnectionRefusedError", 200, "TimeoutError", "SSLCertVerificationError"):
            with self.subTest(direct=direct), \
                 patch.object(probe.sys, "argv", ["probe", "allow-official"]), \
                 patch.object(probe, "os", SimpleNamespace(environ={})), \
                 patch.object(probe, "check_worker"), \
                 patch.object(probe, "public_trust"), patch.object(probe, "cli_controls", return_value=True), \
                 patch.object(probe, "report"), \
                 patch.object(probe, "denied_probe", return_value=({"example.invalid": 403}, 403)), \
                 patch.object(probe, "head", side_effect=lambda host, context, *, tunneled:
                              200 if tunneled else direct) as head:
                self.assertEqual(probe.main(), direct == "ConnectionRefusedError")
                for host in probe.HOSTS:
                    self.assertTrue(any(call.args[0] == host and call.kwargs == {"tunneled": False}
                                        for call in head.call_args_list))
