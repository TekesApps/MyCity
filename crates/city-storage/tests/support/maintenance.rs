use mycity_core::{
    boot::{Command as B, Facility},
    construction::{EngineCommand as C, GateDecision, OPERATION_PREFIX},
    housing,
    service_delivery_authority::{Command as D, Motion},
    timeline::{Command as T, Cycle, PayrollSpec, DAY},
    transaction::{Action, Caller, Envelope},
    units::{GameTime, Money},
};
use mycity_storage::Store;

pub const COMMISSION: u64 = 61_200;
pub const DUE: u64 = 30 * DAY + COMMISSION;
pub fn request(s: &Store, action: Action) -> Envelope {
    let (scope, revision) = s.engine().unwrap().world().scope_revision();
    Envelope {
        world: scope.world(),
        branch: scope.branch(),
        operation_id: 10_000_000 + s.committed_sequence(),
        expected_revision: revision,
        actions: vec![action],
    }
}
pub fn apply(s: &mut Store, caller: Caller, action: Action) -> Envelope {
    let e = request(s, action);
    let out = s.execute(caller, e.clone()).unwrap();
    assert!(out.model.is_ok(), "{e:?}: {out:?}");
    e
}
fn effect(s: &mut Store, actor: u32, command: C) -> Envelope {
    let p = s.engine().unwrap().world().view().construction.unwrap();
    let mut e = request(s, Action::Construction { command });
    e.operation_id = OPERATION_PREFIX | (p.id << 32) | u64::from(p.next_effect);
    let out = s.execute(Caller::Account(actor), e.clone()).unwrap();
    assert!(out.model.is_ok(), "{e:?}: {out:?}");
    e
}
pub fn advance(s: &mut Store, target: u64) {
    for _ in 0..8192 {
        let p = s.engine().unwrap().timeline().unwrap().progress;
        if p.target.is_none() && p.last_complete == target {
            return;
        }
        apply(
            s,
            Caller::System,
            Action::Timeline {
                command: T::Advance { target, limit: 256 },
            },
        );
    }
    panic!("unfinished {target}");
}
pub fn commission(s: &mut Store, raw: &serde_json::Value) {
    apply(s, Caller::System, Action::Timeline { command: T::Enable });
    let offer: housing::GenesisLeaseOffer =
        serde_json::from_value(raw["housing"]["lease_offers"][0].clone()).unwrap();
    apply(
        s,
        Caller::Account(2),
        Action::HousingLease {
            offer_id: 901,
            offer_sha256: housing::genesis_lease_offer_sha256(offer),
        },
    );
    apply(
        s,
        Caller::System,
        Action::Timeline {
            command: T::AddPayroll {
                spec: PayrollSpec {
                    id: 21,
                    payer: 7,
                    payee: 2,
                    home_city: 0,
                    hourly_cents: Money::new(10).unwrap(),
                    cycle: Cycle::Daily,
                    ends_at: 3 * DAY,
                },
            },
        },
    );
    for (actor, command) in [
        (7, C::File),
        (
            2,
            C::DecideGate {
                gate_id: 1,
                decision: GateDecision::Accepted,
                evidence_id: 11,
            },
        ),
        (
            1,
            C::DecideGate {
                gate_id: 2,
                decision: GateDecision::Accepted,
                evidence_id: 12,
            },
        ),
        (7, C::Prepare),
    ] {
        apply(s, Caller::Account(actor), Action::Construction { command });
    }
    effect(s, 7, C::Start);
    for (facility, target) in [(Facility::Pump, 60), (Facility::Generator, 120)] {
        apply(
            s,
            Caller::System,
            Action::Boot {
                command: B::Start {
                    facility,
                    reverse_request: false,
                },
            },
        );
        advance(s, target);
    }
    advance(s, 28800);
    apply(
        s,
        Caller::Account(3),
        Action::ServiceDelivery {
            command: D::Accept {
                household: 7,
                crew: 1,
            },
        },
    );
    advance(s, 33900);
    assert_eq!(
        s.engine()
            .unwrap()
            .service_needs_summary()
            .unwrap()
            .delivery
            .unwrap()
            .trips[0]
            .motion,
        Motion::Finished
    );
    advance(s, COMMISSION);
    effect(
        s,
        4,
        C::Work {
            at: GameTime::new(COMMISSION as i64).unwrap(),
            elapsed_seconds: COMMISSION as u32,
            worker_seconds: 28800,
        },
    );
    effect(s, 4, C::SubmitInspection);
    effect(
        s,
        1,
        C::AcceptInspection {
            inspector: 1,
            accepted: true,
        },
    );
}
