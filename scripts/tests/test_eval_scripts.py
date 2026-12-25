import importlib.util
import json
import os
import stat
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
RAG_EVAL_PATH = ROOT / "scripts" / "rag_eval.py"
LLM_EVAL_PATH = ROOT / "scripts" / "llm_eval.py"


def _load(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def _write_executable(path, content):
    path.write_text(content, encoding="utf-8")
    path.chmod(path.stat().st_mode | stat.S_IXUSR)


class EvalScriptsUnitTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.rag_eval = _load("mikomai_rag_eval", RAG_EVAL_PATH)
        cls.llm_eval = _load("mikomai_llm_eval", LLM_EVAL_PATH)

    def test_rag_eval_parses_structured_json_and_forwards_limit(self):
        with tempfile.TemporaryDirectory() as tmp:
            tmp_path = Path(tmp)
            mock_cli = tmp_path / "mock_cli.py"
            _write_executable(
                mock_cli,
                f"""#!{sys.executable}
import json, sys
args = sys.argv[1:]
assert args[:2] == ['--json', 'rag-search']
assert '--limit' in args
idx = args.index('--limit')
limit = int(args[idx + 1])
query = args[idx + 2]
if 'QuantumRouter9000' in query:
    hits = [{{'title': 'none', 'content': '', 'score': 0.1, 'source': '/docs/other.md'}}]
else:
    hits = [
        {{'title': 'vlan', 'content': '...', 'score': 0.9, 'source': '/repo/nw-docs/fitelnet/02-1_make_trunk_vlan.md'}},
        {{'title': 'extra', 'content': '...', 'score': 0.2, 'source': '/repo/nw-docs/cisco/other.md'}},
    ]
print(json.dumps({{'ok': True, 'data': hits[:limit]}}))
""",
            )
            cases = [
                {
                    "id": "fitelnet",
                    "query": "VLAN",
                    "expected_paths": ["nw-docs/fitelnet/02-1_make_trunk_vlan.md"],
                },
                {
                    "id": "no-answer",
                    "query": "QuantumRouter9000",
                    "expect_no_answer": True,
                },
            ]
            cases_file = tmp_path / "cases.json"
            report_file = tmp_path / "reports" / "rag.json"
            cases_file.write_text(json.dumps(cases), encoding="utf-8")

            completed = subprocess.run(
                [
                    sys.executable,
                    str(RAG_EVAL_PATH),
                    "--cli",
                    str(mock_cli),
                    "--cases",
                    str(cases_file),
                    "--limit",
                    "1",
                    "--report",
                    str(report_file),
                ],
                text=True,
                capture_output=True,
                check=False,
            )
            self.assertEqual(completed.returncode, 0, completed.stdout + completed.stderr)
            report = json.loads(report_file.read_text(encoding="utf-8"))
            self.assertEqual(report["limit"], 1)
            self.assertEqual(report["passed"], 2)
            self.assertEqual(report["recall_at_k"], 1.0)
            self.assertEqual(len(report["results"][0]["paths"]), 1)

    def test_llm_eval_debug_jsonl_validation_and_modes(self):
        status, text, count = self.llm_eval.parse_debug_jsonl(
            '\n'.join(
                [
                    json.dumps({"seq": 1, "kind": "cli_request", "payload": {}}),
                    json.dumps({"seq": 2, "kind": "core_response", "payload": {"status": 0, "text": "F220 VLAN OK"}}),
                ]
            )
        )
        self.assertEqual((status, text, count), (0, "F220 VLAN OK", 2))

        with self.assertRaises(ValueError):
            self.llm_eval.parse_debug_jsonl(
                json.dumps({"seq": 1, "kind": "agent_event", "payload": {}})
            )
        with self.assertRaises(ValueError):
            self.llm_eval.parse_debug_jsonl("not valid json")
        with self.assertRaises(ValueError):
            self.llm_eval.parse_debug_jsonl(
                '\n'.join(
                    [
                        json.dumps({"seq": 2, "kind": "cli_request", "payload": {}}),
                        json.dumps({"seq": 3, "kind": "core_response", "payload": {"status": 0, "text": "x"}}),
                    ]
                )
            )

        with tempfile.TemporaryDirectory() as tmp:
            tmp_path = Path(tmp)
            mock_cli = tmp_path / "mock_cli.py"
            _write_executable(
                mock_cli,
                f"""#!{sys.executable}
import json, sys
prompt = sys.argv[2]
status = 1 if 'FAIL' in prompt else 0
print(json.dumps({{'seq': 1, 'kind': 'cli_request', 'payload': {{'prompt': prompt}}}}))
print(json.dumps({{'seq': 2, 'kind': 'core_response', 'payload': {{'status': status, 'text': 'F220 VLAN guide'}}}}))
""",
            )
            cases_file = tmp_path / "llm_cases.json"
            report_file = tmp_path / "reports" / "llm.json"
            cases_file.write_text(
                json.dumps(
                    [
                        {"id": "ok", "prompt": "F220", "must_contain": ["F220", "VLAN"], "must_not_contain": ["ERROR"]},
                    ]
                ),
                encoding="utf-8",
            )
            completed = subprocess.run(
                [
                    sys.executable,
                    str(LLM_EVAL_PATH),
                    "--cli",
                    str(mock_cli),
                    "--cases",
                    str(cases_file),
                    "--report",
                    str(report_file),
                ],
                text=True,
                capture_output=True,
                check=False,
            )
            self.assertEqual(completed.returncode, 0, completed.stdout + completed.stderr)
            report = json.loads(report_file.read_text(encoding="utf-8"))
            self.assertEqual(report["mode"], "cli_debug_jsonl")
            self.assertEqual(report["passed"], 1)
            self.assertEqual(report["results"][0]["event_count"], 2)

            # Non-zero core_response status must fail even if text matches.
            cases_file.write_text(
                json.dumps([{"id": "fail-status", "prompt": "FAIL", "must_contain": ["F220"]}]),
                encoding="utf-8",
            )
            failed = subprocess.run(
                [
                    sys.executable,
                    str(LLM_EVAL_PATH),
                    "--cli",
                    str(mock_cli),
                    "--cases",
                    str(cases_file),
                    "--report",
                    str(report_file),
                ],
                text=True,
                capture_output=True,
                check=False,
            )
            self.assertEqual(failed.returncode, 1)

            # Legacy --runner mode remains supported.
            mock_runner = tmp_path / "mock_runner.py"
            _write_executable(
                mock_runner,
                f"""#!{sys.executable}
import sys
print("KNOWLEDGE from runner")
""",
            )
            cases_file.write_text(
                json.dumps([{"id": "legacy", "prompt": "BGP", "must_contain": ["KNOWLEDGE"]}]),
                encoding="utf-8",
            )
            legacy = subprocess.run(
                [
                    sys.executable,
                    str(LLM_EVAL_PATH),
                    "--runner",
                    str(mock_runner),
                    "--model",
                    "dummy.gguf",
                    "--cases",
                    str(cases_file),
                    "--report",
                    str(report_file),
                ],
                text=True,
                capture_output=True,
                check=False,
            )
            self.assertEqual(legacy.returncode, 0, legacy.stdout + legacy.stderr)
            self.assertEqual(json.loads(report_file.read_text(encoding="utf-8"))["mode"], "legacy_runner")


if __name__ == "__main__":
    unittest.main()
