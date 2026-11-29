//! A buyer's signed lot quote and the supplier's delivery to the recipe's real input stock.
use super::*;
use crate::maintenance_authority::material::{MaterialLot, Ticket};
use sha2::Digest;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Command {
    Order {
        recipe: u32,
        source: u32,
        quote_sha256: [u8; 32],
    },
    OrderQuantity {
        recipe: u32,
        source: u32,
        output: Quantity,
        quote_sha256: [u8; 32],
    },
    Deliver {
        order: u64,
    },
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Quote {
    pub recipe: u32,
    pub buyer: u32,
    pub seller: u32,
    pub destination: u32,
    pub lot: MaterialLot,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub requested_output: Option<Quantity>,
}
impl Quote {
    pub fn order_command(&self) -> Result<Command, TxError> {
        let recipe = self.recipe;
        let source = self.lot.stock;
        let quote_sha256 = self.sha256()?;
        Ok(match self.requested_output {
            Some(output) => Command::OrderQuantity {
                recipe,
                source,
                output,
                quote_sha256,
            },
            None => Command::Order {
                recipe,
                source,
                quote_sha256,
            },
        })
    }
    pub fn sha256(&self) -> Result<[u8; 32], TxError> {
        Ok(sha2::Sha256::digest(
            serde_json::to_vec(&("production-supply-v1", self))
                .map_err(|_| TxError::InvalidOperation)?,
        )
        .into())
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Purchase {
    pub quote: Quote,
    pub ordered: Ticket,
    pub received: Option<Ticket>,
}

pub(super) fn quote(
    world: &World,
    recipe: u32,
    source: u32,
    requested_output: Option<Quantity>,
) -> Result<Quote, TxError> {
    let town = world.town.as_ref().ok_or(TxError::InvalidOperation)?;
    let f = world
        .facility_work
        .as_deref()
        .ok_or(TxError::InvalidOperation)?;
    let asset = f.maintenance.as_deref().and_then(|m| {
        m.snapshot
            .as_ref()
            .and_then(|s| s.maintenance_progress(m.opening.component))
    });
    let project = world
        .construction
        .as_ref()
        .ok_or(TxError::InvalidOperation)?;
    let (buyer, seller) = (project.owner, project.contractor);
    let cfg = town
        .profile
        .recipes
        .as_slice()
        .iter()
        .find(|r| r.recipe_id == recipe && r.employer == buyer)
        .ok_or(TxError::InvalidOperation)?;
    // The original day-91 order funds one whole worker-day. Later orders
    // can fund a smaller run at the signed supplier lot price.
    let available = match requested_output {
        None => town.state.settled_day == 91,
        Some(output) => {
            town.state.settled_day >= 93
                && output > Quantity::ZERO
                && output <= cfg.output_per_worker_day
        }
    };
    if !available
        || !matches!(asset, Some((_, _, 3, _, _)))
        || f.maintenance.as_deref().is_some_and(|m| m.is_suspended())
        || buyer == seller
        || !project.operating_published
        || [buyer, seller].iter().any(|id| {
            market_is_exiting(Some(&town.state), *id) || market_is_suspended(Some(&town.state), *id)
        })
        || world
            .boot
            .as_ref()
            .is_some_and(|b| b.governs(source) || b.governs(cfg.input_stock_id))
        || world
            .economy
            .as_ref()
            .is_some_and(|e| e.governs(source) || e.governs(cfg.input_stock_id))
        || world.exchange.is_some()
    {
        return Err(TxError::InvalidOperation);
    }
    let stock = |id| {
        world
            .stock_handle(id)
            .ok()
            .and_then(|h| world.stocks.get(h).ok())
            .copied()
            .ok_or(TxError::Stock)
    };
    let dst = stock(cfg.input_stock_id)?;
    let src = stock(source)?;
    if dst.owner
        != world
            .account_handle(buyer)
            .map_err(|_| TxError::InvalidHandle)?
        || src.owner
            != world
                .account_handle(seller)
                .map_err(|_| TxError::InvalidHandle)?
        || dst.commodity != src.commodity
        || dst.quantity != Quantity::ZERO
        || dst.basis != Money::ZERO
    {
        return Err(TxError::Stock);
    }
    let quantity = requested_output
        .unwrap_or(cfg.output_per_worker_day)
        .value()
        .checked_mul(cfg.input_per_output.value())
        .ok_or(TxError::Overflow)?;
    let lot = MaterialLot::from_stock(src, Quantity::new(quantity).map_err(|_| TxError::Stock)?)?;
    Ok(Quote {
        recipe,
        buyer,
        seller,
        destination: dst.id,
        lot,
        requested_output,
    })
}
pub(super) fn prepare(
    world: &World,
    f: &mut crate::facility_authority::Runtime,
    accounts: &mut DirtyAccounts,
    stocks: &mut DirtyStocks,
    cmd: Command,
    caller: Caller,
    ticket: Ticket,
) -> Result<(), TxError> {
    match cmd {
        Command::Order {
            recipe,
            source,
            quote_sha256,
        }
        | Command::OrderQuantity {
            recipe,
            source,
            quote_sha256,
            ..
        } => {
            let requested = match cmd {
                Command::OrderQuantity { output, .. } => Some(output),
                _ => None,
            };
            let q = quote(world, recipe, source, requested)?;
            if !matches!(caller,Caller::Account(id) if id==q.buyer) {
                return Err(TxError::Unauthorized);
            }
            if f.production_supply
                .as_deref()
                .is_some_and(|prior| requested.is_none() || prior.received.is_none())
                || q.sha256()? != quote_sha256
            {
                return Err(TxError::InvalidOperation);
            }
            f.production_supply = Some(Box::new(Purchase {
                quote: q,
                ordered: ticket,
                received: None,
            }));
        }
        Command::Deliver { order } => {
            let p = f
                .production_supply
                .as_deref_mut()
                .ok_or(TxError::InvalidOperation)?;
            let q = p.quote;
            if !matches!(caller,Caller::Account(id) if id==q.seller) {
                return Err(TxError::Unauthorized);
            }
            if p.ordered.operation != order
                || p.received.is_some()
                || q != quote(world, q.recipe, q.lot.stock, q.requested_output)?
            {
                return Err(TxError::InvalidOperation);
            }
            let src = stage_stock(
                world,
                stocks,
                world
                    .stock_ref(q.lot.stock)
                    .map_err(|_| TxError::InvalidHandle)?,
            )?;
            let dst = stage_stock(
                world,
                stocks,
                world
                    .stock_ref(q.destination)
                    .map_err(|_| TxError::InvalidHandle)?,
            )?;
            market_transfer(world, accounts, q.buyer, q.seller, q.lot.basis)?;
            consume_stock(&mut stocks[src].1, q.lot.quantity, q.lot.basis)?;
            let incoming = &mut stocks[dst].1;
            incoming.lot_id = q.lot.lot;
            incoming.origin_quantity = q.lot.origin_quantity;
            incoming.origin_basis = q.lot.origin_basis;
            incoming.offset = q.lot.offset;
            incoming.quantity = q.lot.quantity;
            incoming.basis = q.lot.basis;
            p.received = Some(ticket);
        }
    }
    Ok(())
}
