//! #164 original Store rejection and replay controls using a retained v237 city.
//! Run the ignored test with the paths in the evidence handoff.
use mycity_core::{
    course_completion::GroupResult,
    facility_authority::Command as Work,
    member_qualification::MemberRange,
    transaction::{Action, Caller, Envelope, TxError},
    units::Money,
};
use mycity_storage::Store;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};

const RULES: &str = "finite-city-refill-maintenance-v1";
const CREW: u64 = 21_080_002;
const ORDER: u64 = 21_080_005;
const RECEIVE: u64 = 21_080_006;

#[derive(Serialize, Deserialize)]
struct Witness {
    label: String,
    actor: u32,
    envelope: Envelope,
    original: Value,
}

fn open(world: &Path) -> Store {
    Store::open(world, RULES).unwrap()
}

fn actor(id: u32) -> Caller {
    if id == 0 {
        Caller::System
    } else {
        Caller::Account(id)
    }
}

fn cli(exe: &Path, world: &Path, cmd: &str) -> Value {
    let p = Command::new(exe)
        .arg("finite-city")
        .arg(world)
        .arg(cmd)
        .output()
        .unwrap();
    assert!(
        p.status.success(),
        "{cmd}: {}",
        String::from_utf8_lossy(&p.stderr)
    );
    let result: Value = serde_json::from_slice(&p.stdout).unwrap();
    fs::write(
        world.parent().unwrap().join(format!("{cmd}.json")),
        p.stdout,
    )
    .unwrap();
    result
}

fn reject(
    world: &Path,
    label: &str,
    id: u32,
    command: Work,
    expected: TxError,
    records: &mut Vec<Witness>,
) {
    let mut s = open(world);
    let before = s.state_hash().unwrap();
    let (scope, expected_revision) = s.engine().unwrap().world().scope_revision();
    let env = Envelope {
        world: scope.world(),
        branch: scope.branch(),
        expected_revision,
        operation_id: 79_164_001 + records.len() as u64,
        actions: vec![Action::FacilityWork { command }],
    };
    assert!(s.receipt(env.operation_id).unwrap().is_none());
    let out = s.execute(actor(id), env.clone()).unwrap();
    assert_eq!(out.model, Err(expected), "{label}");
    assert!(out.has_persistent_receipt, "{label}");
    assert_eq!(
        s.state_hash().unwrap(),
        before,
        "{label} altered business state"
    );
    let original = s.receipt(env.operation_id).unwrap().unwrap();
    assert_eq!(original.actor, id);
    assert_eq!(original.outcome, Err(expected));
    assert_eq!(original.actions[0], Some(env.actions[0]));
    records.push(Witness {
        label: label.to_string(),
        actor: id,
        envelope: env,
        original: serde_json::to_value(original).unwrap(),
    });
}

fn record_committed(world: &Path, op: u64, id: u32, command: Work, records: &mut Vec<Witness>) {
    let mut s = open(world);
    let rec = s.receipt(op).unwrap().unwrap();
    assert_eq!(rec.actor, id);
    assert_eq!(rec.actions[0], Some(Action::FacilityWork { command }));
    assert!(rec.outcome.is_ok());
    let (scope, _) = s.engine().unwrap().world().scope_revision();
    records.push(Witness {
        label: format!("committed-{op}"),
        actor: id,
        original: serde_json::to_value(rec).unwrap(),
        envelope: Envelope {
            world: scope.world(),
            branch: scope.branch(),
            expected_revision: rec.expected_revision,
            operation_id: op,
            actions: vec![Action::FacilityWork { command }],
        },
    });
}

fn verify_from_new_process(dir: &Path) {
    let records: Vec<Witness> =
        serde_json::from_slice(&fs::read(dir.join("originals.json")).unwrap()).unwrap();
    assert_eq!(records.len(), 13);
    let mut s = open(&dir.join("world"));
    let before = s.state_hash().unwrap();
    let sequence = s.committed_sequence();
    for row in records {
        let op = row.envelope.operation_id;
        let original = s.receipt(op).unwrap().unwrap();
        assert_eq!(
            serde_json::to_value(original).unwrap(),
            row.original,
            "{}",
            row.label
        );
        let result = s.execute(actor(row.actor), row.envelope).unwrap();
        assert!(result.has_persistent_receipt);
        assert_eq!(result.model, original.outcome, "{}", row.label);
        println!(
            "replayed {} {} {:?}",
            row.label,
            op,
            original.outcome.as_ref().err()
        );
    }
    assert_eq!(s.state_hash().unwrap(), before);
    assert_eq!(s.committed_sequence(), sequence);
}

#[test]
#[ignore = "requires the retained v237 day-37 city, public CLI, and a fresh evidence directory"]
fn second_service_authority_receipts() {
    let output = PathBuf::from(env::var_os("MYCITY_SECOND_GATE_ROOT").unwrap());
    if env::var_os("MYCITY_SECOND_GATE_REPLAY").is_some() {
        verify_from_new_process(&output);
        return;
    }
    let exe = PathBuf::from(env::var_os("MYCITY_SECOND_GATE_CLI").unwrap());
    let source = PathBuf::from(env::var_os("MYCITY_SECOND_GATE_SOURCE").unwrap());
    fs::create_dir(&output).unwrap();
    let world = output.join("world");
    // APFS copy-on-write clone. Never open the retained source for writing.
    let cp = Command::new("cp")
        .arg("-Rc")
        .arg(source)
        .arg(&world)
        .status()
        .unwrap();
    assert!(cp.success());
    let old = cli(&exe, &world, "status");
    assert_eq!(old["town_day"], 37);
    assert_eq!(old["stocks"]["15"]["quantity"], 13);
    let outage = cli(&exe, &world, "second-outage");
    assert_eq!(outage["resources"]["81"]["capacity"], 0);
    assert_eq!(outage["maintenance"]["suspended"], true);
    assert!(outage["maintenance"]["crew_assessment_operation"].is_null());
    let assess = |start, end, result| Work::ConfirmElectricalCrew {
        contract_id: 22,
        members: MemberRange { start, end },
        result,
    };
    let mut records = Vec::new();
    for (label, id, start, end, result) in [
        ("wrong-roster", 0, 4, 8, GroupResult::Pass),
        ("failed-assessment", 0, 0, 4, GroupResult::Fail),
        ("incomplete-assessment", 0, 0, 4, GroupResult::Partial),
        ("employer-cannot-issue", 7, 0, 4, GroupResult::Pass),
    ] {
        reject(
            &world,
            label,
            id,
            assess(start, end, result),
            TxError::Unauthorized,
            &mut records,
        );
    }

    let staffed = cli(&exe, &world, "second-crew");
    assert_eq!(staffed["maintenance"]["crew_assessment_operation"], CREW);
    assert_eq!(staffed["resources"]["1592"]["occupied"], 4);
    record_committed(
        &world,
        CREW,
        0,
        assess(0, 4, GroupResult::Pass),
        &mut records,
    );
    let quote = open(&world)
        .engine()
        .unwrap()
        .maintenance_material_quote(22, 1)
        .unwrap();
    assert_eq!(quote.existing.unwrap().quantity.value(), 13);
    assert_eq!(quote.incoming.quantity.value(), 12);
    assert_eq!(quote.incoming.basis.value(), 4);
    let order = |digest| Work::OrderServiceMaterial {
        contract_id: 22,
        source_stock: 1,
        quote_sha256: digest,
    };
    let digest = quote.sha256().unwrap();
    reject(
        &world,
        "supplier-cannot-order",
        4,
        order(digest),
        TxError::Unauthorized,
        &mut records,
    );
    let mut altered = quote;
    altered.incoming.basis = Money::new(3).unwrap();
    reject(
        &world,
        "changed-price",
        7,
        order(altered.sha256().unwrap()),
        TxError::InvalidOperation,
        &mut records,
    );
    let ordered = cli(&exe, &world, "second-order");
    assert_eq!(ordered["material_purchase"]["existing_remaining"], 13);
    assert_eq!(ordered["material_purchase"]["incoming_remaining"], 0);
    record_committed(&world, ORDER, 7, order(digest), &mut records);
    let supply = |op| Work::ReceiveServiceMaterial {
        contract_id: 22,
        order_operation: op,
    };
    reject(
        &world,
        "buyer-cannot-fulfil",
        7,
        supply(ORDER),
        TxError::Unauthorized,
        &mut records,
    );
    reject(
        &world,
        "unrelated-order",
        4,
        supply(ORDER + 1000),
        TxError::InvalidOperation,
        &mut records,
    );
    // The old quote genuinely was accepted. Submitting it again under a new operation
    // would reserve the same physical stock a second time.
    reject(
        &world,
        "spent-quote-new-operation",
        7,
        order(digest),
        TxError::InvalidOperation,
        &mut records,
    );
    let supplied = cli(&exe, &world, "second-receive");
    assert_eq!(supplied["material_purchase"]["incoming_remaining"], 12);
    assert_eq!(
        supplied["stocks"]["1"]["quantity"].as_i64().unwrap(),
        staffed["stocks"]["1"]["quantity"].as_i64().unwrap() - 12
    );
    assert_eq!(
        supplied["accounts"]["7"]["cash"].as_i64().unwrap(),
        staffed["accounts"]["7"]["cash"].as_i64().unwrap() - 4
    );
    assert_eq!(
        supplied["accounts"]["4"]["cash"].as_i64().unwrap(),
        staffed["accounts"]["4"]["cash"].as_i64().unwrap() + 4
    );
    record_committed(&world, RECEIVE, 4, supply(ORDER), &mut records);
    reject(
        &world,
        "duplicate-fulfilment-new-operation",
        4,
        supply(ORDER),
        TxError::InvalidOperation,
        &mut records,
    );
    open(&world).checkpoint().unwrap();
    fs::write(
        output.join("originals.json"),
        serde_json::to_vec_pretty(&records).unwrap(),
    )
    .unwrap();
    let child = Command::new(env::current_exe().unwrap())
        .args([
            "--ignored",
            "--exact",
            "second_service_authority_receipts",
            "--nocapture",
        ])
        .env("MYCITY_SECOND_GATE_REPLAY", "1")
        .output()
        .unwrap();
    fs::write(output.join("cold-replay.stdout"), &child.stdout).unwrap();
    fs::write(output.join("cold-replay.stderr"), &child.stderr).unwrap();
    assert!(
        child.status.success(),
        "{}",
        String::from_utf8_lossy(&child.stderr)
    );
    // A zero-selection child also exits zero. Count the actual receipt verifications.
    assert_eq!(
        String::from_utf8_lossy(&child.stdout)
            .match_indices("replayed ")
            .count(),
        records.len()
    );
}
