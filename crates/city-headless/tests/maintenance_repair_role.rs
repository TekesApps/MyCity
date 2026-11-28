//! #159 actual maintenance in the original normal Sim pool and session CLI.
use mycity_core::{
    facility_authority::Command as F,
    timeline::{Command as T, DAY},
    transaction::{Action, Caller, Envelope},
    venue_runtime::Command as V,
};
use mycity_headless::{normal_pool, sim_client::Client, sim_host::Command};
use mycity_storage::Store;
use serde_json::{json, Value};
use std::{
    fs::{self, File},
    io::{BufRead, BufReader, Write},
    path::{Path, PathBuf},
    process::{Child, ChildStdout, Command as ProcessCommand, Stdio},
    time::Duration,
};

#[path = "../../../tests/fixtures/finite-city/maintenance_opening.rs"]
mod fixture;
#[path = "../../city-storage/tests/support/maintenance.rs"]
mod support;
use support::{advance, apply, commission, DUE};

const CONTRACT: u64 = 22;
const SITE: u64 = 1591;
const MIDWAY: u64 = DUE + 2161;
const FINISH: u64 = DUE + 3960;
const MIB: usize = 1024 * 1024;

struct Sim {
    client: Client,
    events: File,
    id: u64,
    world: u64,
    branch: u64,
    revision: u64,
    sequence: u64,
}

impl Sim {
    fn event(&mut self) -> mycity_headless::sim_host::Event {
        let event = self.client.next(Duration::from_secs(15)).unwrap();
        serde_json::to_writer(&mut self.events, &event).unwrap();
        writeln!(self.events).unwrap();
        event
    }

    fn call(&mut self, command: Command) -> Value {
        self.id += 1;
        self.client.submit(self.id, command).unwrap();
        let event = self.event();
        assert_eq!(event.id, self.id);
        assert_eq!(event.kind, "result");
        event
            .payload
            .get("Ok")
            .unwrap_or_else(|| panic!("{event:?}"))
            .clone()
    }

    fn execute(&mut self, action: Action) -> (Envelope, Value) {
        let envelope = Envelope {
            world: self.world,
            branch: self.branch,
            operation_id: 10_000_000 + self.sequence,
            expected_revision: self.revision,
            actions: vec![action],
        };
        let result = self.call(Command::Execute {
            envelope: envelope.clone(),
        });
        let receipt = result["model"]
            .get("Ok")
            .unwrap_or_else(|| panic!("{envelope:?}: {result}"));
        assert_eq!(receipt["operation_id"], envelope.operation_id);
        let sequence = result["committed_sequence"].as_u64().unwrap();
        assert_eq!(sequence, self.sequence + 1);
        self.sequence = sequence;
        self.revision = receipt["revision"].as_u64().unwrap();
        (envelope, receipt.clone())
    }

    fn advance(&mut self, target: u64) -> (Envelope, Value) {
        for _ in 0..8192 {
            let (envelope, receipt) = self.execute(Action::Timeline {
                command: T::Advance { target, limit: 256 },
            });
            let progress = &receipt["timeline"];
            if progress["target"].is_null() {
                assert_eq!(progress["last_complete"], target);
                return (envelope, receipt);
            }
        }
        panic!("unfinished role timeline at {target}");
    }
}

fn arena_used(status: &Value) -> u64 {
    assert_eq!(status["source_sha256"], env!("MYCITY_SOURCE_SHA256"));
    let arena = &status["runtime"]["allocator_boundary"]["snapshot"];
    assert_eq!(arena["activation"]["grant_bytes"], 59 * MIB);
    assert_eq!(arena["allocation_failures"], 0);
    let used = arena["arena_used_bytes"].as_u64().unwrap();
    assert!(used <= arena["arena_usable_bytes"].as_u64().unwrap());
    used
}

fn work(command: F) -> Action {
    Action::FacilityWork { command }
}

#[test]
fn actual_repair_and_cold_work_in_progress_resume_fit_original_normal_role() {
    let base = fs::canonicalize("/Volumes/HP P900/dev/MyCity/work").unwrap();
    let root = fs::canonicalize(std::env::var_os("MYCITY_MAINTENANCE_ROLE_ROOT").unwrap()).unwrap();
    assert!(root.starts_with(&base) && root != base);
    let evidence = root.join(format!("repair-role-{}", std::process::id()));
    fs::create_dir(&evidence).unwrap();
    println!("RETAINED_REPAIR_ROLE={}", evidence.display());
    let pool_root = PathBuf::from(std::env::var_os("MYCITY_MAINTENANCE_POOL_ROOT").unwrap());
    assert!(pool_root
        .parent()
        .unwrap()
        .canonicalize()
        .unwrap()
        .starts_with(&base));
    assert!(!pool_root.exists());
    assert!(
        pool_root.to_str().unwrap().len() < 72,
        "short Unix socket pool path"
    );
    let executable =
        fs::canonicalize(std::env::var_os("MYCITY_MAINTENANCE_HEADLESS_EXE").unwrap()).unwrap();
    let world = evidence.join("world");
    let rules = format!("sim-w3:{}", env!("MYCITY_SOURCE_SHA256"));
    fs::write(
        evidence.join("identity.json"),
        serde_json::to_vec_pretty(&json!({
            "source_sha256": env!("MYCITY_SOURCE_SHA256"), "world": world, "pool_root": pool_root,
            "executable": executable, "executable_sha256": mycity_core::sha256(&fs::read(&executable).unwrap()),
            "rules": rules, "creator_outside_shipping_role": true,
        })).unwrap(),
    ).unwrap();
    let raw = fixture::repair_input();
    let input = serde_json::to_vec(&raw).unwrap();
    fs::write(evidence.join("opening.json"), &input).unwrap();
    let mut spatial: Value =
        serde_json::from_slice(include_bytes!("../../../fixtures/m0-exchange-spatial.json"))
            .unwrap();
    spatial["bootstrap"]["seed"] = raw["bootstrap"]["seed"].clone();
    let spatial = serde_json::to_vec(&spatial).unwrap();
    fs::write(evidence.join("spatial-opening.json"), &spatial).unwrap();
    let mut creator = Store::create_spatial_v2(
        &world,
        &input,
        fixture::registered_resources(),
        &rules,
        &spatial,
        include_bytes!("../../../fixtures/terrain/m0-flat16.png"),
    )
    .unwrap();
    commission(&mut creator, &raw);
    for day in 1..=30 {
        advance(&mut creator, day * DAY);
        apply(
            &mut creator,
            Caller::System,
            Action::TownSettle { profile_id: 1 },
        );
    }
    advance(&mut creator, DUE);
    // Sim's existing trusted host channel uses System. The original account-owned
    // reservation travels through Store; the Sim itself records Enter and labor.
    apply(
        &mut creator,
        Caller::Account(7),
        Action::Venue {
            use_id: SITE,
            command: V::Accept,
        },
    );
    creator.checkpoint().unwrap();
    let engine = creator.engine().unwrap();
    let token = engine.world().view().venue.unwrap().uses[0].token.number;
    let (scope, revision) = engine.world().scope_revision();
    let mut sim = Sim {
        client: Client::new(),
        events: File::create(evidence.join("events.jsonl")).unwrap(),
        id: 0,
        world: scope.world(),
        branch: scope.branch(),
        revision,
        sequence: creator.committed_sequence(),
    };
    drop(creator);

    let mut pool = normal_pool::Process::spawn(
        &executable,
        &pool_root,
        Some(&evidence.join("pool-heaps.jsonl")),
    )
    .unwrap();
    assert_eq!(
        normal_pool::status(&pool_root)
            .unwrap()
            .available_touched_bytes,
        64 * MIB
    );
    sim.client
        .start_in_pool(&executable, &world, false, false, &pool_root)
        .unwrap();
    let ready = sim.event();
    assert_eq!(ready.kind, "ready");
    let mut peak = arena_used(&ready.payload);
    sim.execute(work(F::Suspend {
        contract_id: CONTRACT,
    }));
    sim.execute(Action::Venue {
        use_id: SITE,
        command: V::Enter {
            event_id: 159_101,
            token_number: token,
            occurred_at: DUE,
        },
    });
    sim.execute(work(F::Begin {
        contract_id: CONTRACT,
    }));
    let (partial, original) = sim.advance(MIDWAY);
    assert_eq!(sim.call(Command::Checkpoint)["checkpointed"], true);
    let before = sim.call(Command::Status);
    peak = peak.max(arena_used(&before));
    assert_eq!(before["sequence"], sim.sequence);
    sim.client.stop().unwrap();
    let balance = normal_pool::status(&pool_root).unwrap();
    assert_eq!(
        (balance.workspace_grants, balance.workspace_returns),
        (1, 1)
    );
    assert_eq!(balance.available_touched_bytes, 64 * MIB);

    sim.client = Client::new();
    sim.client
        .start_in_pool(&executable, &world, false, false, &pool_root)
        .unwrap();
    let ready = sim.event();
    assert_eq!(ready.kind, "ready");
    peak = peak.max(arena_used(&ready.payload));
    let recovered = sim.call(Command::Status);
    assert_eq!(recovered["state_sha256"], before["state_sha256"]);
    let retry = sim.call(Command::Execute { envelope: partial });
    assert_eq!(retry["model"]["Ok"], original);
    assert_eq!(retry["committed_sequence"], sim.sequence);
    assert_eq!(retry["has_persistent_receipt"], true);
    assert_eq!(
        sim.call(Command::Status)["state_sha256"],
        before["state_sha256"]
    );

    sim.advance(FINISH);
    sim.execute(Action::Venue {
        use_id: SITE,
        command: V::SafeExit {
            event_id: 159_102,
            token_number: token,
            occurred_at: FINISH,
        },
    });
    let (reset, reset_receipt) = sim.execute(work(F::Restore {
        contract_id: CONTRACT,
    }));
    let retry = sim.call(Command::Execute { envelope: reset });
    assert_eq!(retry["model"]["Ok"], reset_receipt);
    assert_eq!(retry["committed_sequence"], sim.sequence);
    sim.execute(work(F::Pay {
        contract_id: CONTRACT,
        cents: 8800,
    }));
    let final_status = sim.call(Command::Status);
    peak = peak.max(arena_used(&final_status));
    sim.client.stop().unwrap();
    let balance = normal_pool::status(&pool_root).unwrap();
    assert_eq!(
        (balance.workspace_grants, balance.workspace_returns),
        (2, 2)
    );
    assert_eq!(balance.available_touched_bytes, 64 * MIB);
    pool.finish().unwrap();
    let report: Value =
        serde_json::from_slice(&fs::read(pool_root.join("report.json")).unwrap()).unwrap();
    assert_eq!(report["balanced_after_owned_wait"], true);

    let restored = Store::open(&world, &rules).unwrap();
    assert_eq!(
        restored.state_hash().unwrap(),
        final_status["state_sha256"].as_str().unwrap()
    );
    assert_eq!(restored.committed_sequence(), sim.sequence);
    let engine = restored.engine().unwrap();
    assert!(engine.facility_work_is_authenticated() && engine.asset_capital_is_ready());
    let maintenance = engine.maintenance_summary().unwrap();
    assert_eq!(
        (
            maintenance.condition_bps,
            maintenance.suspended,
            maintenance.due
        ),
        (9900, false, Some(false))
    );
    assert_eq!(
        engine
            .resources()
            .iter()
            .find(|row| row.id == 81)
            .unwrap()
            .capacity,
        2
    );
    let capital = serde_json::to_value(engine.asset_capital_summary().unwrap()).unwrap();
    assert_eq!(capital["subsequent_expense"], 8825);
    let view = engine.world().view();
    let labor = view.facility_work.unwrap().records[0].clone().unwrap();
    assert_eq!(
        (labor.work_seconds, labor.earned_cents, labor.paid_cents),
        (3960, 8800, 8800)
    );
    let material = view.stocks.iter().find(|row| row.id == 15).unwrap();
    assert_eq!(
        (material.quantity.value(), material.basis.value()),
        (613, 613)
    );
    let owner = view.accounts.iter().find(|row| row.id == 7).unwrap();
    assert_eq!((owner.cash.value(), owner.protected.value()), (64035, 0));
    fs::write(
        evidence.join("result.json"),
        serde_json::to_vec_pretty(&json!({
            "sequence": sim.sequence, "final_hash": restored.state_hash().unwrap(),
            "maintenance": maintenance, "labor": labor, "capital": capital,
            "arena_observed_peak_bytes": peak, "role_grant_bytes": 59 * MIB,
            "pool_capacity_bytes": 64 * MIB, "after_owned_wait": balance,
            "engine_owned_bytes": engine.owned_capacity_bytes(),
            "store_owned_bytes": restored.owned_capacity_bytes().unwrap(),
            "creator_outside_shipping_role": true,
        }))
        .unwrap(),
    )
    .unwrap();
}

struct Session {
    child: Child,
    output: BufReader<ChildStdout>,
    events: File,
    id: u64,
}

impl Session {
    fn open(executable: &Path, world: &Path, evidence: &Path, name: &str) -> Self {
        let mut child = ProcessCommand::new(executable)
            .arg("session")
            .arg(world)
            .args([env!("MYCITY_SOURCE_SHA256"), "operator", "system"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(File::create(evidence.join(format!("{name}-stderr.log"))).unwrap())
            .spawn()
            .unwrap();
        let output = BufReader::new(child.stdout.take().unwrap());
        Self {
            child,
            output,
            events: File::create(evidence.join(format!("{name}.jsonl"))).unwrap(),
            id: 0,
        }
    }

    fn request(&mut self, request: Value) -> Value {
        self.id += 1;
        let message = json!({"id":self.id,"request":request});
        let stdin = self.child.stdin.as_mut().unwrap();
        writeln!(stdin, "{message}").unwrap();
        stdin.flush().unwrap();
        let mut line = String::new();
        assert_ne!(
            self.output.read_line(&mut line).unwrap(),
            0,
            "session exited before responding to {message}"
        );
        let response: Value = serde_json::from_str(&line).unwrap();
        writeln!(
            self.events,
            "{}",
            json!({"request":message,"response":response})
        )
        .unwrap();
        assert_eq!(response["id"], self.id);
        response
    }

    fn result(&mut self, request: Value) -> Value {
        let response = self.request(request);
        response
            .get("result")
            .unwrap_or_else(|| panic!("{response}"))
            .clone()
    }

    fn apply(&mut self, status: &Value, mode: &str, action: Action) -> Value {
        let response =
            self.result(json!({"command":mode,"envelope":session_envelope(status, action)}));
        assert!(response["outcome"]["model"]["Ok"].is_object(), "{response}");
        response["status"].clone()
    }

    fn advance(&mut self, mut status: Value, target: u64) -> Value {
        for _ in 0..64 {
            status = self.apply(
                &status,
                "step",
                Action::Timeline {
                    command: T::Advance { target, limit: 256 },
                },
            );
            if status["timeline"]["target"].is_null() {
                assert_eq!(status["committed_game_seconds"], target);
                return status;
            }
        }
        panic!("unfinished session timeline at {target}");
    }

    fn capacity(&mut self, resource: u32) -> Value {
        let page = self.result(json!({"command":"query","section":"capacity","limit":64}));
        page["rows"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["type"] == "resource" && row["value"]["id"] == resource)
            .unwrap()["value"]
            .clone()
    }

    fn finish(mut self) {
        drop(self.child.stdin.take());
        assert!(self.child.wait().unwrap().success());
    }
}

fn session_envelope(status: &Value, action: Action) -> Envelope {
    Envelope {
        world: status["world"].as_u64().unwrap(),
        branch: status["branch"].as_u64().unwrap(),
        operation_id: 10_000_000 + status["sequence"].as_u64().unwrap(),
        expected_revision: status["revision"].as_u64().unwrap(),
        actions: vec![action],
    }
}

fn same_session_commit(before: &Value, after: &Value) {
    for field in [
        "state_sha256",
        "engine_state_sha256",
        "committed_game_seconds",
        "working_game_seconds",
        "revision",
        "sequence",
        "timeline",
    ] {
        assert_eq!(before[field], after[field], "{field}");
    }
}

#[test]
fn actual_session_pause_and_four_speeds_preserve_active_maintenance_across_cold_open() {
    let base = fs::canonicalize("/Volumes/HP P900/dev/MyCity/work").unwrap();
    let root = fs::canonicalize(std::env::var_os("MYCITY_MAINTENANCE_ROLE_ROOT").unwrap()).unwrap();
    assert!(root.starts_with(&base) && root != base);
    let evidence = root.join(format!("repair-session-{}", std::process::id()));
    fs::create_dir(&evidence).unwrap();
    println!("RETAINED_REPAIR_SESSION={}", evidence.display());
    let executable =
        fs::canonicalize(std::env::var_os("MYCITY_MAINTENANCE_HEADLESS_EXE").unwrap()).unwrap();
    let world = evidence.join("world");
    let rules = env!("MYCITY_SOURCE_SHA256");
    let raw = fixture::repair_input();
    let input = serde_json::to_vec(&raw).unwrap();
    fs::write(evidence.join("opening.json"), &input).unwrap();
    let mut creator =
        Store::create(&world, &input, fixture::registered_resources(), rules).unwrap();
    commission(&mut creator, &raw);
    for day in 1..=30 {
        advance(&mut creator, day * DAY);
        apply(
            &mut creator,
            Caller::System,
            Action::TownSettle { profile_id: 1 },
        );
    }
    advance(&mut creator, DUE);
    apply(
        &mut creator,
        Caller::Account(7),
        Action::Venue {
            use_id: SITE,
            command: V::Accept,
        },
    );
    let token = creator.engine().unwrap().world().view().venue.unwrap().uses[0]
        .token
        .number;
    creator.checkpoint().unwrap();
    drop(creator);

    let mut session = Session::open(&executable, &world, &evidence, "first-session");
    let mut status = session.result(json!({"command":"status"}));
    assert_eq!(status["provenance"]["source_sha256"], rules);
    assert_eq!(status["paused"], true);
    for action in [
        work(F::Suspend {
            contract_id: CONTRACT,
        }),
        Action::Venue {
            use_id: SITE,
            command: V::Enter {
                event_id: 159_201,
                token_number: token,
                occurred_at: DUE,
            },
        },
        work(F::Begin {
            contract_id: CONTRACT,
        }),
    ] {
        status = session.apply(&status, "submit", action);
    }
    let partial = session.advance(status, MIDWAY);
    assert_eq!(session.capacity(81)["capacity"], 0);
    let finish = Action::Timeline {
        command: T::Advance {
            target: FINISH,
            limit: 256,
        },
    };
    let fresh = session_envelope(&partial, finish);
    for day_wall_ms in [600000, 60000, 10000, 1000] {
        let speed = session.result(json!({"command":"speed","day_wall_ms":day_wall_ms}));
        assert_eq!(speed["day_wall_ms"], day_wall_ms);
        same_session_commit(&partial, &speed);
        let running = session.result(json!({"command":"resume"}));
        assert_eq!(running["paused"], false);
        same_session_commit(&partial, &running);
        let rejected = session.request(json!({"command":"step","envelope":fresh}));
        assert_eq!(rejected["error"]["code"], "pause_state");
        let rejected = session.request(json!({"command":"run","envelope":fresh}));
        assert_eq!(rejected["error"]["code"], "timeline_step_only");
        let paused = session.result(json!({"command":"pause"}));
        assert_eq!(paused["paused"], true);
        same_session_commit(&partial, &paused);
    }
    let saved = session.result(json!({"command":"checkpoint"}));
    same_session_commit(&partial, &saved);
    session.finish();

    let reopened = Store::open(&world, rules).unwrap();
    assert_eq!(reopened.state_hash().unwrap(), partial["state_sha256"]);
    let engine = reopened.engine().unwrap();
    let view = engine.world().view();
    let labor = view.facility_work.unwrap().records[0].clone().unwrap();
    assert_eq!(labor.phase, "active");
    assert_eq!(
        (labor.work_seconds, labor.earned_cents, labor.paid_cents),
        (2161, 4802, 0)
    );
    let capital = serde_json::to_value(engine.asset_capital_summary().unwrap()).unwrap();
    assert_eq!(capital["subsequent_expense"], 4814);
    drop(reopened);

    let mut session = Session::open(&executable, &world, &evidence, "cold-session");
    let cold = session.result(json!({"command":"status"}));
    assert_eq!(cold["paused"], true);
    same_session_commit(&partial, &cold);
    assert_eq!(
        session.result(json!({"command":"receipt","operation_id":fresh.operation_id}))["state"],
        "unknown"
    );
    let finished = session.advance(cold, FINISH);
    assert_eq!(session.capacity(81)["capacity"], 0);
    let restore = work(F::Restore {
        contract_id: CONTRACT,
    });
    let rejected =
        session.result(json!({"command":"submit","envelope":session_envelope(&finished, restore)}));
    assert_eq!(rejected["outcome"]["model"]["Err"], "invalid_operation");
    let exited = session.apply(
        &rejected["status"],
        "submit",
        Action::Venue {
            use_id: SITE,
            command: V::SafeExit {
                event_id: 159_202,
                token_number: token,
                occurred_at: FINISH,
            },
        },
    );
    assert_eq!(session.capacity(1592)["occupied"], 0);
    assert_eq!(session.capacity(81)["capacity"], 0);
    let restored = session.apply(&exited, "submit", restore);
    assert_eq!(session.capacity(81)["capacity"], 2);
    let paid = session.apply(
        &restored,
        "submit",
        work(F::Pay {
            contract_id: CONTRACT,
            cents: 8800,
        }),
    );
    assert_eq!(paid["committed_game_seconds"], FINISH);
    session.finish();

    let store = Store::open(&world, rules).unwrap();
    assert_eq!(store.state_hash().unwrap(), paid["state_sha256"]);
    let engine = store.engine().unwrap();
    assert!(engine.facility_work_is_authenticated() && engine.asset_capital_is_ready());
    let view = engine.world().view();
    let labor = view.facility_work.unwrap().records[0].clone().unwrap();
    assert_eq!(
        (labor.work_seconds, labor.earned_cents, labor.paid_cents),
        (3960, 8800, 8800)
    );
    let capital = serde_json::to_value(engine.asset_capital_summary().unwrap()).unwrap();
    assert_eq!(capital["subsequent_expense"], 8825);
    let maintenance = engine.maintenance_summary().unwrap();
    assert_eq!(
        (
            maintenance.condition_bps,
            maintenance.due,
            maintenance.suspended
        ),
        (9900, Some(false), false)
    );
    fs::write(
        evidence.join("session-result.json"),
        serde_json::to_vec_pretty(&json!({
            "partial": partial, "partial_subsequent_expense": 4814, "final": paid,
            "labor": labor, "capital": capital, "maintenance": maintenance, "restored_capacity": 2,
        }))
        .unwrap(),
    )
    .unwrap();
}
