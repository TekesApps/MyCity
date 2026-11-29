"""Exercise both published cities on independent clones, preserving originals and every CLI response."""
import argparse
import copy
import json
import runpy
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
RECOVERY = runpy.run_path(str(HERE.parent / "finite-city-two-cycles-20261129/check_recovery.py"))
BASE = Path("work/finite-city-21-cycles/replay-release01/cities")
EQUIPMENT = ["owner-reserve", "owner-enter", "check-capacity", "check-authority",
             "worker-reserve", "worker-enter", "owner-exit", "worker-exit"]
LEVELS = [(1, 0), (0, 1), (0, 1), (0, 1), (1, 1), (0, 2), (0, 1), (0, 0)]
ACTORS = [7, 7, 2, 2, 2, 2, 7, 2]


def clone(source, dest):
    dest.parent.mkdir(parents=True, exist_ok=True)
    assert not dest.exists(), dest
    subprocess.run(["cp", "-Rc", source, dest], check=True)


def call(exe, world, command, label, fail=None):
    proc = subprocess.run([exe, "finite-city", world, command], capture_output=True, timeout=120)
    output = world.parent / (label + ".json")
    output.write_bytes(proc.stderr if proc.returncode else proc.stdout)
    if fail is not None:
        assert proc.returncode and fail in json.loads(proc.stderr)["error"], (command, proc.stderr)
        return
    assert proc.returncode == 0, (command, proc.stderr)
    return json.loads(proc.stdout)


def water(exe, city, command, name, branch, stage):
    data = call(exe, city, command, name)
    subprocess.run([sys.executable, HERE / "check_water.py", ".", branch, stage,
                    city.parent / (name + ".json")], check=True)
    assert data == call(exe, city, "water-status", name + "-cold")
    return data


def exercise(exe, out, branch):
    original = BASE / branch / "continuous/world"
    main = out / branch / "operations/world"
    clone(original, main)
    original_root = (original / "CURRENT.json").read_bytes()
    before = call(exe, main, "status", "before")
    assert before == json.loads((original.parent / "final-reopen.stdout").read_bytes())
    equipment = call(exe, main, "equipment-status", "equipment-before")
    call(exe, main, "equipment-worker-enter", "bad-equipment-order", "first")
    call(exe, main, "water-generate", "bad-water-order", "first")
    assert equipment == call(exe, main, "equipment-status", "after-bad-order")
    direct = out / branch / "without-controls/world"
    clone(main, direct)
    for name in EQUIPMENT:
        if not name.startswith("check-"):
            direct_end = call(exe, direct, "equipment-" + name, name)
    assert direct_end["resource"] == equipment["resource"] and len(direct_end["tickets"]) == 6
    for i, name in enumerate(EQUIPMENT):
        cmd = "equipment-" + name
        use = call(exe, main, cmd, cmd)
        r = use["resource"]
        assert (r["id"], r["capacity"], r["reserved"], r["occupied"]) == (81, 2, *LEVELS[i])
        assert use["sequence"] == before["sequence"] + i + 1
        assert len(use["tickets"]) == i + 1
        ticket = use["tickets"][-1]
        assert ticket["actor"] == ACTORS[i] and ticket["operation_id"] == 21090001 + i
        if i in (2, 3):
            assert ticket["outcome"] == {"Err": {2:"capacity", 3:"unauthorized"}[i]}
        else:
            assert "Ok" in ticket["outcome"]
        for k in ("accounts", "stocks", "maintenance", "capital"):
            assert use[k] == equipment[k], (i, k)
        assert use == call(exe, main, cmd, cmd + "-retry")
        assert use == call(exe, main, "equipment-status", cmd + "-cold")
    assert use == call(exe, main, "equipment-owner-reserve", "old-reserve")
    water(exe, main, "water-status", "water-before", branch, "original")
    drain = water(exe, main, "water-drain", "drain", branch, "drain")
    assert drain == call(exe, main, "water-drain", "drain-retry")
    generating = water(exe, main, "water-generate", "generate", branch, "generate")
    assert generating == call(exe, main, "water-generate", "generate-retry")
    fine = out / branch / "one-second/world"
    clone(main, fine)
    results = []
    for city, command in ((main, "water-repump"), (fine, "water-repump-fine")):
        repump = water(exe, city, command, "repump", branch, "repump")
        assert repump == call(exe, city, command, "repump-retry")
        finish = water(exe, city, "water-finish", "finish", branch, "finish")
        for old in ("water-drain", "water-generate", command, "water-finish"):
            assert finish == call(exe, city, old, "final-retry-" + old)
        results.append((repump, finish))
    for coarse, ref in zip(*results):
        for key in ["clock", "fees", "fuel_used", "jobs", "stocks", "accounts", "resources"]:
            assert coarse[key] == ref[key], key
        assert ref["sequence"] - coarse["sequence"] == 29
    archive = RECOVERY["archive"]
    genesis, old, roads, _ = archive(original)
    new_genesis, rows, new_roads, engine = archive(main)
    fine_genesis, fine_rows, fine_roads, reference = archive(fine)
    assert genesis == new_genesis == fine_genesis and roads == new_roads == fine_roads
    assert old == rows[:1588] == fine_rows[:1588] and len(old) == 1588
    # The last timeline operation and snapshot revision are provenance. Each must point
    # to its own clock history. A one-second reference has 29 additional actual advances.
    stride = len(fine_rows) - len(rows)
    assert stride == 29
    for state, history in ((engine, rows), (reference, fine_rows)):
        maintenance = state["world"]["facility_work"]["maintenance"]
        last = history[-1]
        assert maintenance["last_operation"] == last["operation_id"]
        assert last["actions"][0]["kind"] == "timeline"
    exact = [copy.deepcopy(e["world"]["facility_work"]) for e in (engine, reference)]
    lower, higher = [v["maintenance"] for v in exact]
    assert higher["last_operation"] - lower["last_operation"] == stride
    assert higher["snapshot"]["base_revision"] - lower["snapshot"]["base_revision"] == stride
    higher["last_operation"] = lower["last_operation"]
    higher["snapshot"]["base_revision"] = lower["snapshot"]["base_revision"]
    assert exact[0] == exact[1]
    fields = ["accounts", "stocks", "boot", "asset_capital", "town", "housing"]
    for key in fields:
        assert engine["world"][key] == reference["world"][key], key
    assert engine["resources"] == reference["resources"] and engine["leases"] == reference["leases"]
    assert original_root == (original / "CURRENT.json").read_bytes()
    end = results[0][1]
    return dict(original_sequence=len(old), road_proofs=len(roads), equipment_operations=8,
                equipment_peak_occupied=2, equipment_denials=["Capacity","Unauthorized"],
                pump_refusal=drain["operations"][-1]["operation_id"],
                final_sequence=len(rows), fine_final_sequence=len(fine_rows),
                fee_change=end["fees"]-before["boot_fees"], final_stocks=end["stocks"],
                end_clock=end["clock"], exact_window_seconds=30, equal_world_fields=fields,
                original_genesis=genesis, new_receipts_sha256=RECOVERY["digest"](RECOVERY["canonical"](rows[len(old):])),
                fine_receipts_sha256=RECOVERY["digest"](RECOVERY["canonical"](fine_rows[len(old):])))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("exe", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    if not __debug__:
        parser.error("run without -O")
    args.output.mkdir()
    report = {b: exercise(args.exe.resolve(), args.output, b) for b in ("on-time", "late")}
    (args.output / "result.json").write_text(json.dumps(report, indent=2) + "\n")
