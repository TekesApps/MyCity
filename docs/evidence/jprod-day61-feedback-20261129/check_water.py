"""Independent quantity, carrying-cost and receipt oracle for water.rs.

python3 check_water.py REPO on-time|late [STEP CLI_STDOUT]
STEP: original, drain, generate, generated (before pump retry), repump, finish.
Without STEP and CLI_STDOUT, prints the four predicted states from the checked original.
"""
import hashlib
import json
import sys
from copy import deepcopy
from pathlib import Path

repo, branch, *args = sys.argv[1:]
assert branch in {"on-time", "late"}
base = Path(repo) / "work/finite-city-21-cycles/replay-release01/cities" / branch / "continuous/world"

def checked(path, digest):
    data = path.read_bytes()
    assert hashlib.sha256(data).hexdigest() == digest, path
    return json.loads(data)

ptr = json.loads((base / "CURRENT.json").read_bytes())
root = checked(base / f"root-{ptr['slot']}.json", ptr["root_sha256"])
ck = root["checkpoint"]
idx = checked(base / f"checkpoint-index-{ck['generation']}.json", ck["sha256"])
assert idx["data_sha256"] == {
    "on-time": "56940fb3530018ca0fefd9fc7a62417e6b4e6b40812dfddb0cd971e8089e1d8f",
    "late": "495a95ab36314a142096a0bc32bea6624adf219bca9f7c98ee212605a730a1d3",
}[branch]
snap = checked(base / f"checkpoint-{ck['generation']}.json", idx["data_sha256"])
assert root["sequence"] == snap["sequence"] == 1588 and root["wal_end"] == 0
world = json.loads(bytes(snap["engine"]))["world"]
b = world["boot"]
assert b["profile"] == "pboot-local-development-v2"
rows = {x["value"]["id"]: deepcopy(x["value"]) for x in world["stocks"]["slots"] if x["value"]}
bank = {x["value"]["id"]: x["value"]["cash"] for x in world["accounts"]["slots"] if x["value"]}
fees = b["fees"]
clock = b["time"]
fuel_used = b["fuel_used"]
completed = [j["completed"] for j in b["jobs"]]
operations = {}
states = {}
empty = [0] * 6

def save(stage, *, wip=None, cost=0, inputs=empty):
    states[stage] = dict(
        clock=clock, fees=fees, fuel_used=fuel_used, stocks={str(k): [rows[k][p] for p in
        ("quantity", "basis", "origin_quantity", "origin_basis", "offset")] for k in b["stocks"]},
        cash={str(k): bank[k] for k in [3,4]}, completed=completed.copy(),
        wip=wip, inputs=inputs, cost=cost, operations=operations.copy())

def take(stock, qty):
    row = rows[stock]
    assert qty <= row["quantity"]
    old = row["offset"]
    origin, price = row["origin_quantity"], row["origin_basis"]
    cents = (old + qty) * price // origin - old * price // origin
    row["quantity"] -= qty
    row["offset"] += qty
    row["basis"] -= cents
    return cents

def make(stock, qty, cents):
    row = rows[stock]
    row["quantity"] += qty
    row["basis"] += cents
    row.update(offset=0, origin_quantity=row["quantity"], origin_basis=row["basis"])

def pay(cents):
    global fees
    fees += cents
    bank[3] -= cents
    bank[4] += cents

def pump_start():
    pay(200)
    return 200 + take(3002,100000) + take(3004,600000)

def pump_finish(cents):
    make(3003,600000,cents)
    make(3006,100000,0)
    completed[0] += 1

save("original")
n = rows[3002]["quantity"] // 100000
assert n == {"on-time":1, "late":3}[branch]
for i in range(n):
    operations[str(115030001 + i)] = "pump"
    pump_finish(pump_start())
    clock += 60
operations[str(115030001+n)] = "shortage"
assert rows[3004]["quantity"] >= 600000 and rows[3002]["quantity"] < 100000
save("drain")
pay(300)
gen_cost = 300 + take(3001,1000) + take(3003,60000)
operations["115030005"] = "generator"
clock += 30
save("generate",wip=1,cost=gen_cost,inputs=[1000,0,60000,0,0,0])
make(3002,400000,gen_cost)
make(3005,60000,0)
make(3006,600000,0)
completed[1] += 1
fuel_used += 1000
clock += 30
save("generated")
operations["115030006"] = "pump"
cost = pump_start()
save("repump",wip=0,cost=cost,inputs=[0,100000,0,600000,0,0])
clock += 60
pump_finish(cost)
save("finish")

if not args:
    print(json.dumps({"root": ptr["root_sha256"], "checkpoint":idx["data_sha256"],"states":states},indent=2))
    sys.exit(0)
stage, path = args
want = states[stage]
got = json.loads(Path(path).read_bytes())
for key in ["clock", "fees", "fuel_used"]:
    assert got[key] == want[key], key
stocks = {str(x["id"]): [x[p] for p in ("quantity","basis","origin_quantity","origin_basis","offset")]
          for x in got["stocks"]}
assert stocks == want["stocks"], (stocks,want["stocks"])
assert {str(x["id"]): x["cash"] for x in got["accounts"]} == want["cash"]
assert {x["id"] for x in got["resources"]} == {3101,3102}
for r in got["resources"]:
    assert [r["capacity"],r["reserved"],r["occupied"]] == [1,0,int(want["wip"] is not None)]
for i,job in enumerate(got["jobs"]):
    active = want["wip"] == i
    assert job["phase"] == ("Running" if active else "Idle")
    assert job["completed"] == want["completed"][i]
    assert job["cost"] == (want["cost"] if active else 0)
    assert job["inputs"] == (want["inputs"] if active else empty)
    assert all(bool(t) == active for t in job["tokens"])
ops = {}
for r in got["operations"]:
    op = str(r["operation_id"])
    assert op not in ops and r["actor"] == 0
    a, *rest = r["actions"]
    assert a["kind"] == "boot" and a["command"]["kind"] == "start" and not any(rest)
    facility = a["command"]["facility"]
    if "Err" in r["outcome"]:
        assert facility == "pump" and r["outcome"] == {"Err":{"boot":"Input"}}, r["outcome"]
        ops[op] = "shortage"
    else:
        assert r["outcome"]["Ok"]["operation_id"] == int(op)
        ops[op] = facility
assert ops == want["operations"], (ops,want["operations"])
print(f"{branch} {stage}: stocks with costs, WIP, resources, cash and {len(ops)} original operations match")
