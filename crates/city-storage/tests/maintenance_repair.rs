//! #159 through the real Store, original receipts, and cold process restoration.
use mycity_core::{
    facility_authority::{Command as F, ContractView},
    member_qualification::MemberRange,
    qualification_authority::{JobRequirements, JobStatus},
    timeline::{Command as T, Cycle, PayrollSpec, DAY},
    transaction::{Action, Caller, Envelope, TxError},
    units::Money,
    venue_runtime::Command as V,
};
use mycity_storage::{Store, WritePoint};
use serde_json::{json, Value};
use std::{
    fs, io,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant},
};

#[path = "../../../tests/fixtures/finite-city/maintenance_opening.rs"]
mod fixture;
#[path = "support/maintenance.rs"]
mod support;
use support::{advance, apply, commission, request, COMMISSION, DUE};

const RULES: &str = "finite-maintenance-repair-v3";
const CONTRACT: u64 = 22;
const SITE: u64 = 1591;
const SECOND_SITE_USE: u64 = 1593;
const STOP_AT: u64 = DUE + 2161;
const RESUME_AT: u64 = STOP_AT + 601;
const FINISH_AT: u64 = RESUME_AT + 1799;
const OWNER: Caller = Caller::Account(7);
const SYSTEM: Caller = Caller::System;

fn artifact_dir(label: &str) -> PathBuf {
    let root = fs::canonicalize(std::env::var_os("MYCITY_MAINTENANCE_ROOT").unwrap()).unwrap();
    assert!(root.starts_with("/Volumes/HP P900/dev/MyCity/work"));
    let path = root.join(format!("{label}-{}", std::process::id()));
    fs::create_dir(&path).unwrap();
    println!("RETAINED_REPAIR_STORE={}", path.display());
    path
}

fn setup(path: &Path, raw: &Value) -> Store {
    let input = serde_json::to_vec(raw).unwrap();
    fs::write(path.join("opening.json"), &input).unwrap();
    let mut store = Store::create(
        &path.join("world"),
        &input,
        fixture::registered_resources(),
        RULES,
    )
    .unwrap();
    commission(&mut store, raw);
    for day in 1..=30 {
        advance(&mut store, day * DAY);
        apply(&mut store, SYSTEM, Action::TownSettle { profile_id: 1 });
    }
    advance(&mut store, DUE);
    store
}

fn work(command: F) -> Action {
    Action::FacilityWork { command }
}

fn use_site(use_id: u64, command: V) -> Action {
    Action::Venue { use_id, command }
}

fn site_token(store: &Store, use_id: u64) -> u64 {
    store
        .engine()
        .unwrap()
        .world()
        .view()
        .venue
        .unwrap()
        .uses
        .iter()
        .find(|state| state.use_id == use_id)
        .unwrap()
        .token
        .number
}

fn labor(store: &Store) -> ContractView {
    store
        .engine()
        .unwrap()
        .world()
        .view()
        .facility_work
        .unwrap()
        .records
        .into_iter()
        .flatten()
        .find(|row| row.id == CONTRACT)
        .unwrap()
}

fn costs(store: &Store) -> Value {
    serde_json::to_value(store.engine().unwrap().asset_capital_summary().unwrap()).unwrap()
}

fn stock(store: &Store) -> (i64, i64) {
    let world = store.engine().unwrap().world().view();
    let raw = world.stocks.iter().find(|row| row.id == 15).unwrap();
    (raw.quantity.value(), raw.basis.value())
}

fn account(store: &Store, id: u32) -> (i64, i64) {
    let world = store.engine().unwrap().world().view();
    let account = world.accounts.iter().find(|row| row.id == id).unwrap();
    (account.cash.value(), account.protected.value())
}

fn tax_cursor(store: &Store) -> mycity_core::town_runtime::TaxAssessmentCursor {
    let world = store.engine().unwrap().world().view();
    let town = world.town.unwrap();
    *town
        .state
        .tax_cursors
        .as_slice()
        .iter()
        .find(|row| row.company == 7)
        .unwrap()
}

fn pool_use(store: &Store, id: u32) -> (u32, u32, u32) {
    let pool = store
        .engine()
        .unwrap()
        .resources()
        .iter()
        .find(|row| row.id == id)
        .unwrap();
    (pool.capacity, pool.reserved, pool.occupied)
}

fn condition(store: &Store, expected: (u16, Option<bool>, bool, u32)) {
    let engine = store.engine().unwrap();
    let row = engine.maintenance_summary().unwrap();
    let pool = engine.resources().iter().find(|row| row.id == 81).unwrap();
    assert_eq!(
        (row.condition_bps, row.due, row.suspended, pool.capacity),
        expected
    );
    assert_eq!(row.commissioned_at, COMMISSION);
    assert_eq!((pool.reserved, pool.occupied), (0, 0));
}

fn reject(store: &mut Store, caller: Caller, action: Action) -> TxError {
    let hash = store.state_hash().unwrap();
    let envelope = request(store, action);
    let result = store.execute(caller, envelope.clone()).unwrap();
    let error = result
        .model
        .expect_err("a required maintenance gate admitted this request");
    assert_eq!(hash, store.state_hash().unwrap(), "{envelope:?}");
    error
}

fn replay(store: &mut Store, caller: Caller, envelope: Envelope) {
    let original = store.receipt(envelope.operation_id).unwrap().unwrap();
    assert!(original.outcome.is_ok());
    let hash = store.state_hash().unwrap();
    let sequence = store.committed_sequence();
    let outcome = store.execute(caller, envelope).unwrap();
    assert!(outcome.has_persistent_receipt);
    assert_eq!(outcome.model, original.outcome);
    assert_eq!(store.state_hash().unwrap(), hash);
    assert_eq!(store.committed_sequence(), sequence);
}

fn interrupted_write(
    path: &Path,
    store: &mut Store,
    caller: Caller,
    envelope: &Envelope,
    cut: WritePoint,
    label: &str,
) {
    fs::write(
        path.join(format!("{label}-request.json")),
        serde_json::to_vec(envelope).unwrap(),
    )
    .unwrap();
    let mut hit = false;
    let result = store.execute_with_observer(caller, envelope.clone(), |point| {
        if point == cut {
            hit = true;
            Err(io::Error::other(label.to_owned()))
        } else {
            Ok(())
        }
    });
    assert!(hit, "{label} did not reach {cut:?}: {result:?}");
    assert!(result.is_err(), "{label} unexpectedly returned success");
    fs::write(
        path.join(format!("{label}-write-result.txt")),
        format!("{result:?}"),
    )
    .unwrap();
}

fn cold_open(path: &Path, label: &str, expected_hash: &str, sequence: u64) -> Store {
    let cfg = json!({"world": path.join("world"), "hash": expected_hash, "sequence": sequence});
    let config = path.join(format!("{label}-cold.json"));
    fs::write(&config, serde_json::to_vec(&cfg).unwrap()).unwrap();
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args([
            "--ignored",
            "--exact",
            "maintenance_repair_cold_worker",
            "--test-threads=1",
            "--nocapture",
        ])
        .env("MYCITY_MAINTENANCE_REPAIR_COLD", &config)
        .stdout(Stdio::from(
            fs::File::create(path.join(format!("{label}-stdout.log"))).unwrap(),
        ))
        .stderr(Stdio::from(
            fs::File::create(path.join(format!("{label}-stderr.log"))).unwrap(),
        ))
        .spawn()
        .unwrap();
    let started = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        if started.elapsed() > Duration::from_secs(60) {
            child.kill().unwrap();
            child.wait().unwrap();
            panic!("cold worker timed out at {label}");
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    fs::write(
        path.join(format!("{label}-cold-result.json")),
        json!({"pid": child.id(), "exit": status.code(), "seconds": started.elapsed().as_secs_f64()})
            .to_string(),
    )
    .unwrap();
    assert!(
        status.success(),
        "{label} cold worker failed, see {}",
        path.display()
    );
    Store::open(&path.join("world"), RULES).unwrap()
}

#[test]
#[ignore]
fn maintenance_repair_cold_worker() {
    let config = std::env::var_os("MYCITY_MAINTENANCE_REPAIR_COLD").unwrap();
    let expected: Value = serde_json::from_slice(&fs::read(config).unwrap()).unwrap();
    let store = Store::open(Path::new(expected["world"].as_str().unwrap()), RULES).unwrap();
    let engine = store.engine().unwrap();
    assert!(engine.facility_work_is_authenticated());
    assert!(engine.asset_capital_is_ready());
    assert!(engine.qualification_is_authenticated());
    assert_eq!(
        store.state_hash().unwrap(),
        expected["hash"].as_str().unwrap()
    );
    assert_eq!(
        store.committed_sequence(),
        expected["sequence"].as_u64().unwrap()
    );
}

#[test]
fn actual_repair_stops_exits_cold_opens_and_reenters_with_original_debt_and_cost() {
    let path = artifact_dir("partial-repair");
    let mut store = setup(&path, &fixture::repair_input());
    let begin = work(F::Begin {
        contract_id: CONTRACT,
    });
    let stop = work(F::Stop {
        contract_id: CONTRACT,
    });
    let restore = work(F::Restore {
        contract_id: CONTRACT,
    });
    let resume = work(F::Resume {
        contract_id: CONTRACT,
        use_id: SECOND_SITE_USE,
    });

    condition(&store, (9700, Some(true), false, 2));
    assert_eq!(stock(&store), (638, 638));
    let owner_cash = account(&store, 7).0;
    let worker_cash = account(&store, 2).0;
    assert_eq!(owner_cash, 72835);
    apply(
        &mut store,
        OWNER,
        work(F::Suspend {
            contract_id: CONTRACT,
        }),
    );
    reject(&mut store, SYSTEM, begin);

    apply(&mut store, OWNER, use_site(SITE, V::Accept));
    reject(&mut store, SYSTEM, begin); // Reserved people have not entered.
    let token = site_token(&store, SITE);
    apply(
        &mut store,
        SYSTEM,
        use_site(
            SITE,
            V::Enter {
                event_id: 159_001,
                token_number: token,
                occurred_at: DUE,
            },
        ),
    );
    let begin_ticket = apply(&mut store, SYSTEM, begin);
    assert_eq!(labor(&store).work_seconds, 0);
    assert_eq!(stock(&store), (638, 638));
    reject(&mut store, OWNER, restore);

    advance(&mut store, DUE + 360);
    let inspection = labor(&store);
    assert_eq!(
        (
            inspection.work_seconds,
            inspection.earned_cents,
            inspection.paid_cents
        ),
        (360, 800, 0)
    );
    assert_eq!(stock(&store), (638, 638));
    condition(&store, (9700, Some(true), true, 0));
    advance(&mut store, STOP_AT);

    let stop_ticket = request(&store, stop);
    let hash = store.state_hash().unwrap();
    let sequence = store.committed_sequence();
    interrupted_write(
        &path,
        &mut store,
        Caller::Account(2),
        &stop_ticket,
        WritePoint::WalPayloadHalf,
        "stop-before-publication",
    );
    drop(store);
    let mut store = cold_open(&path, "stop-before-publication", &hash, sequence);
    assert!(store.receipt(stop_ticket.operation_id).unwrap().is_none());
    assert_eq!(labor(&store).phase, "active");
    assert!(store
        .execute(Caller::Account(2), stop_ticket.clone())
        .unwrap()
        .model
        .is_ok());
    assert_eq!(store.committed_sequence(), sequence + 1);
    let partial = labor(&store);
    assert_eq!(
        (partial.phase, partial.started, partial.settled),
        ("stopped", DUE, STOP_AT)
    );
    assert_eq!(
        (
            partial.work_seconds,
            partial.earned_cents,
            partial.paid_cents,
            partial.wage_remainder
        ),
        (2161, 4802, 0, 800)
    );
    assert_eq!(account(&store, 7), (owner_cash, 4802));
    assert_eq!(account(&store, 2).0, worker_cash);
    assert_eq!(stock(&store), (626, 626));
    assert_eq!(costs(&store)["subsequent_expense"], 4814);
    condition(&store, (9796, Some(true), true, 0));

    reject(
        &mut store,
        OWNER,
        work(F::Pay {
            contract_id: CONTRACT,
            cents: 4803,
        }),
    );
    let part_pay = apply(
        &mut store,
        OWNER,
        work(F::Pay {
            contract_id: CONTRACT,
            cents: 1000,
        }),
    );
    assert_eq!(account(&store, 7), (owner_cash - 1000, 3802));
    assert_eq!(account(&store, 2).0, worker_cash + 1000);
    assert_eq!(costs(&store)["subsequent_expense"], 4814);
    apply(
        &mut store,
        SYSTEM,
        use_site(
            SITE,
            V::SafeExit {
                event_id: 159_002,
                token_number: token,
                occurred_at: STOP_AT,
            },
        ),
    );
    advance(&mut store, RESUME_AT);
    reject(
        &mut store,
        SYSTEM,
        work(F::Resume {
            contract_id: CONTRACT,
            use_id: SITE,
        }),
    );
    apply(&mut store, OWNER, use_site(SECOND_SITE_USE, V::Accept));
    reject(&mut store, SYSTEM, resume);

    let gap = labor(&store);
    assert_eq!(
        (
            gap.settled,
            gap.work_seconds,
            gap.earned_cents,
            gap.paid_cents,
            gap.wage_remainder
        ),
        (STOP_AT, 2161, 4802, 1000, 800)
    );
    assert_eq!(stock(&store), (626, 626));
    assert_eq!(costs(&store)["subsequent_expense"], 4814);
    condition(&store, (9796, Some(true), true, 0));
    store.checkpoint().unwrap();
    let hash = store.state_hash().unwrap();
    let sequence = store.committed_sequence();
    drop(store);
    let mut store = cold_open(&path, "paused-checkpoint", &hash, sequence);
    replay(&mut store, Caller::Account(2), stop_ticket);
    replay(&mut store, OWNER, part_pay);
    replay(&mut store, SYSTEM, begin_ticket);

    let new_token = site_token(&store, SECOND_SITE_USE);
    assert_ne!(token, new_token);
    apply(
        &mut store,
        SYSTEM,
        use_site(
            SECOND_SITE_USE,
            V::Enter {
                event_id: 159_003,
                token_number: new_token,
                occurred_at: RESUME_AT,
            },
        ),
    );
    let resume_ticket = apply(&mut store, SYSTEM, resume);
    assert_eq!(labor(&store).started, DUE);
    advance(&mut store, FINISH_AT);
    let complete = labor(&store);
    assert_eq!(
        (complete.started, complete.settled, complete.work_seconds),
        (DUE, FINISH_AT, 3960)
    );
    assert_eq!(
        complete.settled - complete.started - complete.work_seconds,
        601
    );
    assert_eq!(
        (
            complete.earned_cents,
            complete.paid_cents,
            complete.wage_remainder
        ),
        (8800, 1000, 0)
    );
    condition(&store, (9900, Some(false), true, 0));
    assert_eq!(stock(&store), (613, 613));
    assert_eq!(costs(&store)["subsequent_expense"], 8825);

    reject(&mut store, OWNER, restore);
    apply(
        &mut store,
        SYSTEM,
        use_site(
            SECOND_SITE_USE,
            V::SafeExit {
                event_id: 159_004,
                token_number: new_token,
                occurred_at: FINISH_AT,
            },
        ),
    );
    assert_eq!(labor(&store).phase, "stopped");
    let reset = request(&store, restore);
    let seq_before = store.committed_sequence();
    interrupted_write(
        &path,
        &mut store,
        OWNER,
        &reset,
        WritePoint::CurrentRenamed,
        "restore-reply-lost",
    );
    drop(store);
    let mut store = Store::open(&path.join("world"), RULES).unwrap();
    assert_eq!(store.committed_sequence(), seq_before + 1);
    condition(&store, (9900, Some(false), false, 2));
    let original = store.receipt(reset.operation_id).unwrap().unwrap();
    assert!(original.facility_context().unwrap().maintenance.is_some());
    fs::write(
        path.join("restore-original-receipt.json"),
        serde_json::to_vec(&original).unwrap(),
    )
    .unwrap();
    store.checkpoint().unwrap();
    let hash = store.state_hash().unwrap();
    let sequence = store.committed_sequence();
    drop(store);
    let mut store = cold_open(&path, "restored-checkpoint", &hash, sequence);
    replay(&mut store, OWNER, reset);
    replay(&mut store, SYSTEM, resume_ticket);
    reject(&mut store, OWNER, restore);
    assert_eq!(account(&store, 7), (owner_cash - 1000, 7800));

    let user = Caller::Account(2);
    let reserve = apply(
        &mut store,
        user,
        Action::ReserveCapacity {
            resource: 81,
            units: 2,
        },
    );
    let token = store
        .receipt(reserve.operation_id)
        .unwrap()
        .unwrap()
        .outcome
        .unwrap()
        .created_tokens[0]
        .unwrap();
    assert_eq!(pool_use(&store, 81), (2, 2, 0));
    apply(&mut store, user, Action::OccupyCapacity { token });
    assert_eq!(pool_use(&store, 81), (2, 0, 2));
    apply(&mut store, user, Action::ReleaseCapacity { token });
    assert_eq!(pool_use(&store, 81), (2, 0, 0));

    let payment = apply(
        &mut store,
        OWNER,
        work(F::Pay {
            contract_id: CONTRACT,
            cents: 7800,
        }),
    );
    assert_eq!(account(&store, 7), (64035, 0));
    assert_eq!(account(&store, 2).0, worker_cash + 8800);
    assert_eq!(labor(&store).paid_cents, 8800);
    assert_eq!(costs(&store)["subsequent_expense"], 8825);
    let before_tax = tax_cursor(&store);
    assert_eq!(before_tax.through_day, 30);
    advance(&mut store, 31 * DAY);
    let town_close = apply(&mut store, SYSTEM, Action::TownSettle { profile_id: 1 });
    let after_tax = tax_cursor(&store);
    assert_eq!(after_tax.through_day, 31);
    assert_eq!(
        after_tax.retained_earnings_cents,
        before_tax.retained_earnings_cents - 8825
    );
    assert_eq!(
        after_tax.cumulative_assessed,
        before_tax.cumulative_assessed
    );
    assert_eq!(after_tax.last_claim_id, before_tax.last_claim_id);
    let capital = costs(&store);
    assert_eq!(capital["basis"], 28916);
    assert_eq!(capital["charged"], 1200);
    assert_eq!(capital["charged_subsequent_expense"], 8825);
    assert!(capital["stopped_at"].is_null());
    let cash = store
        .engine()
        .unwrap()
        .world()
        .view()
        .accounts
        .iter()
        .map(|row| row.cash.value())
        .sum::<i64>();
    assert_eq!(cash, 3_100_000);

    let hash = store.state_hash().unwrap();
    let sequence = store.committed_sequence();
    drop(store);
    let mut store = cold_open(&path, "paid-wal", &hash, sequence);
    replay(&mut store, OWNER, payment);
    replay(&mut store, SYSTEM, town_close);
    assert_eq!(tax_cursor(&store), after_tax);
    fs::write(
        path.join("accepted-result.json"),
        serde_json::to_vec_pretty(&json!({
            "labor": labor(&store), "capital": costs(&store), "stock15": stock(&store),
            "maintenance": store.engine().unwrap().maintenance_summary(), "cash_total": cash,
            "owner_cash_and_protected": account(&store, 7), "worker_cash_delta_after_day_close": account(&store, 2).0 - worker_cash,
            "tax_before": before_tax, "tax_after": after_tax, "hash": hash, "sequence": sequence,
        })).unwrap(),
    ).unwrap();
}

#[test]
fn actual_presence_does_not_substitute_for_electric_qualification_or_full_material() {
    for label in ["missing-electric", "exhausted-material"] {
        let path = artifact_dir(label);
        let mut input = fixture::repair_input();
        if label == "missing-electric" {
            // Keep the Driver/Police sources needed by the original service trip.
            input["qualification"]["facts"]["baselines"][0]["base_mask"] = json!(33);
        } else {
            // Endow exactly the 100 milli-Q consumed by the original construction.
            // Keep the opening lot, basis source and equity contribution consistent.
            let stock = input["stocks"]
                .as_array_mut()
                .unwrap()
                .iter_mut()
                .find(|stock| stock["id"] == 15)
                .unwrap();
            stock["quantity"] = json!(100);
            stock["basis"] = json!(100);
            let source = input["sources"]
                .as_array_mut()
                .unwrap()
                .iter_mut()
                .find(|source| source["id"] == 21002)
                .unwrap();
            source["amount"] = json!(100);
            input["town"]["equity_charters"][0]["investors"][0]["opening_shares"] = json!(1001);
        }
        let mut store = setup(&path, &input);
        apply(
            &mut store,
            OWNER,
            work(F::Suspend {
                contract_id: CONTRACT,
            }),
        );
        apply(&mut store, OWNER, use_site(SITE, V::Accept));
        let token = site_token(&store, SITE);
        apply(
            &mut store,
            SYSTEM,
            use_site(
                SITE,
                V::Enter {
                    event_id: 159_011,
                    token_number: token,
                    occurred_at: DUE,
                },
            ),
        );
        let expected = if label == "missing-electric" {
            assert_eq!(stock(&store), (638, 638));
            TxError::Unauthorized
        } else {
            assert_eq!(stock(&store), (0, 0));
            TxError::Stock
        };
        let err = reject(
            &mut store,
            SYSTEM,
            work(F::Begin {
                contract_id: CONTRACT,
            }),
        );
        assert_eq!(err, expected, "{label}");
        assert_eq!(labor(&store).phase, "pending");
        assert_eq!(costs(&store)["subsequent_expense"], 0);
        condition(&store, (9700, Some(true), true, 0));
    }
}

#[test]
fn actual_safe_exit_couples_stop_with_venue_release_and_cold_resume() {
    let path = artifact_dir("active-safe-exit");
    let mut store = setup(&path, &fixture::repair_input());
    let owner_cash = account(&store, 7).0;
    apply(
        &mut store,
        OWNER,
        work(F::Suspend {
            contract_id: CONTRACT,
        }),
    );
    apply(&mut store, OWNER, use_site(SITE, V::Accept));
    let token = site_token(&store, SITE);
    apply(
        &mut store,
        SYSTEM,
        use_site(
            SITE,
            V::Enter {
                event_id: 159_021,
                token_number: token,
                occurred_at: DUE,
            },
        ),
    );
    apply(
        &mut store,
        SYSTEM,
        work(F::Begin {
            contract_id: CONTRACT,
        }),
    );
    advance(&mut store, STOP_AT);
    assert_eq!(labor(&store).phase, "active");
    assert_eq!(pool_use(&store, 1592), (4, 0, 4));
    let exit = apply(
        &mut store,
        SYSTEM,
        use_site(
            SITE,
            V::SafeExit {
                event_id: 159_022,
                token_number: token,
                occurred_at: STOP_AT,
            },
        ),
    );
    assert_eq!(pool_use(&store, 1592), (4, 0, 0));
    let stopped = labor(&store);
    assert_eq!(
        (stopped.phase, stopped.started, stopped.settled),
        ("stopped", DUE, STOP_AT)
    );
    assert_eq!(
        (
            stopped.work_seconds,
            stopped.earned_cents,
            stopped.paid_cents,
            stopped.wage_remainder
        ),
        (2161, 4802, 0, 800)
    );
    assert_eq!(account(&store, 7), (owner_cash, 4802));
    assert_eq!(stock(&store), (626, 626));
    assert_eq!(costs(&store)["subsequent_expense"], 4814);
    condition(&store, (9796, Some(true), true, 0));
    let receipt = store.receipt(exit.operation_id).unwrap().unwrap();
    assert!(receipt
        .facility_context()
        .unwrap()
        .contracts
        .into_iter()
        .flatten()
        .any(|effect| effect.contract_id == CONTRACT && effect.stopped.is_some()));
    fs::write(
        path.join("coupled-exit-receipt.json"),
        serde_json::to_vec(&receipt).unwrap(),
    )
    .unwrap();

    store.checkpoint().unwrap();
    let hash = store.state_hash().unwrap();
    let sequence = store.committed_sequence();
    drop(store);
    let mut store = cold_open(&path, "active-exit-checkpoint", &hash, sequence);
    replay(&mut store, SYSTEM, exit);
    assert_eq!(labor(&store), stopped);
    assert_eq!(account(&store, 7), (owner_cash, 4802));

    advance(&mut store, RESUME_AT);
    apply(&mut store, OWNER, use_site(SECOND_SITE_USE, V::Accept));
    let new_token = site_token(&store, SECOND_SITE_USE);
    assert_ne!(new_token, token);
    apply(
        &mut store,
        SYSTEM,
        use_site(
            SECOND_SITE_USE,
            V::Enter {
                event_id: 159_023,
                token_number: new_token,
                occurred_at: RESUME_AT,
            },
        ),
    );
    apply(
        &mut store,
        SYSTEM,
        work(F::Resume {
            contract_id: CONTRACT,
            use_id: SECOND_SITE_USE,
        }),
    );
    assert_eq!(pool_use(&store, 1592), (4, 0, 4));
    advance(&mut store, RESUME_AT + 11);
    let resumed = labor(&store);
    assert_eq!(
        (resumed.phase, resumed.started, resumed.settled),
        ("active", DUE, RESUME_AT + 11)
    );
    assert_eq!(
        (
            resumed.work_seconds,
            resumed.earned_cents,
            resumed.paid_cents,
            resumed.wage_remainder
        ),
        (2172, 4826, 0, 2400)
    );
    assert_eq!(stock(&store), (626, 626));
    assert_eq!(costs(&store)["subsequent_expense"], 4838);
    condition(&store, (9796, Some(true), true, 0));
}

#[test]
fn actual_repair_refuses_a_crew_member_already_working_on_registered_payroll() {
    const WORKDAY: u64 = 31 * DAY;
    const START: u64 = WORKDAY + 9 * 3600;
    const END: u64 = START + 3 * 3600;
    let path = artifact_dir("payroll-conflict");
    let mut input = fixture::repair_input();
    // Use a bay window during the next day's normal payroll shift. Commission,
    // the 30-day due time and every earlier public service remain unchanged.
    let terms = &mut input["facility_work"]["work"]["contracts"][0];
    terms["start"] = json!(START);
    terms["end"] = json!(END);
    for (index, offer) in input["venue"]["offers"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .enumerate()
    {
        offer["window"]["start"] = json!(if index == 0 { START } else { START + 2762 });
        offer["window"]["end"] = json!(END);
    }
    let facts = &mut input["qualification"]["facts"];
    facts["authority"]["valid_until"] = json!(END);
    facts["baseline_sources"][0]["valid_until"] = json!(END);
    let payroll = PayrollSpec {
        id: 23,
        payer: 7,
        payee: 2,
        home_city: 0,
        hourly_cents: Money::new(10).unwrap(),
        cycle: Cycle::Daily,
        ends_at: WORKDAY + DAY,
    };
    input["payroll_members"]["bindings"]
        .as_array_mut()
        .unwrap()
        .push(json!({
            "spec": payroll, "members": {"start": 0, "end": 1},
            "source": {"id": 15523, "version": 1},
        }));

    let mut store = setup(&path, &input);
    apply(
        &mut store,
        OWNER,
        work(F::Suspend {
            contract_id: CONTRACT,
        }),
    );
    advance(&mut store, WORKDAY);
    apply(&mut store, SYSTEM, Action::TownSettle { profile_id: 1 });
    apply(
        &mut store,
        SYSTEM,
        Action::Timeline {
            command: T::AddPayroll { spec: payroll },
        },
    );
    apply(&mut store, OWNER, use_site(SITE, V::Accept));
    advance(&mut store, START);
    let token = site_token(&store, SITE);
    apply(
        &mut store,
        SYSTEM,
        use_site(
            SITE,
            V::Enter {
                event_id: 159_031,
                token_number: token,
                occurred_at: START,
            },
        ),
    );

    let engine = store.engine().unwrap();
    let before_member = engine.member_activity_summary().unwrap();
    assert_eq!(before_member.active_count, 1);
    assert!(engine
        .timeline()
        .unwrap()
        .payroll
        .iter()
        .any(|row| row.spec.id == payroll.id && row.working));
    assert_eq!(
        engine
            .check_job_qualification(JobRequirements {
                members: MemberRange { start: 0, end: 4 },
                minimum_background: None,
                minimum_skill: None,
                required_base_mask: mycity_core::member_qualification::BaseQualification::Electric
                    .bit(),
                required_endorsement_mask: 0,
            })
            .unwrap()
            .status,
        JobStatus::Eligible,
    );
    assert_eq!(pool_use(&store, 1592), (4, 0, 4));
    assert_eq!(pool_use(&store, 81), (0, 0, 0));
    assert_eq!(stock(&store), (638, 638));
    let before_funds = account(&store, 7);
    let before_labor = labor(&store);
    assert_eq!(
        (before_labor.phase, before_labor.work_seconds),
        ("pending", 0)
    );

    let begin = work(F::Begin {
        contract_id: CONTRACT,
    });
    let original = request(&store, begin);
    let error = reject(&mut store, SYSTEM, begin);
    assert_eq!(error, TxError::InvalidOperation);
    assert_eq!(
        store.engine().unwrap().member_activity_summary().unwrap(),
        before_member
    );
    assert_eq!(labor(&store), before_labor);
    assert_eq!(account(&store, 7), before_funds);
    assert_eq!(stock(&store), (638, 638));
    assert_eq!(costs(&store)["subsequent_expense"], 0);
    assert_eq!(pool_use(&store, 1592), (4, 0, 4));
    assert_eq!(pool_use(&store, 81), (0, 0, 0));

    // Remove only the original member conflict. At the same game second the
    // same admission now succeeds using the same real venue entry and stock.
    apply(
        &mut store,
        SYSTEM,
        Action::Timeline {
            command: T::StopWork { id: payroll.id },
        },
    );
    assert_eq!(
        store
            .engine()
            .unwrap()
            .member_activity_summary()
            .unwrap()
            .active_count,
        0
    );
    let admitted = apply(&mut store, SYSTEM, begin);
    assert_eq!(labor(&store).started, START);
    assert_eq!(
        store
            .engine()
            .unwrap()
            .member_activity_summary()
            .unwrap()
            .active_count,
        1
    );
    fs::write(
        path.join("member-conflict-result.json"),
        serde_json::to_vec_pretty(&json!({
            "rejected": store.receipt(original.operation_id).unwrap().unwrap(),
            "admitted": store.receipt(admitted.operation_id).unwrap().unwrap(),
            "original_members": before_member,
            "game_second": START,
        }))
        .unwrap(),
    )
    .unwrap();
}
