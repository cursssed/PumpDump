"""Generate tag release notes from the actual commit range, including co-authors."""
import html
import json
import os
from pathlib import Path
import re
import subprocess
import sys
from urllib.parse import quote


def run(*args, stdin=None):
    return subprocess.run(args, input=stdin, stdout=subprocess.PIPE, check=True,
                          encoding="utf-8").stdout.strip()


def release_range(head, tag):
    # Only consider tags reachable from this release.
    previous = run("git", "describe", "--tags", "--abbrev=0", "--always",
                   "--match=v[0-9]*", "--exclude=*-*", f"--exclude={tag}", head)
    if not previous.startswith("v"):
        previous = None
    commits = run("git", "rev-list", "--topo-order",
                  f"{previous}..{head}" if previous else head).splitlines()
    return previous, commits


def changes(repo, commits):
    owner, name = repo.split("/")
    for start in range(0, len(commits), 25):
        batch = commits[start:start + 25]
        # Only full object IDs from git rev-list are interpolated in GraphQL.
        fields = " ".join(
            f'c{i}:object(oid:"{sha}")' +
            '{...on Commit{message authors(first:100){nodes{name user{login}}}}}'
            for i, sha in enumerate(batch)
        )
        query = ('query($owner:String!,$name:String!){repository(owner:$owner,name:$name){'
                 + fields + '}}')
        payload = {"query": query, "variables": {"owner": owner, "name": name}}
        result = json.loads(run("gh", "api", "graphql", "--input", "-",
                                stdin=json.dumps(payload)))["data"]["repository"]
        for i, sha in enumerate(batch):
            yield sha, result[f"c{i}"]


def plain(value):
    # Keep subjects and author names inside their Markdown table cells.
    text = re.sub(r'\S+@\S+\.\S+', '[email]', " ".join(value.split()))
    special = "|`*_[]~" + chr(92)
    return "".join(chr(92) + c if c in special else c for c in html.escape(text, quote=False))


def render(repo, head, tag):
    previous, commits = release_range(head, tag)
    url = f"https://github.com/{repo}"
    people = {}
    rows = []
    for sha, entry in changes(repo, commits):
        names = []
        for author in entry["authors"]["nodes"]:
            login = (author["user"] or {}).get("login")
            label = (f"[@{plain(login)}](https://github.com/{quote(login)})"
                     if login else plain(author["name"]))
            if label and label not in names:
                people.setdefault(label.casefold(), label)
                names.append(label)
        title = plain(entry["message"].partition(chr(10))[0] or "Untitled commit")
        rows.append(f"| [`{sha[:7]}`]({url}/commit/{sha}) | {title} | {', '.join(names)} |")

    contributors = sorted(people.values(), key=lambda label: (not label.startswith("["), label.casefold()))
    lines = [
        "**Windows x64** · Story Mode · VISE GameUI",
        "",
        "Download **PumpDump.asi** below and place it in the `plugins` folder next to `vodka.exe`. "
        f"[Installation guide]({url}/blob/{head}/README.md#installation)",
        "",
        "## Contributors", "",
        " · ".join(contributors) or "No additional contributors.",
        "",
        "## Commits", "",
    ]
    if previous:
        lines += [f"[Compare {plain(previous)} → {plain(tag)}]"
                  f"({url}/compare/{quote(previous, safe='')}...{quote(tag, safe='')})", ""]
    if rows:
        lines += ["| Commit | Change | Author & co-authors |", "| --- | --- | --- |", *rows]
    else:
        lines.append("No new commits since the previous tag.")
    return "\n".join(lines) + "\n"


if __name__ == "__main__":
    revision, tag, output = sys.argv[1:]
    head = run("git", "rev-parse", "--verify", "--end-of-options", revision + "^{commit}")
    Path(output).write_text(render(os.environ["GH_REPO"], head, tag), encoding="utf-8")
