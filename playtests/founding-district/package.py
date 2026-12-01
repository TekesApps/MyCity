"""Embed a Rust planning report in a self-contained, offline district map."""
import json
from pathlib import Path
import sys


if __name__ == "__main__":
    if len(sys.argv) != 3:
        raise SystemExit("用法：python3 package.py REPORT_JSON OUT_HTML")
    report = json.loads(Path(sys.argv[1]).read_text(encoding="utf-8"))
    template = Path(__file__).with_name("index.html").read_text(encoding="utf-8")
    payload = json.dumps(report, ensure_ascii=False, allow_nan=False).replace("<", r"\u003c")
    Path(sys.argv[2]).write_text(template.replace("<!--REPORT_DATA-->", payload), encoding="utf-8")
