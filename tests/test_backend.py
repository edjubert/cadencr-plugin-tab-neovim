"""Exercise the real protocol and the user's nvim, in --clean mode."""
import base64
import json
import os
from pathlib import Path
import queue
import subprocess
import tempfile
import threading
import time
import unittest

ROOT = Path(__file__).resolve().parents[1]


class Host:
    def __init__(self, worktree):
        self.directory = tempfile.TemporaryDirectory(prefix="neovim-plugin-state-")
        self.output = queue.Queue()
        self.events = []
        self.next_id = 0
        binary = ROOT / "target/debug/cadencr-neovim-backend"
        self.process = subprocess.Popen(
            [str(binary), "--clean"],
            stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
            text=True, env=os.environ.copy(),
        )
        def read():
            for line in self.process.stdout:
                self.output.put(json.loads(line))
            self.output.put({"type": "closed"})
        self.reader = threading.Thread(target=read, daemon=True)
        self.reader.start()
        self.send({
            "type": "hello", "protocol": 2,
            "plugin": {"id": "neovim", "version": "0.1.0"},
            "project_id": 1, "feature_id": 1,
            "worktree": str(worktree), "state_dir": self.directory.name, "scopes": [],
            "api": {"base_url": "http://127.0.0.1:1", "token_header": "x-cadencr-plugin-token", "token": "test"},
        })
        assert self.output.get(timeout=5)["type"] == "ready"

    def send(self, value):
        self.process.stdin.write(json.dumps(value) + "\n")
        self.process.stdin.flush()

    def call(self, method, params=None):
        self.next_id += 1
        request_id = str(self.next_id)
        self.send({"type": "request", "id": request_id, "method": method, "params": params})
        while True:
            answer = self.output.get(timeout=15)
            if answer["type"] == "event":
                self.events.append(answer)
                continue
            if answer["type"] == "closed":
                raise AssertionError("backend exited before its response")
            assert answer["id"] == request_id, answer
            if "error" in answer:
                raise AssertionError(answer["error"])
            return answer.get("result")

    def attach(self, surface="editor-one", focused=True):
        return self.call("editor.attach", {"surfaceId": surface, "focused": focused, "cols": 80, "rows": 24})

    def close(self):
        self.process.stdin.close()
        self.process.wait(timeout=5)
        self.reader.join(timeout=2)
        self.process.stdout.close()
        error = self.process.stderr.read()
        self.process.stderr.close()
        self.directory.cleanup()
        if self.process.returncode:
            raise AssertionError(error)


class BackendTest(unittest.TestCase):
    def setUp(self):
        self.worktree = tempfile.TemporaryDirectory(prefix="neovim-plugin-worktree-")
        self.host = Host(Path(self.worktree.name))

    def tearDown(self):
        self.host.close()
        self.worktree.cleanup()

    def test_literal_path_and_position_acknowledged_by_real_neovim(self):
        name = "file ' | $(touch unwanted).txt"
        path = Path(self.worktree.name) / name
        path.write_text("alpha\nbravo\ncharlie\n", encoding="utf-8")
        self.host.attach()
        self.host.call("editor.open", {"path": name, "line": 2, "column": 3})
        state = self.host.call("editor.inspect")
        self.assertEqual(state["path"], str(path.resolve()))
        self.assertEqual(state["cursor"], [2, 2])
        self.assertFalse((Path(self.worktree.name) / "unwanted").exists())

    def test_open_with_optional_position_acknowledged_by_real_neovim(self):
        path = Path(self.worktree.name) / "README.md"
        path.write_text("alpha\nbravo\ncharlie\n", encoding="utf-8")
        self.host.attach()

        self.host.call("editor.open", {"path": path.name})
        self.assertEqual(self.host.call("editor.inspect")["path"], str(path.resolve()))

        self.host.call("editor.open", {"path": path.name, "line": 2})
        self.assertEqual(self.host.call("editor.inspect")["cursor"], [2, 0])

        self.host.call("editor.open", {"path": path.name, "column": 4})
        self.assertEqual(self.host.call("editor.inspect")["cursor"], [2, 3])

    def test_one_process_and_only_focused_surface_resizes(self):
        first = self.host.attach()
        second = self.host.attach("tab-two", False)
        self.assertEqual(first["generation"], second["generation"])
        self.host.call("editor.resize", {"surfaceId": "tab-two", "cols": 120, "rows": 40})
        self.assertEqual(self.host.call("editor.snapshot")["cols"], 80)
        self.host.call("editor.focus", {"surfaceId": "tab-two", "focused": True})
        self.host.call("editor.resize", {"surfaceId": "tab-two", "cols": 100, "rows": 30})
        self.assertEqual(self.host.call("editor.snapshot")["cols"], 100)

    def test_output_snapshot_and_restart_after_qa(self):
        first = self.host.attach()
        self.host.call("editor.input", {"surfaceId": "editor-one", "data": base64.b64encode(b":qa!\r").decode()})
        deadline = time.monotonic() + 5
        while time.monotonic() < deadline:
            snapshot = self.host.call("editor.snapshot")
            if snapshot["exited"]:
                break
            time.sleep(0.02)
        self.assertTrue(snapshot["exited"])
        self.assertGreater(snapshot["seq"], 0)
        self.assertTrue(self.host.events)
        second = self.host.attach()
        self.assertNotEqual(first["generation"], second["generation"])
        self.assertFalse(second["exited"])

    def test_two_conversations_keep_distinct_processes(self):
        other = Host(Path(self.worktree.name))
        try:
            first = self.host.attach()
            second = other.attach()
            self.assertNotEqual(first["generation"], second["generation"])
            self.assertNotEqual(first["pid"], second["pid"])
        finally:
            other.close()

    def test_invalid_dimensions_do_not_start_a_process(self):
        with self.assertRaisesRegex(AssertionError, "INVALID_PARAMS"):
            self.host.call("editor.attach", {"surfaceId": "one", "focused": True, "cols": 0, "rows": 24})


if __name__ == "__main__":
    unittest.main()
