#!/usr/bin/env python3
"""TEMPORARY CI helper (removed before the v1.4.0 merge).

Collects cargo output on the Windows runner and publishes it to channels the
maintainer can read without the Actions log archive:

1. a commit comment with compiler errors + test results (bounded),
2. check-run annotations for the most important errors,
3. the full raw log as a file on the `ci-logs` branch (via the contents API).

No secrets are read; the build has none.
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

NAMES = ["check", "clippy", "test", "tree-webview2-com", "tree-windows"]

ERROR_RE = re.compile(r"^(error(\[[A-Za-z0-9_]+\])?|warning(\[[^\]]+\])?):")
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
    if not text:
        return []
    lines = text.splitlines()
    blocks = []
    seen = set()
    i = 0
    while i < len(lines):
        stripped = lines[i].strip()
        if ERROR_RE.match(stripped) and "generated" not in stripped and "could not compile" not in stripped:
            key = stripped
            if key in seen:
                i += 1
                continue
            seen.add(key)
            block = lines[i : i + 8]
            blocks.append("\n".join(block))
            i += 4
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


def annotate(title, body):
    body = body.replace("%", "%25").replace("\r", "").replace("\n", "%0A")
    print("::error title=%s::%s" % (title, body[:3900]))


def main():
    logs = {name: read(name) for name in NAMES}
    errors = {}
    tests = []
    for name in ("check", "clippy", "test"):
        text = logs.get(name)
        if text is None:
            errors[name] = ["(no log produced - the step probably crashed before writing it)"]
            continue
        errors[name] = extract_errors(text)
        if name == "test":
            tests = extract_tests(text)

    parts = ["### CI report", "run: " + RUN_URL, "commit: `" + SHA + "`", ""]
    for name in ("check", "clippy", "test"):
        blocks = errors[name]
        parts.append("#### cargo %s - %d diagnostic block(s)" % (name, len(blocks)))
        if not blocks:
            text = logs.get(name)
            parts.append("no errors/warnings found" if text else "log missing")
        for block in blocks[:40]:
            parts.append("```\n" + block + "\n```")
        parts.append("")

    if tests:
        parts.append("#### cargo test summary")
        parts.append("```\n" + "\n".join(tests[:200]) + "\n```")

    trees = []
    for name in ("tree-webview2-com", "tree-windows"):
        text = logs.get(name)
        if text:
            trees.append("#### cargo " + name.replace("tree-", "tree -i "))
            trees.append("```\n" + "\n".join(text.splitlines()[:40]) + "\n```")
    if trees:
        parts.extend(trees)

    message = "\n".join(parts)
    if len(message) > 60000:
        message = message[:60000] + "\n\n(truncated, full log on ci-logs branch)"

    api("POST", "/repos/%s/commits/%s/comments" % (REPO, SHA), {"body": message})

    for name in ("check", "clippy", "test"):
        for block in errors[name][:3]:
            annotate("cargo " + name, block)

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
        api(
            "POST",
            "/repos/%s/git/refs" % REPO,
            {"ref": "refs/heads/ci-logs", "sha": SHA},
        )
    status, body = api(
        "GET",
        "/repos/%s/contents/%s?ref=ci-logs" % (REPO, file_path),
    )
    existing = None
    if status == 200:
        existing = json.loads(body).get("sha")
    put = {"message": "ci log %s" % file_path, "content": encoded, "branch": "ci-logs"}
    if existing:
        put["sha"] = existing
    api("PUT", "/repos/%s/contents/%s" % (REPO, file_path), put)


if __name__ == "__main__":
    main()
