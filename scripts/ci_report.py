#!/usr/bin/env python3
"""TEMPORARY CI helper (removed before the v1.4.0 merge).

Collects cargo/tauri output on the runner and publishes it to channels the
maintainer can read without the Actions log archive:

1. a commit comment with compiler errors + test results (bounded by GitHub),
2. check-run annotations for the most important errors,
3. the full raw log as a file on the `ci-logs` branch (contents API).

No secrets are read; builds triggered with this script have no secrets.
"""
import base64
import json
import os
import re
import urllib.error
import urllib.request

TOKEN = os.environ.get("GH_TOKEN", "")
REPO = os.environ.get("GITHUB_REPOSITORY", "")
SHA = os.environ.get("SHA", "")
RUN_URL = os.environ.get("RUN_URL", "")
TMP = os.environ.get("RUNNER_TEMP", ".")
LOGDIR = os.path.join(TMP, "ci")

NAMES = [n for n in (os.environ.get("REPORT_LOGS") or "check,clippy,test").split(",") if n]

ERROR_RE = re.compile(r"^(error(\[[A-Za-z0-9_]+\])?|warning(\[[^\]]+\])?):")
SKIP_RE = re.compile(r"could not compile|build failed, waiting|aborting due to|\d+ warnings? emitted")
TEST_LINE_RE = re.compile(r"^test .+ \.\.\. (ok|FAILED|ignored)$")


def read(name):
    path = os.path.join(LOGDIR, name + ".log")
    try:
        with open(path, "r", encoding="utf-8", errors="replace") as fh:
            return fh.read()
    except FileNotFoundError:
        return None


def api(method, path, payload=None):
    url = "https://api.github.com" + path
    data = None
    if payload is not None:
        data = json.dumps(payload).encode()
    req = urllib.request.Request(url, data=data, method=method)
    req.add_header("Authorization", "Bearer " + TOKEN)
    req.add_header("Accept", "application/vnd.github+json")
    req.add_header("X-GitHub-Api-Version", "2022-11-28")
    if data:
        req.add_header("Content-Type", "application/json")
    try:
        with urllib.request.urlopen(req, timeout=90) as resp:
            body = resp.read().decode("utf-8", "replace")
            print("%s %s -> %s" % (method, path, resp.status))
            return resp.status, body
    except urllib.error.HTTPError as err:
        body = err.read().decode("utf-8", "replace")
        print("%s %s -> %s %s" % (method, path, err.code, body[:300]))
        return err.code, body
    except Exception as err:  # noqa: BLE001 - the report must never fail the job
        print("%s %s -> error %s" % (method, path, err))
        return 0, str(err)


def extract_errors(text):
    """Returns [(level, block_text)] with a hard size cap on the whole result."""
    if not text:
        return []
    lines = text.splitlines()
    blocks = []
    seen = {}
    total = 0
    i = 0
    while i < len(lines):
        stripped = lines[i].strip()
        if stripped in seen:
            i += 1
            continue
        match = ERROR_RE.match(stripped)
        if match and not SKIP_RE.search(stripped):
            seen[stripped] = True
            block = "\n".join(lines[i : i + 10])
            total += len(block)
            if total > 120_000:
                blocks.append(("error", "(more diagnostics omitted - see ci-logs branch)"))
                break
            level = "error" if stripped.startswith("error") else "warning"
            blocks.append((level, block))
            i += 6
        else:
            i += 1
    return blocks


def extract_tests(text):
    if not text:
        return []
    keep = []
    for line in text.splitlines():
        s = line.strip()
        if (
            s.startswith("test result:")
            or s.startswith("failures:")
            or s.startswith("running ")
            or s.startswith("     Running ")
            or s.startswith("   Doc-tests")
            or TEST_LINE_RE.match(s)
            or "panicked at" in s
        ):
            keep.append(s)
    return keep


def annotate(name, level, body):
    body = body.replace("%", "%25").replace("\r", "").replace("\n", "%0A")
    print("::%s title=cargo %s::%s" % (level, name, body[:3900]))


def main():
    logs = {name: read(name) for name in NAMES}
    errors = {}
    tests = []
    for name in NAMES:
        text = logs.get(name)
        if text is None:
            errors[name] = [("error", "(no log produced - the step probably crashed before writing it)")]
            continue
        errors[name] = extract_errors(text)
        if name == "test":
            tests = extract_tests(text)

    parts = ["### CI report", "run: " + RUN_URL, "commit: `" + SHA + "`", ""]
    for name in NAMES:
        blocks = errors[name]
        parts.append("#### %s - %d diagnostic block(s)" % (name, len(blocks)))
        if not blocks:
            parts.append("no errors/warnings found")
        for level, block in blocks[:60]:
            parts.append("```\n" + block + "\n```")
        parts.append("")

    if tests:
        parts.append("#### test summary")
        parts.append("```\n" + "\n".join(tests[:300]) + "\n```")

    message = "\n".join(parts)
    api("POST", "/repos/%s/commits/%s/comments" % (REPO, SHA), {"body": message})

    for name in NAMES:
        for level, block in errors[name][:3]:
            annotate(name, level, block)

    full = []
    for name in NAMES:
        text = logs.get(name)
        if text is None:
            continue
        full.append("===== %s =====" % name)
        full.append(text)
    payload = "\n".join(full)
    encoded = base64.b64encode(payload.encode()).decode()
    file_path = "logs/%s.txt" % os.environ.get("GITHUB_RUN_ID", "run")

    status, _ = api("GET", "/repos/%s/git/ref/heads/ci-logs" % REPO)
    if status == 404:
        api("POST", "/repos/%s/git/refs" % REPO, {"ref": "refs/heads/ci-logs", "sha": SHA})
    status, body = api("GET", "/repos/%s/contents/%s?ref=ci-logs" % (REPO, file_path))
    existing = None
    if status == 200:
        existing = json.loads(body).get("sha")
    put = {"message": "ci log %s" % file_path, "content": encoded, "branch": "ci-logs"}
    if existing:
        put["sha"] = existing
    api("PUT", "/repos/%s/contents/%s" % (REPO, file_path), put)


if __name__ == "__main__":
    main()
