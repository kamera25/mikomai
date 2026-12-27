"""Evaluate retrieval quality against a versioned, local JSON case set.

Run after ingestion (or pass --ingest nw-docs), for example:
  python3 scripts/rag_eval.py --cases eval/rag_cases.json --limit 5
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


def _build_env(knowledge_dir=None):
    env = dict(os.environ)
    if knowledge_dir:
        env["MIKOMAI_KNOWLEDGE_DIR"] = str(knowledge_dir)
    return env


def ingest(docs_dir, cli_cmd, env):
    command = [*cli_cmd, "--json", "rag-ingest", str(docs_dir)]
    subprocess.run(command, check=True, capture_output=True, text=True, env=env)


def search(query, limit, filter_value=None, cli_cmd=None, env=None):
    if filter_value:
        query = f"[Context: {filter_value}] {query}"
    cmd = cli_cmd or resolve_cli_command()
    command = [*cmd, "--json", "rag-search", "--limit", str(limit), query]
    completed = subprocess.run(command, check=True, capture_output=True, text=True, env=env)
    payload = json.loads(completed.stdout)
    raw_hits = payload.get("data", [])
    if not isinstance(raw_hits, list):
        raise ValueError(f"Unexpected rag-search JSON payload: {payload!r}")
    hits = []
    for item in raw_hits[:limit]:
        if not isinstance(item, dict):
            continue
        source = item.get("source") or item.get("path") or ""
        score = item.get("score")
        hits.append(
            {
                "source": source,
                "path": source,
                "title": item.get("title", ""),
                "score": float(score) if isinstance(score, (int, float)) else None,
            }
        )
    return hits


def _path_matches(actual, expected_paths):
    norm_actual = actual.replace("\\", "/")
    for expected in expected_paths:
        norm_expected = expected.replace("\\", "/").lstrip("./")
        if norm_actual == norm_expected or norm_actual.endswith("/" + norm_expected):
            return True
    return False


def evaluate_case(case, hits, no_answer_max_score):
    paths = [hit["source"] for hit in hits if hit.get("source")]
    expected = case.get("expected_paths", [])
    if case.get("expect_no_answer"):
        numeric_scores = [hit["score"] for hit in hits if hit.get("score") is not None]
        passed = not hits or (bool(numeric_scores) and max(numeric_scores) < no_answer_max_score)
    else:
        passed = any(_path_matches(path, expected) for path in paths)
    return {
        "id": case["id"],
        "passed": passed,
        "paths": paths,
        "scores": [hit.get("score") for hit in hits],
        "expected_paths": expected,
    }


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--cases", default="eval/rag_cases.json")
    parser.add_argument("--limit", type=int, default=5)
    parser.add_argument("--report", default="eval/rag-report.json")
    parser.add_argument("--cli", default=None, help="Path to mikomai-cli binary")
    parser.add_argument("--ingest", default=None, help="Optional docs directory to ingest before searching")
    parser.add_argument("--knowledge-dir", default=None, help="Override MIKOMAI_KNOWLEDGE_DIR")
    parser.add_argument("--no-answer-max-score", type=float, default=0.5)
    args = parser.parse_args()

    if args.limit <= 0:
        parser.error("--limit must be a positive integer")

    cli_cmd = resolve_cli_command(args.cli)
    env = _build_env(args.knowledge_dir)
    if args.ingest:
        ingest(args.ingest, cli_cmd, env)

    cases = json.loads(Path(args.cases).read_text(encoding="utf-8"))
    results = []
    for case in cases:
        hits = search(case["query"], args.limit, case.get("filter"), cli_cmd=cli_cmd, env=env)
        results.append(evaluate_case(case, hits, args.no_answer_max_score))

    passed = sum(1 for item in results if item["passed"])
    report = {
        "cases": len(results),
        "limit": args.limit,
        "passed": passed,
        "recall_at_k": passed / len(results) if results else 0,
        "results": results,
    }
    report_path = Path(args.report)
    report_path.parent.mkdir(parents=True, exist_ok=True)
    report_path.write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(report, ensure_ascii=False, indent=2))
    raise SystemExit(0 if passed == len(results) else 1)


if __name__ == "__main__":
    main()
