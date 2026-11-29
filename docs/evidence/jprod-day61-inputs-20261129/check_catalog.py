"""Read v0.5.239 day-61 Stores and blueprint sources. Emit the #115 audit to stdout."""
import argparse
import csv
import json
import re
import runpy
import zipfile
from collections import Counter
from pathlib import Path

BLUEPRINT = Path("docs/product-coverage-and-requirements.md")
CATALOG = Path("docs/inputs/product-blueprint/capability-evidence.csv")
REPLAY = Path("docs/evidence/finite-city-two-cycles-20261129")
CITIES = Path("work/finite-city-21-cycles/replay-release01/cities")

# Describes only observations returned by inspect_world. Unlisted rows have no attributed witness.
WITNESSES = {
    "spatial": ("G01 T01", "02 03 04 26", "spatial_maps, allocation, road_proofs"),
    "market": ("E02 E05 T01 U01", "04 18 28 38", "day37_original, action_counts, electricity_exports"),
    "employment": ("L03 E02", "18 19 21", "payroll, action_counts.facility_work"),
    "home_service": ("L02 L05", "19 34 43", "housing_leases, closed_police_deliveries"),
    "asset": ("G03 G05 E01", "12 36 37 40", "maintenance, day61_assessment, tax_cursor"),
    "persistence": ("G07 R02 R03", "04 55", "genesis, engine_sha256, receipts_sha256, road_proofs_sha256"),
}
# The missing input names are the separate, combined acceptance criteria in #115.
COMBINATIONS = [
    ("停车换乘", None, "车辆和车位保管、步行接驳、换乘上下客与收费原票", [73, 75, 77, 78, 79]),
    ("客货联运", "日道路货运原票", "客货共线、站场装卸、多段交接和返运原票", [72, 73, 74, 81]),
    ("访客返程", None, "外来访客身份、到店付费、住宿周转与返程原票", [69, 70, 73]),
    ("共用设备", "原项目7设备停机、付薪保养、两次复位", "不同使用方同时申请同一设备、排队或拒绝、费用与退出", [32, 33, 118]),
    ("能源水质废物", "发电出口和日用能", "处理同批原水、水质变化和污泥废物接收终点", [85, 92, 94, 133]),
    ("法律税费", "第61日资产费用事件和税游标引用同一日结原票", "法源、通知、救济和执行与税费同根", [38, 40, 42, 43]),
    ("同窗误差与保存", "已验证的连续档原票、引擎和历史同源中断对照", "同窗口精细参考、预定误差判据及资源预算与保存联验", [107, 109, 110, 114]),
]


def catalog(repo):
    ledger = json.loads((repo / "docs/inputs/issue-ledger/requirements.json").read_bytes())
    reqs = {r["id"]: r for r in ledger["requirements"]}
    caps = {r["capability"]: r for r in ledger["capabilities"]}
    lines = (repo / BLUEPRINT).read_text().splitlines()
    rows = {}
    for line_number, line in enumerate(lines, 1):
        parts = [s.strip() for s in line.strip("|").split("|")]
        if re.fullmatch(r"REQ\d\d|[GLETUNR]\d\d", parts[0]):
            key, title, mapping, criterion = parts
            assert key not in rows
            claims = [name for name, (cap, req, _) in WITNESSES.items()
                      if key in cap.split() or key in ["REQ" + n for n in req.split()]]
            owners = (reqs[key] if key.startswith("REQ") else caps[key])["issue_ids"]
            rows[key] = dict(title=title, criterion=criterion, issues=owners,
                             blueprint=f"{BLUEPRINT}:{line_number}", witnesses=claims,
                             full_contract="not_verified")
            if key.startswith("REQ"):
                rows[key].update(mapping=mapping, ui_boundary=reqs[key]["ui_boundary_verbatim"])
    assert set(rows) == reqs.keys() | caps.keys()
    assert len(reqs) == 61 and len(caps) == 37
    with (repo / CATALOG).open() as stream:
        reader = csv.DictReader(stream)
        axes = reader.fieldnames[3:]
        assert len(set(axes)) == 9
        seen = set()
        for row in reader:
            cap = row["capability"]
            assert cap not in seen and cap in caps
            seen.add(cap)
            design = (repo / row["design"]).read_text().splitlines()
            assert cap in design[int(row["section_line"]) - 1]
            for axis in axes:
                path, number = row[axis].rsplit(":", 1)
                assert path == row["design"] and design[int(number) - 1].startswith(f"| {axis} |")
            rows[cap]["axis_sources"] = {axis: row[axis] for axis in axes}
        assert seen == caps.keys()
    return rows


def inspect_world(world, expected, api):
    digest, canonical = api["digest"], api["canonical"]
    genesis_hash, receipts, roads, engine = api["archive"](world)
    assert genesis_hash == expected["genesis"] == digest((world / "genesis.json").read_bytes())
    assert digest(canonical(receipts)) == expected["all_receipts_sha256"]
    assert digest(canonical(engine)) == expected["identical_engine_sha256"]
    assert digest(canonical(roads)) == expected["road_proofs_sha256"]
    genesis = json.loads((world / "genesis.json").read_bytes())
    opening = json.loads(bytes(genesis["opening"]))
    spatial = (world / "spatial-input.json").read_bytes()
    assert digest(spatial) == genesis["spatial"]["input_sha256"]
    assert digest((world / "spatial-height.png").read_bytes()) == genesis["spatial"]["png_sha256"]
    scene = json.loads(spatial)["scene"]
    allocation = bytes(opening["town"]["transport_allocation_sha256"]).hex()
    allocation_bytes = (world / f"town-allocation-{allocation}.json").read_bytes()
    assert digest(allocation_bytes) == allocation
    w = engine["world"]
    actions = Counter(a["kind"] for row in receipts if "Ok" in row["outcome"]
                      for a in filter(None, row["actions"]))
    by_operation = {r["operation_id"]: r for r in receipts}
    shop, = opening["town"]["shops"]
    daily = {r["outcome"]["Ok"]["town"]["day"]: r for r in receipts
             if r["outcome"].get("Ok", {}).get("town")}
    markets = {}
    for day, proof_hash in roads.items():
        proof = json.loads((world / f"town-proof-{proof_hash}.json").read_bytes())
        assert proof["service_day"] == day and bytes(proof["allocation_profile_sha256"]).hex() == allocation
        row = daily[day]
        assert any(a and a.get("proof_sha256") == list(bytes.fromhex(proof_hash)) for a in row["actions"])
        market = row["outcome"]["Ok"]["town"]
        assert market["actual_sales"] + market["unmet_market_demand"] == market["market_demand"]
        assert market["goods_payments"] == market["actual_sales"] * shop["shelf_price_per_q"]
        assert market["wages_accrued"] == market["labor_basis"] + market["idle_labor_expense"]
        served = {d["source_id"]: d["served_people"] for d in proof["assignment"]["demand_outcomes"]}
        partition, = proof["partitions"]
        completed_trips = min(served[partition["outbound_source"]], served[partition["return_source"]])
        assert market["actual_sales"] <= completed_trips * partition["goods_per_trip"]
        markets[day] = market
    tax, = w["town"]["state"]["tax_cursors"]
    last = by_operation[tax["last_operation_id"]]
    assert tax["through_day"] == w["town"]["state"]["settled_day"] == last["outcome"]["Ok"]["town"]["day"] == 61
    assessment = last["asset_capital_context"]["event"]
    assert assessment["kind"] == "assessment" and assessment["expense"] > 0
    maintenance = w["facility_work"]["maintenance"]
    component, = maintenance["snapshot"]["components"]
    assert component["service_done"] == 2 and maintenance["outage"]["restored_at"] > maintenance["outage"]["started_at"]
    delivery = w["service_needs"]["delivery"]["domain"]["tasks"]
    closed = [t["delivery_id"] for t in delivery if t["phase"] == "Closed" and t["need"]["kind"] == "Police"]
    assert closed and actions["housing_lease"] and w["boot"]["local_electricity_exported"] > 0
    assert w["region"] is None
    return dict(genesis=genesis_hash, opening_rules=genesis["rules_identity"], scope=w["scope"],
                root_sha256=json.loads((world / "CURRENT.json").read_bytes())["root_sha256"],
                engine_sha256=expected["identical_engine_sha256"], receipts_sha256=expected["all_receipts_sha256"],
                road_proofs_sha256=expected["road_proofs_sha256"], receipts=len(receipts), road_proofs=len(roads),
                spatial_maps=[scene[k]["map"] for k in ("map", "neighbor")],
                allocation=allocation, allocation_scope=json.loads(allocation_bytes)["allocation_scope"],
                region_registry=None, registered_regional_cities=0, activated_regional_cities=[],
                town_city=opening["housing"]["city_id"], people=opening["member_activity"]["total_people"],
                town_households=sum(h["households"] for h in opening["town"]["households"]),
                dwellings=len(opening["housing"]["dwellings"]), accounts=w["accounts"]["live"],
                stock_records=w["stocks"]["live"], action_counts=dict(sorted(actions.items())),
                day37_original=markets[37], day61_assessment=assessment, tax_cursor=tax,
                maintenance=dict(project=maintenance["opening"]["project"], services_completed=component["service_done"],
                                 outage=maintenance["outage"]),
                electricity_exports=w["boot"]["local_electricity_exported"], payroll=w["town"]["state"]["payroll"],
                housing_leases=actions["housing_lease"], closed_police_deliveries=closed)


def separate_regional_reference(repo, digest):
    source = Path("docs/evidence/m0-t13a-assembly")
    result = json.loads((repo / source / "reference-result.json").read_bytes())
    opening = (repo / "fixtures/m0-t13a-full-opening-candidate.json").read_bytes()
    assert digest(opening) == result["opening_sha256"]
    with zipfile.ZipFile(repo / source / "reference.zip") as archive:
        final = archive.read("final-engine.json")
    assert digest(final) == result["final_checkpoint_sha256"]
    region = json.loads(final)["world"]["region"]
    ids = [city["id"] for city in region["cities"] if city]
    assert ids == [city["id"] for city in json.loads(opening)["region"]["cities"]]
    assert len(set(ids)) == result["counts"]["cities"] == 8
    return dict(source=str(source), source_opening_sha256=result["opening_sha256"],
                source_engine_sha256=digest(final), registered_ids=ids, active_at_end=region["active_city"],
                all_eight_switched="not_verified", joined_to_day61=False)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--repo", type=Path, default=Path.cwd())
    parser.add_argument("--cities", type=Path, help="Directory with both v0.5.239 continuous Stores")
    args = parser.parse_args()
    if not __debug__:
        parser.error("assertions required; run without -O")
    repo = args.repo.resolve()
    cities = args.cities or repo / CITIES
    expected = json.loads((repo / REPLAY / "comparison.json").read_bytes())["branches"]
    api = runpy.run_path(str(repo / REPLAY / "check_recovery.py"))
    observations = {b["choice"]: inspect_world(cities / b["choice"] / "continuous/world", b, api)
                    for b in expected}
    a, b = observations["on-time"], observations["late"]
    assert a["genesis"] == b["genesis"] and a["engine_sha256"] != b["engine_sha256"]
    assert (a["day37_original"]["actual_sales"], b["day37_original"]["actual_sales"]) == (81, 100)
    assert (a["tax_cursor"]["cumulative_assessed"], b["tax_cursor"]["cumulative_assessed"]) == (2684, 2272)
    report = dict(baseline="v0.5.239", stores=observations,
                  separate_regional_reference=separate_regional_reference(repo, api["digest"]),
                  witness_fields={k: v[2] for k, v in WITNESSES.items()}, matrix=catalog(repo),
                  jprod_targets=json.loads((repo / "docs/inputs/product-blueprint/reference-values.json").read_bytes())["jprod_1"],
                  combinations=[dict(name=n, partial=p, missing=m, issues=i, full_contract="blocked")
                                for n, p, m, i in COMBINATIONS])
    print(json.dumps(report, indent=2, ensure_ascii=False))


if __name__ == "__main__":
    main()
