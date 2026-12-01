"""Compare the public single-layout command with the complete packaged planning set."""
import json
from itertools import permutations
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

exe = Path(sys.argv[1]).resolve()
with TemporaryDirectory() as directory:
    def run(*args):
        return subprocess.run([exe, "founding-preview", *args], cwd=directory,
                              text=True, capture_output=True)

    all_plans = run()
    all_plans.check_returncode()
    assert run().stdout == all_plans.stdout
    report = json.loads(all_plans.stdout)
    parcels = {p["id"]: p for p in report["parcels"]}
    plans = {(p["home"], p["work"]): p for p in report["plans"]}
    assert len(plans) == len(report["plans"]) == 12
    assert set(plans) == set(permutations(parcels, 2))
    for (home, work), plan in plans.items():
        r = run(home, work)
        r.check_returncode()
        assert json.loads(r.stdout) == plan
        assert plan["river_preserved"] == (not parcels[home]["river"] and not parcels[work]["river"])
        assert plan["commute"]["requested"] == 12 and plan["crew"]["requested"] == 8
        # The two approaches to the mill admit 8 + 9 people in this window.
        if work == "mill":
            assert plan["commute"]["served"] == 12 and plan["crew"]["served"] == 5
        elif work == "west":
            assert plan["crew"]["served"] == 8
    assert any(a["commute"]["seconds"] < b["commute"]["seconds"]
               and a["crew"]["seconds"] > b["crew"]["seconds"]
               for a in plans.values() for b in plans.values())
    for args in [("bank", "bank"), ("gate", "mill"), ("west", "unknown"), ("west",),
                 ("west", "mill", "approve")]:
        denied = run(*args)
        assert denied.returncode != 0 and not denied.stdout and json.loads(denied.stderr)["error"], args
    assert list(Path(directory).iterdir()) == []
    print("12 layouts match direct CLI runs; capacity, tradeoffs, river use, 5 rejections and zero writes verified")
