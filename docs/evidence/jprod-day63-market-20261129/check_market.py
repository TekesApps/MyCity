"""Financial and physical predictions from the accepted D61 heads and D61 water receipts.

python3 check_market.py STAGE2_ATTEMPT02 on-time|late restored|short 62|63 [CLOSE_JSON]
"""
import argparse
import json
from pathlib import Path


def read(path):
    return json.loads(path.read_bytes())


def keyed(rows):
    return {int(row["id"]): row for row in rows}


def equal(label, actual, expected):
    if actual != expected:
        raise ValueError(f"{label}: got {actual!r}, want {expected!r}")


def subset(label, actual, expected):
    for key, value in expected.items():
        equal(f"{label}.{key}", actual[key], value)


def predict(base, branch, choice, day):
    ops = base / branch / "operations"
    before = read(ops / "before.json")
    water = read(ops / ("finish.json" if choice == "restored" else "drain.json"))
    finish = read(ops / "finish.json")
    world = ops / "world"
    # Paid wage history at the already accepted v241 stage. Midnight D62 cash
    # first enters the window ending D63; this forecast never reads a D62+ output.
    pointer = read(world / "CURRENT.json")
    root = read(world / f"root-{pointer['slot']}.json")
    equal("base.sequence", root["sequence"], finish["sequence"])
    checkpoint = read(world / f"checkpoint-{root['checkpoint']['generation']}.json")
    runtime = json.loads(bytes(checkpoint["engine"]))
    equal("base.water_clock", runtime["timeline"]["progress"]["last_complete"], finish["clock"])
    paydays = {r["day_plus_one"] - 1: r["amounts"][0]
               for r in runtime["world"]["housing"]["paid_wages"]["days"] if r["day_plus_one"]}
    paydays.update({62: 80, 63: 80})
    history = sum(v for d, v in paydays.items() if day - 31 <= d < day)
    raw = before["stocks"]["15"]
    power = keyed(water["stocks"])[3002]
    # One 8h shift provides capacity 100, one raw + 1000 mWh per unit.
    # Each trip serves 25 units over 81 s each way, charged 1 cent/second.
    q = min(100, raw["quantity"], power["quantity"] // 1000)
    freight = (2 * 81 + 24) // 25
    total_wages = (day - 61) * 80
    goods = 10 * q
    # Power tariff and raw cost both 1 cent/q, all 80 wage cents expensed
    # over goods sold plus idle labor. The asset already reached residual.
    margin = goods - 2 * q - 80
    tax = max(0, margin) // 2
    paid_tax = tax if day == 63 else 0
    cash = {int(k): v["cash"] for k, v in before["accounts"].items()}
    cash.update({k: v["cash"] for k, v in keyed(water["accounts"]).items()})
    cash[7] += goods - total_wages - q - paid_tax
    cash[2] += total_wages - goods - freight * q
    cash[1] += paid_tax + freight * q
    cash[3] += q
    power_take = 1000 * q
    power_cost = 0
    if power_take:
        unit, den, offset = power["origin_basis"], power["origin_quantity"], power["offset"]
        power_cost = unit * (offset + power_take) // den - unit * offset // den
    daily_q = q if day == 62 else 0
    potential_demand = 100 if daily_q else 0
    return dict(
        day=day, hire_time=finish["clock"], clock=day * 86400,
        tax=tax, paid_tax=paid_tax, margin=margin, cash=cash, total_wages=total_wages,
        town=dict(day=day, operation_id=21030000 + day, produced=daily_q, actual_sales=daily_q,
                  goods_payments=daily_q * 10, freight=daily_q * freight, utilities=daily_q,
                  reference_need=100, market_demand=potential_demand,
                  unmet_market_demand=potential_demand - daily_q,
                  wages_accrued=80, labor_basis=80 * daily_q // 100,
                  idle_labor_expense=80 - 80 * daily_q // 100, disposal=0, waste=0),
        stocks={1: before["stocks"]["1"]["quantity"], 15: raw["quantity"] - q, 16: 0,
                **{k: s["quantity"] - (power_take if k == 3002 else 0)
                   for k, s in keyed(water["stocks"]).items()}},
        power_basis=power["basis"] - power_cost, plant_fees=water["fees"],
        exports=[before["boot_exports"][0] + power_take, before["boot_exports"][1]],
        exported_basis=before["boot_exported_basis"] + power_cost,
        retained=before["tax"]["retained_earnings_cents"] + margin - tax - (80 if day == 63 else 0),
        assessed=before["tax"]["cumulative_assessed"] + tax, housing=before["housing"],
        wage_window=history, jobs=water["jobs"])


def verify(x, p, choice):
    day = p["day"]
    equal("clock", x["clock"]["last_complete"], p["clock"])
    equal("settled_day", x["town"]["settled_day"], day)
    equal("summary", x["town"]["last_summary"], p["town"])
    pay = x["payroll"]
    subset("contract", pay["spec"], dict(id=24, payer=7, payee=2, hourly_cents=10, ends_at=63*86400))
    subset("payroll", pay, dict(started=p["hire_time"], work_seconds=(day-61)*8*3600,
        accrued=p["total_wages"], billed=p["total_wages"], paid=p["total_wages"],
        working=day == 62, occurrences=day-61))
    equal("cash", {k: a["cash"] for k, a in keyed(x["accounts"]).items()}, p["cash"])
    stocks = keyed(x["stocks"])
    equal("quantity", {k: s["quantity"] for k, s in stocks.items()}, p["stocks"])
    equal("electric_basis", stocks[3002]["basis"], p["power_basis"])
    for k in ["plant_fees", "exports", "exported_basis", "housing", "jobs"]:
        equal(k, x[k], p[k])
    subset("household_wages", x["household_wages"], dict(status="Complete", household_id=7,
        account=2, start_day=day-31, end_day=day, actual_paid_wages=p["wage_window"],
        active_contracts=int(day==62)))
    cursor, = x["town"]["tax_cursors"]
    subset("tax",cursor,dict(company=7, policy_id=21, through_day=day,
        last_operation_id=21030000 + day, cumulative_assessed=p["assessed"],
        retained_earnings_cents=p["retained"]))
    if p["tax"]:
        (claim, source), = x["tax_claims"]
        subset("claim",claim,dict(id=cursor["last_claim_id"], payer=7, payee=1,
            principal=p["tax"], paid=p["paid_tax"], processed=day==63, due=63*86400))
        subset("source",source,dict(company=7, period=62, policy_id=21,
            taxable_basis=p["margin"], assessed=p["tax"], settlement_operation_id=21030062))
    else:
        equal("no_tax_claim",x["tax_claims"],[])
    expected_ids = {115040001} if choice=="restored" else {115040002, 115040003}
    expected_ids.update(21030000 + d for d in range(62, day+1))
    equal("operations", {r["operation_id"] for r in x["operations"]}, expected_ids)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("base", type=Path)
    parser.add_argument("branch", choices=["on-time", "late"])
    parser.add_argument("choice", choices=["restored", "short"])
    parser.add_argument("day", type=int, choices=[62, 63])
    parser.add_argument("result", type=Path, nargs="?")
    args = parser.parse_args()
    prediction = predict(args.base, args.branch, args.choice, args.day)
    if args.result:
        verify(read(args.result), prediction, args.choice)
    print(json.dumps(prediction, sort_keys=True))
