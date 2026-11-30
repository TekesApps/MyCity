"""Read-only check of the MyCity Issue registry and the two coverage tables in #23."""
import hashlib
import json
from pathlib import Path
import re
import subprocess
import sys

HERE = Path(__file__).resolve().parent
STAGE = {
    "待开发": "stage:todo", "开发中": "stage:developing", "待集成": "stage:integration",
    "待验证": "stage:validation", "阻塞": "stage:blocked", "完成": "stage:done",
}


def read_remote():
    raw = subprocess.check_output([
        "gh", "api", "--paginate", "--slurp",
        "repos/TekesApps/MyCity/issues?state=all&per_page=100",
    ])
    return {row["number"]: row for page in json.loads(raw) for row in page
            if "pull_request" not in row}


def check_table(body, pattern, expected):
    found = {}
    for line in body.splitlines():
        cells = [cell.strip() for cell in line.split("|")]
        if len(cells) < 5 or not re.fullmatch(pattern, cells[1]):
            continue
        key = cells[1]
        if key in found:
            yield f"#23 duplicates {key}"
        found[key] = cells
    if found.keys() != expected.keys():
        yield f"#23 row IDs differ: {sorted(found.keys() ^ expected.keys())}"
    for key in sorted(found.keys() & expected.keys()):
        row, cells = expected[key], found[key]
        issues = row.get("issue_ids_proposed", row["issue_ids"])
        if (set(map(int, re.findall(r"#(\d+)", cells[3]))) != set(issues)
                or cells[2] != row.get("requirement", row.get("scope"))
                or ("ui_boundary_verbatim" in row and cells[4] != row["ui_boundary_verbatim"])):
            yield f"#23 text, Issue links or UI boundary differ for {key}"


def main():
    registry = json.loads((HERE / "registry.json").read_text())
    mapping = json.loads((HERE / "requirements.json").read_text())
    live = read_remote()
    indexed = {row["issue"]: row for row in registry["issues"]}
    errors = []
    if len(indexed) != len(registry["issues"]) or indexed.keys() != live.keys():
        errors.append(f"Issue IDs differ or registry contains duplicates: {sorted(indexed.keys() ^ live.keys())}")
    for n in sorted(indexed.keys() & live.keys()):
        row, remote = indexed[n], live[n]
        labels = {v["name"] for v in remote["labels"]}
        stages = {v for v in labels if v.startswith("stage:")}
        if stages != {STAGE.get(row["stage"])} or (remote["state"] == "closed") != (row["stage"] == "完成"):
            errors.append(f"#{n} stage or open/closed state differs")
        if row["title"] != remote["title"]:
            errors.append(f"#{n} title differs")
        if ("type:defect" in labels) != (n in registry["defects"]):
            errors.append(f"#{n} defect classification differs")
        digest = hashlib.sha256((remote["body"] or "").encode()).hexdigest()
        if row.get("issue_body_sha256") != digest:
            errors.append(f"#{n} body changed or missing fingerprint; review before updating")
    for name, key, pattern in (("requirements", "id", r"REQ\d{2}"),
                               ("capabilities", "capability", r"[GLETUNR]\d{2}")):
        rows = {row[key]: row for row in mapping[name]}
        errors.extend(check_table(live[23]["body"], pattern, rows))
        for logical_id, row in rows.items():
            refs = set(row.get("issue_ids_proposed", row["issue_ids"]))
            if not refs or refs - live.keys():
                errors.append(f"{logical_id} has missing GitHub targets")
    # The wording was transcribed into the product catalogue before the Issue mapping.
    catalogue = (HERE.parents[1] / "product-coverage-and-requirements.md").read_text()
    source = dict(re.findall(r"^\| (REQ\d{2}) \| ([^|]+?) \|", catalogue, re.MULTILINE))
    if source != {row["id"]: row["requirement"] for row in mapping["requirements"]}:
        errors.append("REQ wording or identifiers differ from the original repository catalogue")
    if errors:
        sys.exit("\n".join(errors))
    print(f"{len(live)} Issues, {len(mapping['requirements'])} requirements, "
          f"{len(mapping['capabilities'])} capabilities match GitHub")


if __name__ == "__main__":
    main()
