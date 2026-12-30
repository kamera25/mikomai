#!/usr/bin/env python3
"""Ratchet check for architectural debt metrics (and optional crate dependency check).

Exits non-zero if any tracked debt metric increases above scripts/ratchet_baseline.json.
Pass --update to lower the baseline after improvements.
Pass --check-deps to enforce target crate dependency boundaries.
"""
import argparse
import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
BASELINE_PATH = ROOT / "scripts" / "ratchet_baseline.json"


def _git_ls_files(pattern_suffixes):
    out = subprocess.check_output(["git", "ls-files"], cwd=ROOT, text=True)
    return [
        ROOT / line
        for line in out.splitlines()
        if any(line.endswith(s) for s in pattern_suffixes)
    ]


def _count_regex(files, regex):
    compiled = re.compile(regex)
    total = 0
    for path in files:
        if not path.is_file():
            continue
        text = path.read_text(encoding="utf-8", errors="ignore")
        total += len(compiled.findall(text))
    return total


def _count_lines(paths):
    total = 0
    for path in paths:
        if path.is_file():
            total += sum(1 for _ in path.open("r", encoding="utf-8", errors="ignore"))
    return total


def collect_metrics():
    rs_files = _git_ls_files([".rs"])
    swift_core = sorted((ROOT / "mikomai-desktop-mac" / "Sources" / "MikomaiDesktopCore").glob("*.swift"))
    win_policies = ROOT / "mikomai-desktop-win" / "Mikomai.Desktop.Core" / "Policies" / "DesktopPolicies.cs"
    shared_service = _count_regex(rs_files, r"\bshared_service\(\)")
    current_engine = _count_regex(rs_files, r"\bcurrent_engine\(\)")
    return {
        "shared_service": shared_service,
        "implicit_context_lookups": shared_service + current_engine,
        "result_string": _count_regex(rs_files, r"\bResult<[^>]*,\s*String>"),
        "serde_json_value": _count_regex(rs_files, r"serde_json::Value"),
        "thread_local": _count_regex(rs_files, r"\bthread_local!"),
        "extern_c": _count_regex(rs_files, r'extern\s+"C"'),
        "swift_core_lines": _count_lines(swift_core),
        "win_policies_lines": _count_lines([win_policies]),
    }


def check_dependencies():
    allowed = {
        "mikomai-core": set(),
        "mikomai-vendors": set(),
        "mikomai-store": set(),
        "mikomai-llm": {"mikomai-core"},
        "mikomai-topology": {"mikomai-core"},
        "mikomai-llm-llamacpp": {"mikomai-core", "mikomai-llm"},
        "mikomai-rag-ingest": {"mikomai-core", "mikomai-store"},
        "mikomai-app": {"mikomai-core", "mikomai-vendors", "mikomai-topology", "mikomai-llm"},
    }
    raw = subprocess.check_output(
        ["cargo", "metadata", "--no-deps", "--format-version", "1"],
        cwd=ROOT,
        text=True,
    )
    meta = json.loads(raw)
    violations = []
    workspace_names = {p["name"] for p in meta["packages"]}
    for pkg in meta["packages"]:
        name = pkg["name"]
        if name not in allowed:
            continue
        deps = {
            d["name"]
            for d in pkg["dependencies"]
            if d["name"] in workspace_names
            and (d.get("kind") is None)
            and not d.get("optional", False)
        }
        extra = sorted(deps - allowed[name])
        if extra:
            violations.append(f"{name} has disallowed dependencies: {', '.join(extra)}")
    return violations


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--update", action="store_true", help="Write current metrics as new baseline (only allows lowering unless --force)")
    parser.add_argument("--force", action="store_true", help="Allow --update to raise values")
    parser.add_argument("--check-deps", action="store_true", help="Check workspace crate dependency direction")
    args = parser.parse_args()

    metrics = collect_metrics()
    baseline = json.loads(BASELINE_PATH.read_text(encoding="utf-8")) if BASELINE_PATH.is_file() else {}

    print("Current architectural metrics:")
    regressions = []
    for key, value in metrics.items():
        base = baseline.get(key)
        delta = "" if base is None else f" (baseline={base}, delta={value - base:+d})"
        print(f"  {key}: {value}{delta}")
        if base is not None and value > base:
            regressions.append((key, base, value))

    if args.update:
        if regressions and not args.force:
            print("Refusing to raise baseline for regressions:", regressions, file=sys.stderr)
            return 1
        BASELINE_PATH.write_text(json.dumps(metrics, indent=2) + "\n", encoding="utf-8")
        print(f"Updated {BASELINE_PATH}")
        return 0

    exit_code = 0
    if regressions:
        print("FAIL: metric regression detected:", file=sys.stderr)
        for key, base, value in regressions:
            print(f"  {key}: {value} > baseline {base}", file=sys.stderr)
        exit_code = 1

    if args.check_deps:
        violations = check_dependencies()
        if violations:
            print("FAIL: dependency direction violations:", file=sys.stderr)
            for v in violations:
                print(f"  {v}", file=sys.stderr)
            exit_code = 1
        else:
            print("PASS: crate dependency direction matches doc/architecture.md")

    return exit_code


if __name__ == "__main__":
    raise SystemExit(main())
