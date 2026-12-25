#!/usr/bin/env python3
"""Counts the Mac jobs GitHub dropped (docs/ci-mac-jobs.md).

    tools/mac_jobs.py fetch 2026-12-10 jobs.json   # asks GitHub, with `gh api`
    tools/mac_jobs.py count jobs.json [UNTIL]      # prints the page's tables

`fetch` saves every Mac job of the workflows with one, all attempts; `count`
reads that file (up to UNTIL, such as 2026-12-25, not included). A job was
dropped if GitHub cancelled it with "The job was not acquired by Runner". A
re-run copies the jobs that had passed into its own list, with their old
times: such a copy counts once, as the job it is.
"""

import json
import statistics
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from datetime import datetime

REPO = "repos/KAISHI0424/VOLAR"
WORKFLOWS = ["ci.yml", "python.yml", "vscode.yml", "release-py.yml", "release.yml"]
JOB_FIELDS = ["id", "name", "status", "conclusion", "created_at", "started_at", "completed_at", "run_attempt"]


def api(path):
    """GitHub's answer to a GET of `path`."""
    out = subprocess.run(["gh", "api", path], capture_output=True, text=True, check=False)
    if out.returncode != 0:
        sys.exit(f"{path}: {out.stderr.strip()}")
    return json.loads(out.stdout)


def pages(path, key):
    """The items under `key` of every page of the list at `path`."""
    items, n = [], 1
    while True:
        page = api(f"{path}&per_page=100&page={n}")[key]
        items += page
        if len(page) < 100:
            return items
        n += 1


def mac_jobs(repo, workflow, run):
    """The Mac jobs of `run`, all attempts, with the annotations of the cancelled ones."""
    jobs = []
    for j in pages(f"{repo}/actions/runs/{run}/jobs?filter=all", "jobs"):
        if "macos" not in j["name"] and "darwin" not in j["name"]:
            continue
        job = {"workflow": workflow, "run": run, **{k: j[k] for k in JOB_FIELDS}}
        if j["conclusion"] == "cancelled" and not j["runner_name"]:
            job["annotations"] = [a["message"] for a in api(f"{repo}/check-runs/{j['id']}/annotations")]
        jobs.append(job)
    return jobs


def fetch(since, repo=REPO):
    """Every Mac job of the runs created from day `since` on."""
    runs = [
        (w, r["id"])
        for w in WORKFLOWS
        for r in pages(f"{repo}/actions/workflows/{w}/runs?created=>={since}", "workflow_runs")
    ]
    with ThreadPoolExecutor(4) as pool:
        found = pool.map(lambda x: mac_jobs(repo, *x), runs)
        return [j for jobs in found for j in jobs]


def time(text):
    return datetime.fromisoformat(text.replace("Z", "+00:00"))


def outcome(job):
    """ "ran", "dropped", or None: not over, a copy of an earlier attempt's, or cancelled by a push or a person."""
    if job["status"] != "completed" or time(job["started_at"]) < time(job["created_at"]):
        return None
    if job["conclusion"] in ("success", "failure"):
        return "ran"
    if any("not acquired" in a for a in job.get("annotations", [])):
        return "dropped"
    return None


def share(ran, dropped):
    return f"{100 * dropped / (ran + dropped):.0f}%" if ran + dropped else "-"


def count(jobs, until=None):
    """The counts of `jobs`: by job, by day, the retries of each dropped job, and the hours until it ran."""
    kept = [j for j in jobs if until is None or j["created_at"] < until]
    by_job, by_day, chains = {}, {}, {}
    for j in sorted(kept, key=lambda j: (j["created_at"], j["run_attempt"], j["id"])):
        o = outcome(j)
        if o is None:
            continue
        for table, key in ((by_job, (j["name"], j["workflow"])), (by_day, j["created_at"][:10])):
            table.setdefault(key, {"ran": 0, "dropped": 0})[o] += 1
        chains.setdefault((j["run"], j["name"]), []).append((o, j))
    tries, hours, never = {}, [], 0
    for chain in chains.values():
        if chain[0][0] != "dropped":
            continue
        ran = next((k for k, (o, _) in enumerate(chain) if o == "ran"), None)
        if ran is None:
            never += 1
            continue
        tries[ran] = tries.get(ran, 0) + 1
        hours.append((time(chain[ran][1]["started_at"]) - time(chain[0][1]["created_at"])).total_seconds() / 3600)
    return {"jobs": by_job, "days": by_day, "tries": dict(sorted(tries.items())), "never": never, "hours": hours}


def report(c):
    """The counts as Markdown tables."""
    lines = ["| Job | Workflow | Ran | Dropped | Share dropped |", "|-----|----------|-----|---------|---------------|"]
    for (name, workflow), n in sorted(c["jobs"].items(), key=lambda x: (WORKFLOWS.index(x[0][1]), x[0][0])):
        lines.append(f"| {name} | `{workflow}` | {n['ran']} | {n['dropped']} | {share(**n)} |")
    lines += ["", "| Day | Ran | Dropped | Share dropped |", "|-----|-----|---------|---------------|"]
    for day, n in sorted(c["days"].items()):
        lines.append(f"| {day} | {n['ran']} | {n['dropped']} | {share(**n)} |")
    lines += ["", "| Retries a dropped job took | Jobs |", "|----------------------------|------|"]
    lines += [f"| {k} | {n} |" for k, n in c["tries"].items()]
    lines.append(f"| not run again, or never ran | {c['never']} |")
    if c["hours"]:
        middle, most = statistics.median(c["hours"]), max(c["hours"])
        lines += ["", f"From the drop until the job started: {middle:.1f} hours in the middle case, {most:.1f} at most."]
    return "\n".join(lines)


def main(args):
    if len(args) == 3 and args[0] == "fetch":
        jobs = fetch(args[1])
        with open(args[2], "w", encoding="utf-8") as f:
            json.dump(jobs, f, indent=1)
        print(f"{len(jobs)} Mac jobs")
    elif len(args) in (2, 3) and args[0] == "count":
        with open(args[1], encoding="utf-8") as f:
            print(report(count(json.load(f), *args[2:])))
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    main(sys.argv[1:])
