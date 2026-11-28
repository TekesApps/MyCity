//! #159 actual due and original-pool suspension. Not complete maintenance acceptance.
use mycity_core::{assembly,boot::{Command as B,Facility},construction::{EngineCommand as C,GateDecision,Phase,OPERATION_PREFIX},
    facility_authority::Command as F,housing,service_delivery_authority::{Command as D,Motion},
    timeline::{Command as T,PayrollSpec,Cycle,DAY},transaction::{Action,Caller,Engine,Envelope,Resource,TxError},units::{Money,GameTime}};
use std::sync::atomic::{AtomicU64,Ordering};
#[path="../../../tests/fixtures/finite-city/maintenance_opening.rs"]mod fixture;
const COMMISSION:u64=61200;
const DUE:u64=30*DAY+COMMISSION;
static NEXT:AtomicU64=AtomicU64::new(7_000_000);
fn request(e:&Engine,action:Action)->Envelope{let(s,r)=e.world().scope_revision();Envelope{world:s.world(),branch:s.branch(),operation_id:NEXT.fetch_add(1,Ordering::Relaxed),expected_revision:r,actions:vec![action]}}
fn retain_failure(e:&Engine,env:&Envelope){if let Some(root)=std::env::var_os("MYCITY_MAINTENANCE_ROOT"){
    let p=std::path::Path::new(&root).join(format!("failed-{}",env.operation_id));std::fs::create_dir(&p).unwrap();
    std::fs::write(p.join("world.json"),e.export_checkpoint().unwrap()).unwrap();std::fs::write(p.join("request.json"),serde_json::to_vec(env).unwrap()).unwrap();}}
fn apply(e:&mut Engine,caller:Caller,action:Action)->Envelope{let env=request(e,action);if let Err(error)=e.execute(caller,env.clone()){retain_failure(e,&env);panic!("{caller:?} {env:?}: {error:?}");}env}
fn effect(e:&mut Engine,actor:u32,command:C)->Envelope{let p=e.world().view().construction.unwrap();let mut env=request(e,Action::Construction{command});env.operation_id=OPERATION_PREFIX|(p.id<<32)|u64::from(p.next_effect);if let Err(error)=e.execute(Caller::Account(actor),env.clone()){retain_failure(e,&env);panic!("{env:?}: {error:?}");}env}
fn advance(e:&mut Engine,target:u64){for _ in 0..8192{let p=e.timeline().unwrap().progress;if p.target.is_none()&&p.last_complete==target{return;}apply(e,Caller::System,Action::Timeline{command:T::Advance{target,limit:256}});}panic!("unfinished {target}");}
fn resource(e:&Engine)->Resource{*e.resources().iter().find(|r|r.id==81).unwrap()}
fn reject(e:&mut Engine,caller:Caller,action:Action,error:TxError){let before=e.export_checkpoint().unwrap();let hash=e.state_hash();let env=request(e,action);assert_eq!(e.execute(caller,env),Err(error));assert_eq!(e.state_hash(),hash);assert_eq!(e.export_checkpoint().unwrap(),before);}
fn commissioned()->Engine {commissioned_with(fixture::registered_input())}
fn commissioned_with(raw:serde_json::Value)->Engine {
    let mut e=Engine::new(assembly::assemble(&serde_json::to_vec(&raw).unwrap()).unwrap(),fixture::registered_resources()).unwrap();
    apply(&mut e,Caller::System,Action::Timeline{command:T::Enable});
    let offer:housing::GenesisLeaseOffer=serde_json::from_value(raw["housing"]["lease_offers"][0].clone()).unwrap();
    apply(&mut e,Caller::Account(2),Action::HousingLease{offer_id:901,offer_sha256:housing::genesis_lease_offer_sha256(offer)});
    apply(&mut e,Caller::System,Action::Timeline{command:T::AddPayroll{spec:PayrollSpec{id:21,payer:7,payee:2,home_city:0,hourly_cents:Money::new(10).unwrap(),cycle:Cycle::Daily,ends_at:3*DAY}}});
    for(actor,command)in[(7,C::File),(2,C::DecideGate{gate_id:1,decision:GateDecision::Accepted,evidence_id:11}),(1,C::DecideGate{gate_id:2,decision:GateDecision::Accepted,evidence_id:12}),(7,C::Prepare)]{apply(&mut e,Caller::Account(actor),Action::Construction{command});}
    effect(&mut e,7,C::Start);
    for(facility,target)in[(Facility::Pump,60),(Facility::Generator,120)]{apply(&mut e,Caller::System,Action::Boot{command:B::Start{facility,reverse_request:false}});advance(&mut e,target);}
    advance(&mut e,28800);apply(&mut e,Caller::Account(3),Action::ServiceDelivery{command:D::Accept{household:7,crew:1}});advance(&mut e,33900);
    assert_eq!(e.service_needs_summary().unwrap().delivery.unwrap().trips[0].motion,Motion::Finished);
    advance(&mut e,COMMISSION);effect(&mut e,4,C::Work{at:GameTime::new(COMMISSION as i64).unwrap(),elapsed_seconds:COMMISSION as u32,worker_seconds:28800});
    effect(&mut e,4,C::SubmitInspection);effect(&mut e,1,C::AcceptInspection{inspector:1,accepted:true});
    assert_eq!(resource(&e).capacity,2);assert_eq!(e.maintenance_summary().unwrap().condition_bps,10000);e
}
fn through_day_thirty(e:&mut Engine){
    for day in 1..=30 {advance(e,day*DAY);apply(e,Caller::System,Action::TownSettle{profile_id:1});}
    let v=e.world().view();let raw=v.stocks.iter().find(|s|s.id==15).unwrap();assert_eq!((raw.quantity.value(),raw.basis.value()),(638,638));
    assert_eq!(v.accounts.iter().find(|a|a.id==7).unwrap().cash.value(),72835);
    assert_eq!(v.accounts.iter().map(|a|a.cash.value()).sum::<i64>(),3100000);
    assert!(!e.timeline().unwrap().payroll[0].working);
}
#[test]
fn real_due_refuses_new_use_but_drains_reserved_and_occupied_responsibility(){
    let mut e=commissioned();
    reject(&mut e,Caller::Account(7),Action::FacilityWork{command:F::Suspend{contract_id:22}},TxError::InvalidOperation);
    let reserve=apply(&mut e,Caller::Account(2),Action::ReserveCapacity{resource:81,units:1});
    let token=e.journal().iter().find(|r|r.operation_id==reserve.operation_id).unwrap().outcome.as_ref().unwrap().created_tokens[0].unwrap();
    through_day_thirty(&mut e);advance(&mut e,DUE-1);let before=e.maintenance_summary().unwrap();assert_eq!(before.due,Some(false));assert_eq!(before.condition_bps,9701);
    advance(&mut e,DUE);let m=e.maintenance_summary().unwrap();assert_eq!(m.due,Some(true));assert!(!m.suspended);assert_eq!((m.at,m.condition_bps),(DUE,9700));
    reject(&mut e,Caller::Account(2),Action::ReserveCapacity{resource:81,units:1},TxError::Capacity);
    reject(&mut e,Caller::Account(2),Action::FacilityWork{command:F::Suspend{contract_id:22}},TxError::Unauthorized);
    reject(&mut e,Caller::Account(7),Action::FacilityWork{command:F::Suspend{contract_id:22}},TxError::Capacity);
    apply(&mut e,Caller::Account(2),Action::OccupyCapacity{token});assert_eq!(resource(&e).occupied,1);
    reject(&mut e,Caller::Account(7),Action::FacilityWork{command:F::Suspend{contract_id:22}},TxError::Capacity);
    apply(&mut e,Caller::Account(2),Action::ReleaseCapacity{token});
    let capital=e.asset_capital_summary().unwrap();let before=e.world().view();let stock=before.stocks;let accounts=before.accounts;
    let suspended=apply(&mut e,Caller::Account(7),Action::FacilityWork{command:F::Suspend{contract_id:22}});
    assert_eq!((resource(&e).capacity,resource(&e).reserved,resource(&e).occupied),(0,0,0));assert!(e.maintenance_summary().unwrap().suspended);
    let p=e.world().view().construction.unwrap();assert_eq!(p.phase,Phase::Operational);assert!(p.operating_published);assert_eq!(e.asset_capital_summary(),Some(capital));
    let after=e.world().view();assert_eq!(after.stocks,stock);assert_eq!(after.accounts,accounts);
    let hash=e.state_hash();e.execute(Caller::Account(7),suspended).unwrap();assert_eq!(e.state_hash(),hash);assert_eq!(resource(&e).capacity,0);
    reject(&mut e,Caller::Account(7),Action::FacilityWork{command:F::Suspend{contract_id:22}},TxError::InvalidOperation);
    let saved=e.export_checkpoint().unwrap();let restored=Engine::restore_checkpoint(&saved).unwrap();assert_eq!(restored.export_checkpoint().unwrap(),saved);
    assert_eq!(resource(&restored).capacity,0);assert_eq!(restored.maintenance_summary(),e.maintenance_summary());assert!(!restored.facility_work_is_authenticated());
    // Store must check original receipts before this raw checkpoint can resume.
    assert!(restored.owned_capacity_bytes()<=mycity_core::transaction::ENGINE_BYTE_BUDGET);
}
#[test]
fn permanently_withdrawing_a_suspended_contribution_does_not_remove_it_twice(){
    let mut e=commissioned();through_day_thirty(&mut e);advance(&mut e,DUE);
    apply(&mut e,Caller::Account(7),Action::FacilityWork{command:F::Suspend{contract_id:22}});
    apply(&mut e,Caller::Account(7),Action::Construction{command:C::BeginDemolition{waste_receiver:4}});
    for(actor,gate)in[(2,1),(1,2)]{apply(&mut e,Caller::Account(actor),Action::Construction{command:C::DecideGate{gate_id:gate,decision:GateDecision::Accepted,evidence_id:20+u64::from(gate)}});}
    apply(&mut e,Caller::Account(7),Action::Construction{command:C::Prepare});effect(&mut e,7,C::Start);
    assert_eq!(resource(&e).capacity,0);let p=e.world().view().construction.unwrap();assert_eq!(p.phase,Phase::Demolition);assert!(!p.operating_published);
    let capital=serde_json::to_value(e.asset_capital_summary().unwrap()).unwrap();assert_eq!(capital["stopped_at"],DUE);assert_eq!(capital["commissioned_at"],COMMISSION);assert_eq!(capital["basis"],28916);
    assert!(e.leases().iter().flatten().any(|l|l.actor==7&&l.occupied)); // Existing demolition/site responsibility survives.
}

#[test]
fn temporary_outage_does_not_stop_an_unfinished_original_depreciation_curve(){
    let mut raw=fixture::registered_input();raw["asset_capital"]["policy"]["life_seconds"]=serde_json::json!(90*DAY);
    let mut e=commissioned_with(raw);
    for day in 1..=30 {advance(&mut e,day*DAY);apply(&mut e,Caller::System,Action::TownSettle{profile_id:1});}
    let before=serde_json::to_value(e.asset_capital_summary().unwrap()).unwrap();assert_eq!(before["charged"],390);
    advance(&mut e,DUE);apply(&mut e,Caller::Account(7),Action::FacilityWork{command:F::Suspend{contract_id:22}});
    advance(&mut e,31*DAY);apply(&mut e,Caller::System,Action::TownSettle{profile_id:1});
    let after=serde_json::to_value(e.asset_capital_summary().unwrap()).unwrap();assert_eq!(after["charged"],403);
    assert_eq!(after["commissioned_at"],COMMISSION);assert_eq!(after["basis"],28916);assert!(after["stopped_at"].is_null());assert_eq!(resource(&e).capacity,0);
}
#[test]
fn old_registration_only_strategy_does_not_reinterpret_its_clock_or_receipts(){
    let mut raw=fixture::registered_input();raw["facility_work"]["maintenance"]["version"]=serde_json::json!(mycity_core::maintenance_authority::REGISTRATION_ONLY_VERSION);
    let mut e=commissioned_with(raw);let original=e.maintenance_summary().unwrap();assert_eq!(original.strategy_version,1);assert_eq!(original.due,None);
    let env=request(&e,Action::Timeline{command:T::Advance{target:COMMISSION+3600,limit:256}});let mut record=None;
    let outcome=e.execute_recorded(Caller::System,env,|_,r|{record=Some(*r);Ok::<(),std::convert::Infallible>(())}).unwrap();assert!(outcome.is_ok());
    assert!(record.unwrap().facility_context().and_then(|v|v.maintenance).is_none());advance(&mut e,COMMISSION+3600);
    assert_eq!(e.maintenance_summary(),Some(original));let bytes=e.export_checkpoint().unwrap();let recovered=Engine::restore_checkpoint(&bytes).unwrap();
    assert_eq!(recovered.maintenance_summary(),Some(original));assert_eq!(recovered.export_checkpoint().unwrap(),bytes);
}
