import importlib.util
import json
import subprocess
import sys
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[3]
WORKER_PATH = ROOT / "workers" / "device-worker" / "worker.py"
ASSETS_NETWORK = ROOT / "mikomai-core" / "assets" / "network"


def _load_module(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


class DeviceWorkerUnitTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.worker = _load_module("mikomai_device_worker", WORKER_PATH)

    def test_platform_worker_name(self):
        fn = self.worker.platform_worker_name
        self.assertEqual(fn("darwin", "arm64"), "mikomai-device-worker-macos-arm64")
        self.assertEqual(fn("darwin", "x86_64"), "mikomai-device-worker-macos-x64")
        self.assertEqual(fn("win32", "AMD64"), "mikomai-device-worker-windows-x64.exe")
        self.assertEqual(fn("win32", "ARM64"), "mikomai-device-worker-windows-arm64.exe")
        self.assertEqual(fn("linux", "x86_64"), "mikomai-device-worker-linux-x64")
        self.assertEqual(fn("linux", "aarch64"), "mikomai-device-worker-linux-arm64")

    def test_dry_run_and_config_validate(self):
        ok = self.worker.execute({"op": "dry_run", "commands": ["show version", "show vlan"]})
        self.assertTrue(ok["success"])
        bad = self.worker.execute({"op": "dry_run", "commands": ["show\nreload", ""]})
        self.assertFalse(bad["success"])
        self.assertFalse(bad["results"][0]["ok"])
        self.assertFalse(bad["results"][1]["ok"])
        nul = self.worker.execute({"op": "dry_run", "commands": ["show\x00version"]})
        self.assertFalse(nul["success"])

        validated = self.worker.execute({"op": "config_validate", "config": "hostname r1\n"})
        self.assertTrue(validated["success"])
        self.assertIn("warnings", validated)

    def test_build_error_response_redacts_secrets_and_preserves_worker_error(self):
        generic = RuntimeError("auth failed for secret=TOP_SECRET_PASSWORD")
        res = self.worker.build_error_response("req-1", generic, op="show")
        self.assertEqual(res["status"], "failed")
        self.assertEqual(res["error"], "Worker operation failed")
        self.assertEqual(res["error_code"], "RuntimeError")
        self.assertNotIn("TOP_SECRET_PASSWORD", json.dumps(res))
        self.assertEqual(res["payload"]["op"], "show")

        safe = self.worker.WorkerError("ValueError", "unknown_operation", "Unknown worker operation")
        res_safe = self.worker.build_error_response("req-2", safe, op="bogus")
        self.assertEqual(res_safe["error"], "Unknown worker operation")
        self.assertEqual(res_safe["reason"], "unknown_operation")
        self.assertEqual(res_safe["error_code"], "ValueError")

    def test_classify_connection_error(self):
        self.assertEqual(
            self.worker.classify_connection_error(TimeoutError("t"), "ssh"),
            "timeout",
        )
        self.assertEqual(
            self.worker.classify_connection_error(ConnectionRefusedError("c"), "ssh"),
            "connection_refused",
        )
        self.assertEqual(
            self.worker.classify_connection_error(PermissionError("p"), "serial"),
            "serial_error",
        )
        self.assertEqual(
            self.worker.classify_connection_error(ValueError("v"), "ssh"),
            "unsupported_device_type",
        )

    def test_nwdiag_wrapper_and_netmiko_patches_have_no_import_side_effects(self):
        wrapper = _load_module("mikomai_nwdiag_wrapper_test", ASSETS_NETWORK / "nwdiag_wrapper.py")
        self.assertFalse(wrapper._PATCHES_APPLIED)
        patches = _load_module("mikomai_netmiko_patches_test", ASSETS_NETWORK / "netmiko_patches.py")
        self.assertFalse(patches._PATCHES_APPLIED)
        # Missing Pillow should raise a descriptive RuntimeError only when explicitly invoked.
        with mock.patch.dict(sys.modules, {"PIL": None}):
            with self.assertRaises(RuntimeError) as ctx:
                wrapper.apply_compat_patches()
            self.assertIn("Pillow", str(ctx.exception))

    def test_session_pool_reuses_and_evicts_expired_sessions(self):
        class FakeConn:
            def __init__(self):
                self.disconnected = False

            def disconnect(self):
                self.disconnected = True

        now = [0.0]
        pool = self.worker.SessionPool(idle_ttl_seconds=10.0, max_sessions=2, clock=lambda: now[0])
        key_a = self.worker.SessionPool.key_for(
            {"device_type": "cisco_ios", "host": "192.0.2.1", "port": 22, "username": "admin", "password": "pw"},
            "ssh",
        )
        conn_a = FakeConn()
        pool.checkin(key_a, conn_a)
        self.assertIs(pool.checkout(key_a), conn_a)
        pool.checkin(key_a, conn_a)
        now[0] = 20.0
        self.assertIsNone(pool.checkout(key_a))
        self.assertTrue(conn_a.disconnected)

        # Verify max_sessions eviction
        conn_1, conn_2, conn_3 = FakeConn(), FakeConn(), FakeConn()
        k1 = ("ssh", "cisco_ios", "10.0.0.1", 22, "u", "1")
        k2 = ("ssh", "cisco_ios", "10.0.0.2", 22, "u", "2")
        k3 = ("ssh", "cisco_ios", "10.0.0.3", 22, "u", "3")
        pool.checkin(k1, conn_1)
        now[0] = 21.0
        pool.checkin(k2, conn_2)
        now[0] = 22.0
        pool.checkin(k3, conn_3)
        self.assertTrue(conn_1.disconnected)
        pool.close_all()
        self.assertTrue(conn_2.disconnected)
        self.assertTrue(conn_3.disconnected)

    def test_nwdiag_render_reports_moved_to_rust(self):
        with self.assertRaises(self.worker.WorkerError) as ctx:
            self.worker.execute({"op": "nwdiag_render", "schema": "nwdiag { network lan { a; } }"})
        self.assertEqual(ctx.exception.reason, "moved_to_rust")

    def test_subprocess_jsonl_protocol(self):
        payloads = [
            {"version": 1, "id": "ok-1", "op": "dry_run", "timeout": 5, "commands": ["show version"]},
            {"version": 1, "id": "bad-op", "op": "not_a_real_op", "timeout": 5},
            {"version": 1, "id": "bad-timeout", "op": "dry_run", "timeout": 999},
            {"version": 2, "id": "bad-ver", "op": "dry_run", "timeout": 5},
        ]
        stdin_text = "\n".join(json.dumps(p) for p in payloads) + "\nnot-json\n"
        proc = subprocess.run(
            [sys.executable, str(WORKER_PATH)],
            input=stdin_text,
            text=True,
            capture_output=True,
            timeout=15,
            check=True,
        )
        lines = [json.loads(line) for line in proc.stdout.splitlines()]
        self.assertEqual(len(lines), 5)
        by_id = {line["id"]: line for line in lines}
        self.assertEqual(by_id["ok-1"]["status"], "completed")
        self.assertEqual(by_id["bad-op"]["status"], "failed")
        self.assertEqual(by_id["bad-op"]["reason"], "unknown_operation")
        self.assertEqual(by_id["bad-timeout"]["reason"], "invalid_timeout")
        self.assertEqual(by_id["bad-ver"]["reason"], "invalid_protocol")
        self.assertEqual(by_id[""]["reason"], "invalid_json")


if __name__ == "__main__":
    unittest.main()
