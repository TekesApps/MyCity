//! Original Store evidence for #159 outage and #160 exhausted-lot projection.
use mycity_core::{boot::{Command as B,Facility},facility_authority::Command as F,
    timeline::DAY,transaction::{Action,Caller,Envelope}};
use mycity_storage::{Store,WritePoint};
use std::{fs,path::{Path,PathBuf},io};
use serde_json::{Value,json};
#[path="../../../tests/fixtures/finite-city/maintenance_opening.rs"]mod fixture;
const RULES:&str="finite-maintenance-v1";
#[path="support/maintenance.rs"]mod support;
use support::{advance,apply,request,COMMISSION,DUE};
fn dir(label:&str)->PathBuf{let base=PathBuf::from(std::env::var_os("MYCITY_MAINTENANCE_ROOT").expect("retained SSD root required")).canonicalize().unwrap();assert!(base.starts_with("/Volumes/HP P900/dev/MyCity/work"));let p=base.join(label);fs::create_dir(&p).unwrap();println!("RETAINED_MAINTENANCE_STORE={}",p.display());p}
fn setup(p:&Path,maintenance:bool)->Store {
    let(raw,resources)=if maintenance{(fixture::registered_input(),fixture::registered_resources())}else{(fixture::base_input(),fixture::resources())};
    let bytes=serde_json::to_vec(&raw).unwrap();fs::write(p.join("opening.json"),&bytes).unwrap();
    let mut s=Store::create(&p.join("world"),&bytes,resources,RULES).unwrap();
    support::commission(&mut s,&raw);
    s
}
fn cold(p:&Path,s:Store,replay:Option<(u32,Envelope)>,label:&str){
    use std::{process::{Command,Stdio},time::{Duration,Instant}};
    let cfg=json!({"world":p.join("world"),"hash":s.state_hash().unwrap(),"sequence":s.committed_sequence(),
        "maintenance":s.engine().unwrap().maintenance_summary(),"replay":replay});
    fs::write(p.join(format!("{label}-input.json")),serde_json::to_vec(&cfg).unwrap()).unwrap();drop(s);
    let mut child=Command::new(std::env::current_exe().unwrap()).args(["--ignored","--exact","maintenance_cold_probe","--test-threads=1","--nocapture"])
        .env("MYCITY_MAINTENANCE_COLD",cfg.to_string()).stdout(Stdio::from(fs::File::create(p.join(format!("{label}-stdout.log"))).unwrap()))
        .stderr(Stdio::from(fs::File::create(p.join(format!("{label}-stderr.log"))).unwrap())).spawn().unwrap();
    let started=Instant::now();loop{if let Some(status)=child.try_wait().unwrap(){fs::write(p.join(format!("{label}-result.json")),json!({"pid":child.id(),"exit":status.code(),"seconds":started.elapsed().as_secs_f64()}).to_string()).unwrap();assert!(status.success(),"retained cold failure: {label}");return;}
        if started.elapsed()>Duration::from_secs(60){child.kill().unwrap();child.wait().unwrap();panic!("retained cold timeout: {label}");}std::thread::sleep(Duration::from_millis(20));}
}
#[test]#[ignore]
fn maintenance_cold_probe(){
    let cfg:Value=serde_json::from_str(&std::env::var("MYCITY_MAINTENANCE_COLD").unwrap()).unwrap();let mut s=Store::open(Path::new(cfg["world"].as_str().unwrap()),RULES).unwrap();
    let e=s.engine().unwrap();assert!(e.facility_work_is_authenticated()&&e.asset_capital_is_ready()&&e.service_needs_is_authenticated());
    assert_eq!(serde_json::to_value(e.maintenance_summary()).unwrap(),cfg["maintenance"]);
    assert_eq!(serde_json::to_value(s.state_hash().unwrap()).unwrap(),cfg["hash"]);assert_eq!(s.committed_sequence(),cfg["sequence"].as_u64().unwrap());
    if !cfg["replay"].is_null(){let(actor,env):(u32,Envelope)=serde_json::from_value(cfg["replay"].clone()).unwrap();let caller=if actor==0{Caller::System}else{Caller::Account(actor)};
        assert!(s.execute(caller,env).unwrap().model.is_ok());assert_eq!(s.committed_sequence(),cfg["sequence"].as_u64().unwrap());assert_eq!(serde_json::to_value(s.state_hash().unwrap()).unwrap(),cfg["hash"]);}
}
fn empty_power(s:&Store){let v=s.engine().unwrap().world().view();let p=v.stocks.iter().find(|s|s.id==3002).unwrap();assert_eq!((p.quantity.value(),p.basis.value(),p.origin_quantity.value(),p.origin_basis.value(),p.offset.value()),(0,0,400000,730,400000));}
#[test]
fn exhausted_exact_pool_keeps_idle_closes_and_real_refill_across_wal_and_checkpoint(){
    let p=dir("empty-pool");let mut s=setup(&p,false);assert!(s.engine().unwrap().maintenance_summary().is_none());
    let mut last=None;for day in 1..=4{advance(&mut s,day*DAY);last=Some(apply(&mut s,Caller::System,Action::TownSettle{profile_id:1}));}
    empty_power(&s);let exports=s.engine().unwrap().world().view().boot.unwrap();
    cold(&p,s,last.map(|e|(0,e)),"empty-wal");let mut s=Store::open(&p.join("world"),RULES).unwrap();
    advance(&mut s,5*DAY);let closed=apply(&mut s,Caller::System,Action::TownSettle{profile_id:1});empty_power(&s);s.checkpoint().unwrap();
    cold(&p,s,Some((0,closed)),"empty-checkpoint");let mut s=Store::open(&p.join("world"),RULES).unwrap();empty_power(&s);
    apply(&mut s,Caller::System,Action::Boot{command:B::Start{facility:Facility::Generator,reverse_request:false}});advance(&mut s,5*DAY+60);
    let v=s.engine().unwrap().world().view();let power=v.stocks.iter().find(|s|s.id==3002).unwrap();assert_eq!((power.quantity.value(),power.basis.value(),power.origin_quantity.value(),power.origin_basis.value(),power.offset.value()),(400000,730,400000,730,0));
    let after=v.boot.unwrap();assert_eq!(after.exports,exports.exports);assert_eq!(after.exported_basis,exports.exported_basis);
    advance(&mut s,6*DAY);apply(&mut s,Caller::System,Action::TownSettle{profile_id:1});s.checkpoint().unwrap();cold(&p,s,None,"refill-checkpoint");
}
#[test]
fn actual_suspension_lost_reply_and_cold_restore_keep_capacity_and_due_once(){
    let p=dir("suspension");let mut s=setup(&p,true);
    let early_hash=s.state_hash().unwrap();let before_owned=s.engine().unwrap().owned_capacity_bytes();s.checkpoint().unwrap();drop(s);
    let mut s=Store::open(&p.join("world"),RULES).unwrap();assert_eq!(s.state_hash().unwrap(),early_hash);
    fs::write(p.join("early-recovery-owned.json"),json!({"before":before_owned,"restored":s.engine().unwrap().owned_capacity_bytes(),"limit":mycity_core::transaction::ENGINE_BYTE_BUDGET}).to_string()).unwrap();
    for day in 1..=30{advance(&mut s,day*DAY);apply(&mut s,Caller::System,Action::TownSettle{profile_id:1});}
    advance(&mut s,DUE);let before=s.engine().unwrap().maintenance_summary().unwrap();assert_eq!(before.condition_bps,9700);assert_eq!(before.due,Some(true));assert!(!before.suspended);
    let env=request(&s,Action::FacilityWork{command:F::Suspend{contract_id:22}});
    let outcome=s.execute_with_observer(Caller::Account(7),env.clone(),|point|if point==WritePoint::CurrentRenamed{Err(io::Error::other("suspension reply lost"))}else{Ok(())});assert!(outcome.is_err());drop(s);
    let mut s=Store::open(&p.join("world"),RULES).unwrap();let e=s.engine().unwrap();assert!(e.facility_work_is_authenticated());
    let m=e.maintenance_summary().unwrap();assert_eq!(m.due,Some(true));assert!(m.suspended);assert_eq!(m.condition_bps,9700);assert_eq!(e.resources().iter().find(|r|r.id==81).unwrap().capacity,0);
    let capital=serde_json::to_value(e.asset_capital_summary().unwrap()).unwrap();assert!(capital["stopped_at"].is_null());assert_eq!(capital["commissioned_at"],COMMISSION);
    s.checkpoint().unwrap();cold(&p,s,Some((7,env)),"suspended-checkpoint");
    let mut s=Store::open(&p.join("world"),RULES).unwrap();advance(&mut s,DUE+600);assert!(s.engine().unwrap().maintenance_summary().unwrap().suspended);
    assert_eq!(s.engine().unwrap().resources().iter().find(|r|r.id==81).unwrap().capacity,0);s.checkpoint().unwrap();cold(&p,s,None,"suspended-later-clock");
}

