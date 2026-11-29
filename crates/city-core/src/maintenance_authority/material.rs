//! Two original receipts acquire the exact missing maintenance lot. The
//! buyer's existing material and the purchased slice keep their original curves.
use super::repair;
use crate::{assembly::{Commodity, Stock, World}, transaction::TxError, units::{frozen_lot_basis_delta, Money, Quantity}};
use serde::{Serialize,Deserialize};
use sha2::{Digest,Sha256};

#[derive(Clone,Copy,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MaterialLot {
    pub stock:u32,
    pub lot:u32,
    pub origin_quantity:Quantity,
    pub origin_basis:Money,
    pub offset:Quantity,
    pub quantity:Quantity,
    pub basis:Money,
}

impl MaterialLot {
    pub(crate) fn from_stock(stock:Stock, quantity:Quantity)->Result<Self,TxError>{
        if stock.commodity!=Commodity::Raw || stock.lot_id==0 || quantity==Quantity::ZERO || quantity>stock.quantity {
            return Err(TxError::Stock);
        }
        let (_,basis)=frozen_lot_basis_delta(stock.origin_quantity,stock.origin_basis,stock.offset,quantity)
            .map_err(|_|TxError::Stock)?;
        Ok(Self{stock:stock.id,lot:stock.lot_id,origin_quantity:stock.origin_quantity,origin_basis:stock.origin_basis,
            offset:stock.offset,quantity,basis})
    }

    fn prefix(self,quantity:Quantity)->Result<Money,TxError>{
        if quantity>self.quantity{return Err(TxError::Stock);}
        frozen_lot_basis_delta(self.origin_quantity,self.origin_basis,self.offset,quantity)
            .map(|(_,cost)|cost).map_err(|_|TxError::Stock)
    }
}

#[derive(Clone,Copy,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MaterialQuote {
    pub contract:u64,
    pub buyer:u32,
    pub seller:u32,
    pub material_stock:u32,
    pub ordinal:u64,
    pub already_issued:Quantity,
    pub existing:Option<MaterialLot>,
    pub incoming:MaterialLot,
}

impl MaterialQuote {
    pub fn sha256(self)->Result<[u8;32],TxError>{
        let domain=match self.ordinal {
            2=>"second-service-material-v1",
            3=>"third-service-material-v1",
            _=>return Err(TxError::InvalidOperation),
        };
        Ok(Sha256::digest(serde_json::to_vec(&(domain,self))
            .map_err(|_|TxError::InvalidOperation)?).into())
    }

    fn portions(self,taken:Quantity)->Result<(Quantity,Quantity),TxError>{
        let existing=self.existing.map_or(Quantity::ZERO,|lot|lot.quantity).min(taken);
        let purchased=taken.checked_sub(existing).map_err(|_|TxError::Stock)?;
        if purchased>self.incoming.quantity{return Err(TxError::Stock);}
        Ok((existing,purchased))
    }

    fn cost_prefix(self,taken:Quantity)->Result<Money,TxError>{
        let (existing,purchased)=self.portions(taken)?;
        let old=self.existing.map_or(Ok(Money::ZERO),|lot|lot.prefix(existing))?;
        old.checked_add(self.incoming.prefix(purchased)?).map_err(|_|TxError::Overflow)
    }
}

#[derive(Clone,Copy,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ticket {pub operation:u64,pub at:u64}

#[derive(Clone,Copy,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Purchase {
    pub quote:MaterialQuote,
    pub ordered:Ticket,
    pub received:Option<Ticket>,
}

impl Purchase {
    pub(crate) fn issued_cost(self,previous:Quantity,increment:Quantity)->Result<Money,TxError>{
        if self.received.is_none(){return Err(TxError::Stock);}
        let before=previous.checked_sub(self.quote.already_issued).map_err(|_|TxError::Stock)?;
        let next=before.checked_add(increment).map_err(|_|TxError::Overflow)?;
        self.quote.cost_prefix(next)?.checked_sub(self.quote.cost_prefix(before)?).map_err(|_|TxError::Stock)
    }
}

#[derive(Clone,Copy,Debug,PartialEq,Eq,Serialize)]
pub struct MaterialView {
    pub purchase:Purchase,
    pub existing_remaining:Quantity,
    pub incoming_remaining:Quantity,
    pub remaining_basis:Money,
}

pub(crate) fn view(runtime:&super::Runtime)->Result<Option<MaterialView>,TxError>{
    let Some(purchase)=runtime.repair.as_ref().and_then(|r|r.third_purchase.or(r.purchase)) else {return Ok(None);};
    let snap=runtime.snapshot.as_ref().ok_or(TxError::InvalidOperation)?;
    let (_,_,done,_,partial)=snap.maintenance_progress(runtime.opening.component).ok_or(TxError::InvalidOperation)?;
    let issued=if done>=purchase.quote.ordinal {snap.profile().service_material}else{partial};
    let q=purchase.quote;
    let taken=issued.checked_sub(q.already_issued).map_err(|_|TxError::Stock)?;
    let (old,new)=q.portions(taken)?;
    let existing_remaining=q.existing.map_or(Quantity::ZERO,|lot|lot.quantity).checked_sub(old).map_err(|_|TxError::Stock)?;
    let incoming_remaining=if purchase.received.is_some(){q.incoming.quantity.checked_sub(new).map_err(|_|TxError::Stock)?}
        else if new==Quantity::ZERO{Quantity::ZERO}else{return Err(TxError::Stock);};
    let held_basis=q.existing.map_or(Money::ZERO,|lot|lot.basis)
        .checked_add(if purchase.received.is_some(){q.incoming.basis}else{Money::ZERO}).map_err(|_|TxError::Overflow)?;
    let remaining_basis=held_basis.checked_sub(q.cost_prefix(taken)?).map_err(|_|TxError::Stock)?;
    Ok(Some(MaterialView{purchase,existing_remaining,incoming_remaining,remaining_basis}))
}

pub(crate) fn quote(world:&World,contract:u64,source:u32)->Result<MaterialQuote,TxError>{
    let f=world.facility_work.as_deref().filter(|f|f.is_ready()).ok_or(TxError::InvalidOperation)?;
    let m=f.maintenance.as_deref().ok_or(TxError::InvalidOperation)?;
    let snap=m.snapshot.as_ref().ok_or(TxError::InvalidOperation)?;
    let project=world.construction.as_ref().ok_or(TxError::InvalidOperation)?;
    let repair=m.repair.as_deref().ok_or(TxError::InvalidOperation)?;
    let row=f.state.records().iter().flatten().find(|r|r.contract_id==contract).ok_or(TxError::InvalidOperation)?;
    if m.opening.version!=super::REPAIR_VERSION || m.opening.contract_id!=contract || !m.is_suspended() {
        return Err(TxError::InvalidOperation);
    }
    let due=repair::next_order(snap)?.ok_or(TxError::InvalidOperation)?;
    let (_,_,done,_,issued)=snap.maintenance_progress(m.opening.component).ok_or(TxError::InvalidOperation)?;
    use crate::facility_work::Phase;
    match (done,due.ordinal,row.phase) {
        (1,2,Phase::Stopped) if repair.purchase.is_none()=>{},
        (2,3,Phase::Stopped|Phase::Active) if due.kind==crate::asset_maintenance::DueKind::MinimumService
            && repair.third_purchase.is_none()=>{},
        _=>return Err(TxError::InvalidOperation),
    }
    let need=snap.profile().service_material.checked_sub(issued).map_err(|_|TxError::Stock)?;
    let get=|id:u32|world.stock_handle(id).ok().and_then(|h|world.stocks.get(h).ok()).copied().ok_or(TxError::Stock);
    let buyer=get(m.opening.material_stock)?;
    let seller=get(source)?;
    if buyer.quantity>=need || source==buyer.id || project.owner==project.contractor
        || buyer.owner!=world.account_handle(project.owner).map_err(|_|TxError::InvalidHandle)?
        || seller.owner!=world.account_handle(project.contractor).map_err(|_|TxError::InvalidHandle)?
        || world.boot.as_ref().is_some_and(|b|b.governs(source))
        || world.economy.as_ref().is_some_and(|e|e.governs(source)) || world.exchange.is_some() {
        return Err(TxError::Stock);
    }
    let existing=if buyer.quantity==Quantity::ZERO{None}else{Some(MaterialLot::from_stock(buyer,buyer.quantity)?)};
    let incoming=MaterialLot::from_stock(seller,need.checked_sub(buyer.quantity).map_err(|_|TxError::Stock)?)?;
    Ok(MaterialQuote{contract,buyer:project.owner,seller:project.contractor,material_stock:buyer.id,ordinal:due.ordinal,
        already_issued:issued,existing,incoming})
}
