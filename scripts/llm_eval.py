"""Evaluate local-model or headless CLI responses against JSON cases.

By default, invokes ``mikomai-cli chat <prompt> --debug-jsonl``, validates the
event stream (monotonic ``seq`` ending in ``core_response``), and checks
``must_contain`` / ``must_not_contain``. Supply ``--runner`` to keep using a
legacy external executable accepting ``--model`` and ``--prompt``.
"""
import argparse
import json
import os
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def resolve_cli_command(cli_override=None):
    if cli_override:
        return [cli_override]
    env_cli = os.environ.get("MIKOMAI_CLI")
    if env_cli:
        return [env_cli]
    exe = "mikomai-cli.exe" if os.name == "nt" else "mikomai-cli"
    release_bin = ROOT / "target" / "release" / exe
    debug_bin = ROOT / "target" / "debug" / exe
    if release_bin.is_file() and (not debug_bin.is_file() or release_bin.stat().st_mtime >= debug_bin.stat().st_mtime):
        return [str(release_bin)]
    if debug_bin.is_file():
        return [str(debug_bin)]
    return ["cargo", "run", "--release", "--quiet", "--workspace", "--bin", "mikomai-cli", "--"]


def parse_debug_jsonl(stdout):
    lines = [line for line in stdout.splitlines() if line.strip()]
    if not lines:
        raise ValueError("Empty --debug-jsonl output")
    events = []
    seqs = []
    for index, line in enumerate(lines, start=1):
        try:
            event = json.loads(line)
        except json.JSONDecodeError as error:
            raise ValueError(f"Malformed JSONL on line {index}: {error}") from error
        if not isinstance(event, dict):
            raise ValueError(f"JSONL line {index} is not an object")
        if "seq" in event:
            seqs.append(event["seq"])
        events.append(event)
    if seqs and seqs != list(range(1, len(seqs) + 1)):
        raise ValueError(f"Non-monotonic seq sequence: {seqs}")
    last = events[-1]
    if last.get("kind") != "core_response":
        raise ValueError(f"Expected final kind 'core_response', got {last.get('kind')!r}")
    payload = last.get("payload")
    if not isinstance(payload, dict):
        raise ValueError("core_response payload is missing or not an object")
    status = payload.get("status")
    text = payload.get("text", "")
    return status, text, len(events)


def run_cli_case(prompt, cli_cmd, env):
    command = [*cli_cmd, "chat", prompt, "--debug-jsonl"]
    completed = subprocess.run(command, capture_output=True, text=True, env=env)
    if completed.returncode != 0:
        raise ValueError(
            f"mikomai-cli exited with {completed.returncode}: {completed.stderr.strip()}"
        )
    return parse_debug_jsonl(completed.stdout)


def run_legacy_runner(runner, model, prompt):
    completed = subprocess.run(
        [runner, "--model", model or "", "--prompt", prompt],
        check=True,
        capture_output=True,
        text=True,
    )
    return 0, completed.stdout.strip(), 0


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--runner", default=None, help="Optional legacy executable accepting --model and --prompt")
    parser.add_argument("--model", default=None, help="GGUF path (sets MIKOMAI_MODEL_PATH in CLI mode)")
    parser.add_argument("--cli", default=None, help="Path to mikomai-cli binary")
    parser.add_argument("--docs", default=None, help="Optional docs directory (sets MIKOMAI_DOCS_DIR)")
    parser.add_argument("--knowledge-dir", default=None, help="Optional knowledge dir (sets MIKOMAI_KNOWLEDGE_DIR)")
    parser.add_argument("--cases", default="eval/llm_cases.json")
    parser.add_argument("--report", default="eval/llm-report.json")
    args = parser.parse_args()

    cli_cmd = resolve_cli_command(args.cli)
    env = dict(os.environ)
    if args.model:
        env["MIKOMAI_MODEL_PATH"] = str(args.model)
    if args.docs:
        env["MIKOMAI_DOCS_DIR"] = str(args.docs)
    if args.knowledge_dir:
        env["MIKOMAI_KNOWLEDGE_DIR"] = str(args.knowledge_dir)

    cases = json.loads(Path(args.cases).read_text(encoding="utf-8"))
    results = []
    for case in cases:
        error_message = None
        try:
            if args.runner:
                status, response, event_count = run_legacy_runner(args.runner, args.model, case["prompt"])
            else:
                status, response, event_count = run_cli_case(case["prompt"], cli_cmd, env)
            required = case.get("must_contain", [])
            forbidden = case.get("must_not_contain", [])
            passed = (
                status == 0
                and all(token in response for token in required)
                and not any(token in response for token in forbidden)
            )
        except Exception as error:
            status = None
            response = ""
            event_count = 0
            passed = False
            error_message = str(error)

        entry = {
            "id": case["id"],
            "passed": passed,
            "status": status,
            "event_count": event_count,
            "response": response,
        }
        if error_message is not None:
            entry["error"] = error_message
        results.append(entry)

    passed = sum(1 for result in results if result["passed"])
    report = {
        "mode": "legacy_runner" if args.runner else "cli_debug_jsonl",
        "model": args.model,
        "cases": len(results),
        "passed": passed,
        "pass_rate": passed / len(results) if results else 0,
        "results": results,
    }
    report_path = Path(args.report)
    report_path.parent.mkdir(parents=True, exist_ok=True)
    report_path.write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(report, ensure_ascii=False, indent=2))
    raise SystemExit(0 if passed == len(results) else 1)


if __name__ == "__main__":
    main()
