"""Replay the day-62/63 market from both pinned day-61 originals with identical hire times."""
import argparse
import hashlib
import json
import runpy
from pathlib import Path

HERE = Path(__file__).resolve().parent
COMMON = runpy.run_path(str(HERE.parent / "jprod-day61-feedback-20261129/check_feedback.py"))
RECOVERY = COMMON["RECOVERY"]
call, clone = COMMON["call"], COMMON["clone"]


def chain(world, ancestor):
    root = RECOVERY["live_root"](world)
    assert root and root["wal_end"] == 0
    prev = root["checkpoint"]
    base = RECOVERY["live_root"](ancestor)
    assert base and root["genesis_sha256"] == base["genesis_sha256"]
    end = root["sequence"]
    rows, roads = [], {}
    engine = None
    while prev != base["checkpoint"]:
        generation = prev["generation"]
        idxraw = (world / f"checkpoint-index-{generation}.json").read_bytes()
        assert hashlib.sha256(idxraw).hexdigest() == prev["sha256"]
        idx = json.loads(idxraw)
        raw = (world / f"checkpoint-{generation}.json").read_bytes()
        assert hashlib.sha256(raw).hexdigest() == idx["data_sha256"]
        ck = json.loads(raw)
        assert ck["genesis_sha256"] == base["genesis_sha256"] and ck["sequence"] == end
        if engine is None:
            engine = json.loads(bytes(ck["engine"]))
        batch = ck["receipts"]
        assert [r["operation_id"] for r in batch] == idx["operations"]
        end -= len(batch)
        rows = batch + rows
        assert idx["previous"] == ck["previous"]
        prev = idx["previous"]
    assert end == base["sequence"] == 1588
    assert len({r["operation_id"] for r in rows}) == len(rows)
    for row in rows:
        for act in filter(None, row["actions"]):
            if act["kind"] == "town_transport_settle":
                day = act["service_day"]
                assert day not in roads and row["outcome"]["Ok"]["town"]["day"] == day
                digest = bytes(act["proof_sha256"]).hex()
                proof = (world / f"town-proof-{digest}.json").read_bytes()
                assert hashlib.sha256(proof).hexdigest() == digest
                roads[day] = digest
    assert set(roads) == {62,63}
    return rows, roads, engine


def run_path(exe, folder, source, midpoint, branch, restored, baseline):
    path = folder / "world"
    clone(midpoint, path)
    name = "restored" if restored else "short"
    if restored:
        for act in ["water-generate","water-repump","water-finish"]:
            call(exe,path,act,act)
    oracle = runpy.run_path(str(HERE / "check_market.py"))
    choice = "market-hire-" + name
    start = call(exe,path,choice,"hire")
    assert start == call(exe,path,choice,"hire-retry")
    call(exe,path,"market-hire-" + ("short" if restored else "restored"),"switch-refused","other")
    if not restored:
        call(exe,path,"water-generate","generation-refused","short")
    assert start == call(exe,path,"market-status","hire-cold")
    assert start["payroll"]["spec"]["id"] == 24
    assert start["payroll"]["spec"]["ends_at"] == 63*86400
    call(exe,path,"market-close-63","premature","62")
    shift = call(exe,path,"market-shift","shift")
    assert shift == call(exe,path,"market-status","shift-cold")
    interrupted = folder / "recovery/world"
    if restored:
        clone(path,interrupted)
        pid,observed = RECOVERY["cut"](exe,interrupted,"market-close-62","cut",shift["sequence"]+2)
        cold = call(exe,interrupted,"market-status","reopen-after-cut")
        assert cold["sequence"] >= observed and cold["town"]["settled_day"] == 61
        assert shift["clock"]["last_complete"] <= cold["clock"]["last_complete"] < 62*86400
    daily = []
    for day in (62,63):
        cmd = f"market-close-{day}"
        state = call(exe,path,cmd,f"day{day}")
        assert state == call(exe,path,cmd,f"day{day}-retry")
        assert state == call(exe,path,"market-status",f"day{day}-cold")
        if restored:
            assert state == call(exe,interrupted,cmd,f"day{day}-resumed")
        oracle["verify"](state,oracle["predict"](baseline,branch,name,day),name)
        daily.append(state["town"]["last_summary"])
    rows,roads,engine = chain(path,source)
    if restored:
        assert (rows,roads,engine) == chain(interrupted,source)
    return dict(hired_at=start["payroll"]["started"], daily=daily, payroll=state["payroll"],
                taxes=state["tax_claims"], final_sequence=state["sequence"], roads=roads,
                incremental_receipts_sha256=RECOVERY["digest"](RECOVERY["canonical"](rows)),
                final_engine_sha256=RECOVERY["digest"](RECOVERY["canonical"](engine)),
                cut=dict(pid=pid,observed=observed,reopened=cold["sequence"]) if restored else None)


def exercise(exe,out,branch,baseline):
    source = COMMON["BASE"] / branch / "continuous/world"
    base = out / branch / "base/world"
    clone(source,base)
    assert call(exe,base,"status","start") == json.loads((source.parent/"final-reopen.stdout").read_bytes())
    original = (source/"CURRENT.json").read_bytes()
    for cmd in ["equipment-"+x for x in COMMON["EQUIPMENT"]]+["water-drain"]:
        call(exe,base,cmd,cmd)
    result = {k:run_path(exe,out/branch/k,source,base,branch,k=="restored",baseline) for k in ["short","restored"]}
    a,b = result.values()
    assert a["hired_at"] == b["hired_at"] and a["payroll"] == b["payroll"]
    assert a["roads"] == b["roads"] and original == (source/"CURRENT.json").read_bytes()
    return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("exe",type=Path)
    parser.add_argument("output",type=Path)
    parser.add_argument("--water-reference", type=Path,
                        default=Path("work/jprod115-day61/stage2/attempt03"),
                        help="accepted output directory from check_feedback.py")
    args=parser.parse_args()
    if not __debug__:
        parser.error("run without -O")
    args.output.mkdir()
    result={b:exercise(args.exe.resolve(),args.output,b,args.water_reference) for b in ["on-time","late"]}
    (args.output/"result.json").write_text(json.dumps(result,indent=2)+"\n")
