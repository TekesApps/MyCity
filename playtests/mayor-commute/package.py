"""Pack the offline playtest as one double-clickable HTML document."""
from pathlib import Path
import sys

if __name__ == "__main__":
    source = Path(__file__).resolve().parent
    html = (source / "index.html").read_text(encoding="utf-8")
    css = (source / "style.css").read_text(encoding="utf-8")
    html = html.replace('<link rel="stylesheet" href="style.css">', f"<style>{css}</style>")
    for script in ("morning.js", "dispatch.js", "map.js", "investigate.js"):
        js = (source / script).read_text(encoding="utf-8")
        html = html.replace(f'<script src="{script}"></script>', f"<script>{js}</script>")
    Path(sys.argv[1]).write_text(html, encoding="utf-8")
