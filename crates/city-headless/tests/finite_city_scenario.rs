//! #21: both player decisions through the shipping executable and one save per city.
use mycity_core::{market_access::TransportProofAsset, sha256, timeline::DAY, transaction::Action};
use serde_json::{json, Value};
use std::{
    env,
    fs::{self, File},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const COMMISSION: u64 = 61_200;
const DUE: u64 = 30 * DAY + COMMISSION;
const STOP: u64 = DUE + 2_161;
const FINISH: u64 = STOP + 601 + 1_799;

struct City {
    executable: PathBuf,
    evidence: PathBuf,
    world: PathBuf,
    invocations: u32,
}

impl City {
    fn run(&mut self, action: &str, succeeds: bool) -> Value {
        self.invocations += 1;
        let prefix = format!("{:02}-{action}", self.invocations);
        let stdout = self.evidence.join(format!("{prefix}.stdout"));
        let stderr = self.evidence.join(format!("{prefix}.stderr"));
        let mut child = Command::new(&self.executable)
            .arg("finite-city")
            .arg(&self.world)
            .arg(action)
            .stdin(Stdio::null())
            .stdout(File::create(&stdout).unwrap())
            .stderr(File::create(&stderr).unwrap())
            .spawn()
            .unwrap();
        let started = Instant::now();
        let status = loop {
            if let Some(status) = child.try_wait().unwrap() {
                break status;
            }
            if started.elapsed() > Duration::from_secs(180) {
                child.kill().unwrap();
                child.wait().unwrap();
                panic!("{action} timed out, see {}", self.evidence.display());
            }
            std::thread::sleep(Duration::from_millis(20));
        };
        fs::write(
            self.evidence.join(format!("{prefix}.process.json")),
            json!({"pid": child.id(), "exit": status.code(), "seconds": started.elapsed().as_secs_f64()})
                .to_string(),
        )
        .unwrap();
        let stdout = fs::read_to_string(stdout).unwrap();
        let stderr = fs::read_to_string(stderr).unwrap();
        assert_eq!(
            status.success(),
            succeeds,
            "{action}: {status}\n{stdout}\n{stderr}"
        );
        if succeeds {
            serde_json::from_str(&stdout).unwrap_or_else(|e| panic!("{action}: {e}\n{stdout}"))
        } else {
            assert!(status.code().is_some(), "{action} terminated by a signal");
            assert!(stdout.trim().is_empty(), "{action}: {stdout}");
            let error: Value =
                serde_json::from_str(&stderr).unwrap_or_else(|e| panic!("{action}: {e}\n{stderr}"));
            assert!(
                error["error"].as_str().is_some_and(|s| !s.is_empty()),
                "{error}"
            );
            error
        }
    }

    fn stage(&mut self, action: &str, previous: Option<&Value>, phase: &str) -> Value {
        let snapshot = self.run(action, true);
        assert_eq!(snapshot["phase"], phase);
        let sequence = snapshot["sequence"].as_u64().unwrap();
        let hash = snapshot["state_hash"].as_str().unwrap();
        assert!(hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit()));
        if let Some(previous) = previous {
            assert!(sequence > previous["sequence"].as_u64().unwrap());
            assert_ne!(snapshot["state_hash"], previous["state_hash"]);
        } else {
            assert!(sequence > 0);
        }
        assert_eq!(
            self.run("status", true),
            snapshot,
            "cold open after {action}"
        );
        assert_eq!(self.run(action, true), snapshot, "retry of {action}");
        assert_eq!(
            self.run("status", true),
            snapshot,
            "cold open after retry of {action}"
        );
        snapshot
    }

    fn reject(&mut self, action: &str, snapshot: &Value) {
        self.run(action, false);
        assert_eq!(
            self.run("status", true),
            *snapshot,
            "rejected {action} changed the save"
        );
    }
}

fn cash(status: &Value, account: &str) -> i64 {
    status["accounts"][account]["cash"].as_i64().unwrap()
}

fn stock(status: &Value, id: &str, quantity: i64, basis: i64) {
    let row = &status["stocks"][id];
    assert_eq!(row["quantity"], quantity, "stock {id}");
    assert_eq!(row["basis"], basis, "stock {id}");
}

fn capacity(status: &Value, operating: u32) {
    assert_eq!(
        status["resources"]["81"],
        json!({
            "id": 81, "capacity": operating, "reserved": 0, "occupied": 0,
        })
    );
    assert_eq!(
        status["resources"]["1592"],
        json!({
            "id": 1592, "capacity": 4, "reserved": 0, "occupied": 0,
        })
    );
}

fn condition(status: &Value, basis_points: u16, due: bool, suspended: bool) {
    let row = &status["maintenance"];
    assert_eq!(row["commissioned_at"], COMMISSION);
    assert_eq!(row["strategy_version"], 3);
    assert_eq!(row["condition_bps"], basis_points);
    assert_eq!(row["due"], due);
    assert_eq!(row["suspended"], suspended);
}

fn tax(status: &Value, day: u64, assessed: i64, retained: i64) {
    assert_eq!(status["town_day"], day);
    let row = &status["tax"];
    assert_eq!(row["company"], 7);
    assert_eq!(row["policy_id"], 21);
    assert_eq!(row["through_day"], day);
    assert_eq!(row["cumulative_assessed"], assessed);
    assert_eq!(row["retained_earnings_cents"], retained);
}

fn road_proof(world: &Path, digest: &Value, day: u64) {
    let digest: [u8; 32] = serde_json::from_value(digest.clone()).unwrap();
    let hex = digest
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    let bytes = fs::read(world.join(format!("town-proof-{hex}.json"))).unwrap();
    assert_eq!(sha256(&bytes), hex);
    let proof: TransportProofAsset = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(proof.service_day, day);
    assert_eq!(proof.profile_id, 1);
    assert!(proof.assignment.matches(&proof.opening));
    for source in [101, 102] {
        let trip = proof
            .assignment
            .demand_outcomes
            .iter()
            .find(|trip| trip.source_id == source)
            .unwrap();
        assert_eq!(trip.served_people, 4, "day {day}, road demand {source}");
    }
}

fn labor(status: &Value, ended: u64, seconds: u64, earned: u64, paid: u64, remainder: u16) {
    assert_eq!(
        status["labor"],
        json!({
            "id": 22, "device_id": 7, "members": {"start": 0, "end": 4},
            "phase": "stopped", "started": DUE, "settled": ended,
            "work_seconds": seconds, "earned_cents": earned, "paid_cents": paid,
            "wage_remainder": remainder,
        })
    );
    assert_eq!(status["accounts"]["7"]["protected"], earned - paid);
}

#[test]
fn finite_city_decisions_survive_cold_processes_and_conserve_actual_accounts() {
    let base = Path::new("/Volumes/HP P900/dev/MyCity/work")
        .canonicalize()
        .unwrap();
    let parent = PathBuf::from(env::var_os("MYCITY_FINITE_SCENARIO_ROOT").unwrap())
        .canonicalize()
        .unwrap();
    assert!(parent.starts_with(&base));
    let executable = PathBuf::from(
        env::var_os("MYCITY_FINITE_SCENARIO_EXE")
            .unwrap_or_else(|| env!("CARGO_BIN_EXE_mycity-headless").into()),
    )
    .canonicalize()
    .unwrap();
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let evidence = parent.join(format!("finite-city-{}-{unique}", std::process::id()));
    fs::create_dir(&evidence).unwrap();
    println!("RETAINED_FINITE_SCENARIO={}", evidence.display());
    fs::write(
        evidence.join("executable.json"),
        json!({
            "path": executable,
            "sha256": sha256(&fs::read(&executable).unwrap()),
        })
        .to_string(),
    )
    .unwrap();

    let mut commissioned = None;
    for (choice, other, day3_sales, assessed, retained, raw, power, power_basis) in [
        ("on-time", "refill-late", 100, 600, 317, 606, 368_000, 673),
        ("late", "refill-on-time", 68, 472, 189, 638, 400_000, 730),
    ] {
        let path = evidence.join(choice);
        fs::create_dir(&path).unwrap();
        let mut city = City {
            executable: executable.clone(),
            world: path.join("world"),
            evidence: path,
            invocations: 0,
        };
        let refill = format!("refill-{choice}");
        let initial = city.stage("init", None, "commissioned");
        if let Some(expected) = &commissioned {
            assert_eq!(&initial["state_hash"], expected);
        }
        commissioned = Some(initial["state_hash"].clone());
        assert_eq!(initial["game_seconds"], COMMISSION);
        assert_eq!(initial["refill"], Value::Null);
        assert_eq!(initial["day3"], Value::Null);
        assert_eq!(
            initial["next_commands"],
            json!(["refill-on-time", "refill-late"])
        );
        assert_eq!(initial["housing"]["consumed_offer_ids"], json!([901]));
        let trip = &initial["service"]["delivery"]["trips"][0];
        assert_eq!(trip["household"], 7);
        assert_eq!(trip["motion"], "Finished");
        assert_eq!(initial["capital"]["basis"], 28_916);
        assert_eq!(initial["capital"]["charged"], 0);
        assert_eq!(cash(&initial, "7"), 100_000 - 28_816);
        assert_eq!(initial["boot_fees"], 500);
        assert_eq!(initial["generator"]["completed"], 1);
        stock(&initial, "15", 900, 900);
        stock(&initial, "3002", 262_000, 479);
        stock(&initial, "3003", 522_000, 261);
        capacity(&initial, 2);
        for premature in ["service-start", "service-resume", "settle"] {
            city.reject(premature, &initial);
        }

        let supplied = city.stage(&refill, Some(&initial), "refilled");
        assert_eq!(supplied["refill"], choice);
        assert_eq!(supplied["next_commands"], json!(["service-start"]));
        assert_eq!(supplied["game_seconds"], 4 * DAY);
        let day3 = &supplied["day3"];
        assert_eq!(day3["day"], 3);
        assert_eq!(day3["actual_sales"], day3_sales);
        assert_eq!(day3["produced"], day3_sales);
        assert_eq!(day3["goods_payments"], day3_sales * 10);
        assert_eq!(day3["freight"], day3_sales * 7);
        assert_eq!(day3["utilities"], day3_sales);
        assert_eq!(day3["wages_accrued"], 80);
        assert_eq!(day3["labor_basis"], if choice == "late" { 54 } else { 80 });
        assert_eq!(
            day3["idle_labor_expense"],
            if choice == "late" { 26 } else { 0 }
        );
        assert_eq!(supplied["day3_operation"], day3["operation_id"]);
        assert!(supplied["day3_operation"].as_u64().unwrap() > 0);
        let Action::TownTransportSettle {
            profile_id: 1,
            service_day: 3,
            proof_sha256,
            ..
        } = serde_json::from_value(supplied["day3_proof"].clone()).unwrap()
        else {
            panic!(
                "third close was not the original road settlement: {}",
                supplied["day3_proof"]
            );
        };
        road_proof(&city.world, &json!(proof_sha256), 3);
        assert_eq!(supplied["road_proof"]["issued_day"], 4);
        road_proof(
            &city.world,
            &supplied["road_proof"]["issued_proof_sha256"],
            4,
        );
        assert_eq!(supplied["last_sales"], 0);
        assert_eq!(supplied["last_freight"], 0);
        tax(&supplied, 4, assessed, retained);
        let total_sales = 94 + 100 + day3_sales;
        let company_cash = cash(&initial, "7") - 235 - total_sales + total_sales * 10 - assessed;
        assert_eq!(cash(&supplied, "7"), company_cash);
        assert_eq!(
            cash(&supplied, "1") - cash(&initial, "1"),
            total_sales * 7 + assessed
        );
        assert_eq!(
            cash(&supplied, "2") - cash(&initial, "2"),
            235 - total_sales * 17
        );
        assert_eq!(
            cash(&supplied, "3") - cash(&initial, "3"),
            total_sales - 300
        );
        assert_eq!(cash(&supplied, "4") - cash(&initial, "4"), 300);
        assert_eq!(supplied["boot_fees"], 800);
        let payroll = &supplied["payroll"];
        assert_eq!(payroll["spec"]["id"], 21);
        assert_eq!(payroll["spec"]["ends_at"], 3 * DAY);
        assert_eq!(payroll["last_accrual"], 4 * DAY);
        assert_eq!(payroll["work_seconds"], 84_900);
        assert_eq!(payroll["accrued"], 235);
        assert_eq!(payroll["billed"], 235);
        assert_eq!(payroll["paid"], 235);
        assert_eq!(payroll["occurrences"], 3);
        assert_eq!(payroll["remainder"], 3_000);
        assert_eq!(payroll["working"], false);
        assert_eq!(payroll["next_due"], Value::Null);
        assert_eq!(supplied["generator"]["phase"], "Idle");
        assert_eq!(supplied["generator"]["completed"], 2);
        assert_eq!(supplied["generator"]["cost"], 0);
        assert_eq!(supplied["capital"]["charged"], 1_200);
        stock(&supplied, "15", raw, raw);
        stock(&supplied, "16", 0, 0);
        stock(&supplied, "3001", 3_000, 1_200);
        stock(&supplied, "3002", power, power_basis);
        stock(&supplied, "3003", 462_000, 231);
        stock(&supplied, "3004", 5_400_000, 0);
        stock(&supplied, "3005", 120_000, 0);
        stock(&supplied, "3006", 1_300_000, 0);
        assert_eq!(
            supplied["boot_exports"],
            json!([total_sales * 1_000 + 138_000, 18_000])
        );
        // Opening basis of 2,100 and paid fees of 800 end in the final pools
        // or in the utilities already consumed by police, construction and Town.
        assert_eq!(
            supplied["boot_exported_basis"],
            2_900 - 1_200 - power_basis - 231
        );
        city.reject(other, &supplied);

        let paused = city.stage("service-start", Some(&supplied), "service-paused");
        assert_eq!(paused["game_seconds"], STOP);
        assert_eq!(paused["refill"], choice);
        assert_eq!(paused["next_commands"], json!(["service-resume"]));
        assert_eq!(paused["capital"]["charged"], 1_200);
        assert_eq!(paused["capital"]["subsequent_expense"], 4_814);
        assert_eq!(paused["capital"]["charged_subsequent_expense"], 0);
        tax(&paused, 30, assessed, retained);
        capacity(&paused, 0);
        condition(&paused, 9_796, true, true);
        labor(&paused, STOP, 2_161, 4_802, 1_000, 800);
        stock(&paused, "15", raw - 12, raw - 12);
        assert_eq!(cash(&paused, "7"), company_cash - 1_000);
        assert_eq!(cash(&paused, "2"), cash(&supplied, "2") + 1_000);
        city.reject("settle", &paused);

        let restored = city.stage("service-resume", Some(&paused), "service-restored");
        assert_eq!(restored["game_seconds"], FINISH);
        assert_eq!(restored["refill"], choice);
        assert_eq!(restored["next_commands"], json!(["settle"]));
        assert_eq!(restored["capital"]["subsequent_expense"], 8_825);
        assert_eq!(restored["capital"]["charged_subsequent_expense"], 0);
        tax(&restored, 30, assessed, retained);
        capacity(&restored, 2);
        condition(&restored, 9_900, false, false);
        labor(&restored, FINISH, 3_960, 8_800, 8_800, 0);
        stock(&restored, "15", raw - 25, raw - 25);
        assert_eq!(cash(&restored, "7"), company_cash - 8_800);
        assert_eq!(cash(&restored, "2"), cash(&supplied, "2") + 8_800);

        let settled = city.stage("settle", Some(&restored), "settled");
        assert_eq!(settled["game_seconds"], 31 * DAY);
        assert_eq!(settled["refill"], choice);
        assert_eq!(
            settled["next_commands"],
            json!(["renew-on-time", "renew-late"])
        );
        // Timeline walks expired payroll rows to each completed clock boundary.
        // The closed contract's work, billing and payments stay fixed.
        let mut expected_payroll = payroll.clone();
        for (snapshot, at) in [(&paused, STOP), (&restored, FINISH), (&settled, 31 * DAY)] {
            expected_payroll["last_accrual"] = json!(at);
            assert_eq!(snapshot["payroll"], expected_payroll, "Payroll at {at}");
        }
        assert_eq!(settled["day3"], *day3);
        assert_eq!(settled["last_sales"], 0);
        assert_eq!(settled["last_freight"], 0);
        assert_eq!(settled["road_proof"]["issued_day"], 31);
        road_proof(
            &city.world,
            &settled["road_proof"]["issued_proof_sha256"],
            31,
        );
        tax(&settled, 31, assessed, retained - 8_825);
        assert_eq!(
            settled["tax"]["last_claim_id"],
            restored["tax"]["last_claim_id"]
        );
        assert_eq!(settled["capital"]["commissioned_at"], COMMISSION);
        assert_eq!(settled["capital"]["basis"], 28_916);
        assert_eq!(settled["capital"]["charged"], 1_200);
        assert_eq!(settled["capital"]["subsequent_expense"], 8_825);
        assert_eq!(settled["capital"]["charged_subsequent_expense"], 8_825);
        assert_eq!(settled["capital"]["stopped_at"], Value::Null);
        capacity(&settled, 2);
        condition(&settled, 9_898, false, false);
        assert_eq!(settled["labor"], restored["labor"]);
        assert_eq!(settled["stocks"], restored["stocks"]);
        assert_eq!(cash(&settled, "7"), cash(&restored, "7"));
        assert_eq!(cash(&settled, "1"), cash(&restored, "1") + 1_000);
        assert_eq!(cash(&settled, "2"), cash(&restored, "2") - 1_000);
        let cash_total: i64 = settled["accounts"]
            .as_object()
            .unwrap()
            .values()
            .map(|account| account["cash"].as_i64().unwrap())
            .sum();
        assert_eq!(cash_total, 3_100_000);

        for completed in ["init", refill.as_str(), "service-start", "service-resume"] {
            assert_eq!(
                city.run(completed, true),
                settled,
                "retry of {completed} after final settlement"
            );
        }
        city.reject(other, &settled);
    }
}
