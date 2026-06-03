//! The acting man: ordinal value scale, wants, satisfaction, and consumption.

use std::fmt;

use crate::expect::PriceBelief;
use crate::good::{Gold, GoodId, Horizon, Stock, FOOD, GOLD};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct AgentId(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WantKind {
    Good(GoodId),
    Leisure,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Want {
    pub kind: WantKind,
    pub horizon: Horizon,
    pub qty: u32,
    pub satisfied: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Household,
    Producer,
    Trader,
    Capitalist,
    Worker,
    Consumer,
}

impl fmt::Display for Role {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Role::Household => f.write_str("Household"),
            Role::Producer => f.write_str("Producer"),
            Role::Trader => f.write_str("Trader"),
            Role::Capitalist => f.write_str("Capitalist"),
            Role::Worker => f.write_str("Worker"),
            Role::Consumer => f.write_str("Consumer"),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Agent {
    pub id: AgentId,
    pub scale: Vec<Want>,
    pub stock: Stock,
    pub gold: Gold,
    pub labor_capacity: u32,
    /// Lifetime diagnostic count of missed food units; it never affects planning.
    pub hunger_deficit: u32,
    pub roles: Vec<Role>,
    pub expect: Vec<PriceBelief>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Consumption {
    pub food_consumed: u32,
    pub hunger_deficit: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Bid,
    Ask,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reservation {
    pub side: Side,
    pub good: GoodId,
    pub limit: Gold,
    pub qty: u32,
}

#[derive(Clone, Debug)]
pub(crate) struct TickProvisions {
    pub(crate) provided: Vec<bool>,
    pub(crate) allocated: Vec<u32>,
    pub(crate) reserved: Vec<(GoodId, u32)>,
}

impl TickProvisions {
    fn new(wants: usize) -> Self {
        Self {
            provided: vec![false; wants],
            allocated: vec![0; wants],
            reserved: Vec::new(),
        }
    }

    pub(crate) fn mark(&mut self, index: usize) {
        if let Some(provided) = self.provided.get_mut(index) {
            *provided = true;
        }
    }

    pub(crate) fn allocated(&self, index: usize) -> u32 {
        self.allocated.get(index).copied().unwrap_or(0)
    }

    pub(crate) fn remaining_for(&self, index: usize, qty: u32) -> u32 {
        qty.saturating_sub(self.allocated(index))
    }

    pub(crate) fn allocate(&mut self, index: usize, qty: u32) {
        if qty == 0 {
            return;
        }
        if let Some(allocated) = self.allocated.get_mut(index) {
            *allocated = allocated.saturating_add(qty);
        }
    }

    pub(crate) fn is_fully_allocated(&self, index: usize, qty: u32) -> bool {
        self.remaining_for(index, qty) == 0
    }

    pub(crate) fn reserve(&mut self, good: GoodId, qty: u32) {
        reserve(&mut self.reserved, good, qty);
    }
}

impl Agent {
    pub fn clear_satisfaction(&mut self) {
        for want in &mut self.scale {
            want.satisfied = false;
        }
    }

    /// Clear tick-local satisfaction and mark on-hand `Next` goods provisioned.
    ///
    /// Higher-ranked `Now` wants reserve stock for the consumption pass but are
    /// not marked satisfied here. `Later` goods require a capital-using recipe
    /// in the simulator.
    pub fn recompute_satisfaction(&mut self) {
        self.clear_satisfaction();

        let mut reserved = Vec::new();
        let mut reserved_gold = Gold::ZERO;
        let mut blocked_goods: Vec<GoodId> = Vec::new();
        let mut gold_blocked = false;
        for want in &mut self.scale {
            if let WantKind::Good(good) = want.kind {
                if good == GOLD {
                    if gold_blocked {
                        continue;
                    }
                    if self.gold.saturating_sub(reserved_gold).0 >= u64::from(want.qty) {
                        reserved_gold = reserved_gold.saturating_add(Gold(u64::from(want.qty)));
                        want.satisfied = true;
                    } else {
                        gold_blocked = true;
                    }
                    continue;
                }

                if blocked_goods.contains(&good) {
                    continue;
                }
                match want.horizon {
                    Horizon::Now => {
                        if available_after_reserved(&self.stock, &reserved, good) >= want.qty {
                            reserve(&mut reserved, good, want.qty);
                        } else {
                            blocked_goods.push(good);
                        }
                    }
                    Horizon::Next => {
                        if available_after_reserved(&self.stock, &reserved, good) >= want.qty {
                            reserve(&mut reserved, good, want.qty);
                            want.satisfied = true;
                        } else {
                            blocked_goods.push(good);
                        }
                    }
                    Horizon::Later(_) => {}
                }
            }
        }
    }

    pub fn first_unsatisfied_rank(&self, kind: WantKind) -> Option<usize> {
        self.scale
            .iter()
            .position(|want| !want.satisfied && want.kind == kind)
    }

    pub fn first_unsatisfied_good_rank(&self, good: GoodId) -> Option<usize> {
        let provisions = provisioning(&self.scale, &self.stock, self.gold);
        self.scale.iter().enumerate().position(|(index, want)| {
            want.kind == WantKind::Good(good)
                && !provisions.provided.get(index).copied().unwrap_or(false)
        })
    }

    pub(crate) fn stock_reserved_for_near_wants(&self, good: GoodId) -> u32 {
        let provisions = provisioning(&self.scale, &self.stock, self.gold);
        self.scale
            .iter()
            .enumerate()
            .filter(|(_, want)| {
                want.kind == WantKind::Good(good)
                    && match want.horizon {
                        Horizon::Now => !want.satisfied,
                        Horizon::Next => true,
                        Horizon::Later(_) => false,
                    }
            })
            .map(|(index, _)| provisions.allocated.get(index).copied().unwrap_or(0))
            .fold(0u32, u32::saturating_add)
    }

    pub fn first_unsatisfied_leisure_rank(&self) -> Option<usize> {
        self.first_unsatisfied_rank(WantKind::Leisure)
    }

    pub fn consume_now_wants(&mut self) -> Consumption {
        self.consume_now_wants_with_provisions().0
    }

    pub fn would_accept_buy(&self, good: GoodId, qty: u32, price: Gold) -> bool {
        price > Gold::ZERO
            && self
                .reservation_bid(good, qty)
                .map(|reservation| price <= reservation)
                .unwrap_or(false)
    }

    pub fn would_accept_sell(&self, good: GoodId, qty: u32, price: Gold) -> bool {
        price > Gold::ZERO
            && self
                .reservation_ask(good, qty)
                .map(|reservation| price >= reservation)
                .unwrap_or(false)
    }

    pub fn reservation_bid(&self, good: GoodId, qty: u32) -> Option<Gold> {
        if good == GOLD || qty == 0 || self.gold == Gold::ZERO {
            return None;
        }

        let before = provisioning(&self.scale, &self.stock, self.gold);
        let target = self.scale.iter().enumerate().position(|(index, want)| {
            want.kind == WantKind::Good(good)
                && matches!(want.horizon, Horizon::Now | Horizon::Next)
                && !before.provided.get(index).copied().unwrap_or(false)
        })?;

        let mut after_stock = self.stock.clone();
        after_stock.add(good, qty);

        let protected_gold = allocated_gold_before_rank(&self.scale, &before, target);
        let price = self.gold.checked_sub(protected_gold)?;
        if price == Gold::ZERO {
            return None;
        }
        let after_gold = self.gold.checked_sub(price)?;
        let after = provisioning(&self.scale, &after_stock, after_gold);

        if after.provided.get(target).copied().unwrap_or(false)
            && preserved_above_target(&before.provided, &after.provided, target)
        {
            Some(price)
        } else {
            None
        }
    }

    pub fn reservation_ask(&self, good: GoodId, qty: u32) -> Option<Gold> {
        if good == GOLD || qty == 0 || !self.stock.can_remove(good, qty) {
            return None;
        }

        let before = provisioning(&self.scale, &self.stock, self.gold);
        let mut removed_stock = self.stock.clone();
        if !removed_stock.remove(good, qty) {
            return None;
        }
        let after_without_price = provisioning(&self.scale, &removed_stock, self.gold);
        let lost_rank = self
            .scale
            .iter()
            .enumerate()
            .find(|(index, want)| {
                want.kind == WantKind::Good(good)
                    && before.allocated.get(*index).copied().unwrap_or(0)
                        > after_without_price
                            .allocated
                            .get(*index)
                            .copied()
                            .unwrap_or(0)
            })
            .map(|(index, _)| index)
            .unwrap_or(self.scale.len());

        if !preserved_above_target(&before.provided, &after_without_price.provided, lost_rank) {
            return None;
        }

        let price =
            first_gold_gain_price_at_or_above(&self.scale, &before.provided, self.gold, lost_rank)?;
        let after_gold = self.gold.checked_add(price)?;
        let after = provisioning(&self.scale, &removed_stock, after_gold);
        if preserved_above_target(&before.provided, &after.provided, lost_rank)
            && gold_want_gained_at_or_above(
                &self.scale,
                &before.provided,
                &after.provided,
                lost_rank,
            )
        {
            Some(price)
        } else {
            None
        }
    }

    pub(crate) fn consume_now_wants_with_provisions(&mut self) -> (Consumption, TickProvisions) {
        let (consumption, allocations) = self.consume_now_wants_with_allocations();
        let provisions = self.provisions_after_consumption(&allocations);
        self.recompute_satisfaction_with_provisions(&provisions);

        (consumption, provisions)
    }

    pub(crate) fn recompute_satisfaction_with_provisions(&mut self, provisions: &TickProvisions) {
        self.clear_satisfaction();

        let mut reserved = Vec::new();
        let mut reserved_gold = Gold::ZERO;
        let mut gold_blocked = false;
        for (good, qty) in &provisions.reserved {
            reserve(&mut reserved, *good, *qty);
        }

        let stock = &self.stock;
        let mut blocked_goods: Vec<GoodId> = Vec::new();
        for (index, want) in self.scale.iter_mut().enumerate() {
            if provisions.provided.get(index).copied().unwrap_or(false) {
                if let WantKind::Good(good) = want.kind {
                    if good == GOLD {
                        if self.gold.saturating_sub(reserved_gold).0 >= u64::from(want.qty) {
                            reserved_gold = reserved_gold.saturating_add(Gold(u64::from(want.qty)));
                        } else {
                            gold_blocked = true;
                        }
                    }
                }
                continue;
            }

            if let WantKind::Good(good) = want.kind {
                if good == GOLD {
                    if gold_blocked {
                        continue;
                    }
                    if self.gold.saturating_sub(reserved_gold).0 >= u64::from(want.qty) {
                        reserved_gold = reserved_gold.saturating_add(Gold(u64::from(want.qty)));
                        want.satisfied = true;
                    } else {
                        gold_blocked = true;
                    }
                    continue;
                }

                if blocked_goods.contains(&good) {
                    continue;
                }
                let needed = provisions.remaining_for(index, want.qty);
                match want.horizon {
                    Horizon::Now => {
                        if needed > 0 {
                            blocked_goods.push(good);
                        }
                    }
                    Horizon::Next => {
                        if needed == 0 || available_after_reserved(stock, &reserved, good) >= needed
                        {
                            reserve(&mut reserved, good, needed);
                            want.satisfied = true;
                        } else {
                            blocked_goods.push(good);
                        }
                    }
                    Horizon::Later(_) => {}
                }
            }
        }

        for (want, provided) in self.scale.iter_mut().zip(&provisions.provided) {
            if *provided {
                want.satisfied = true;
            }
        }
    }

    fn consume_now_wants_with_allocations(&mut self) -> (Consumption, Vec<u32>) {
        let mut consumption = Consumption::default();
        let mut allocations = vec![0; self.scale.len()];
        let mut reserved = Vec::new();

        for (index, want) in self.scale.iter_mut().enumerate() {
            if want.satisfied {
                if let WantKind::Good(good) = want.kind {
                    if good != GOLD && matches!(want.horizon, Horizon::Next) {
                        reserve(&mut reserved, good, want.qty);
                    }
                }
                continue;
            }
            if let WantKind::Good(good) = want.kind {
                if good == GOLD {
                    continue;
                }
                if matches!(want.horizon, Horizon::Next) {
                    let provisioned =
                        available_after_reserved(&self.stock, &reserved, good).min(want.qty);
                    reserve(&mut reserved, good, provisioned);
                    continue;
                }
            }
            if let WantKind::Good(good) = want.kind {
                if !matches!(want.horizon, Horizon::Now) {
                    continue;
                }
                if want.qty == 0 {
                    want.satisfied = true;
                    continue;
                }

                let consumed = available_after_reserved(&self.stock, &reserved, good).min(want.qty);
                if consumed > 0 {
                    self.stock.remove(good, consumed);
                    if good == FOOD {
                        consumption.food_consumed += consumed;
                    }
                    allocations[index] = consumed;
                }
                if consumed == want.qty {
                    want.satisfied = true;
                } else if good == FOOD {
                    let deficit = want.qty - consumed;
                    consumption.hunger_deficit += deficit;
                    self.hunger_deficit += deficit;
                }
            }
        }

        (consumption, allocations)
    }

    fn provisions_after_consumption(&self, consumed_by_want: &[u32]) -> TickProvisions {
        let mut provisions = TickProvisions::new(self.scale.len());
        for (index, want) in self.scale.iter().enumerate() {
            let consumed = consumed_by_want.get(index).copied().unwrap_or(0);
            if consumed > 0 {
                provisions.allocate(index, consumed);
            }
            if want.satisfied && matches!(want.horizon, Horizon::Now) {
                provisions.mark(index);
            }
        }
        provisions
    }
}

pub fn want_provisioned_by_holding(scale: &[Want], idx: usize, stock: &Stock, gold: Gold) -> bool {
    provisioning(scale, stock, gold)
        .provided
        .get(idx)
        .copied()
        .unwrap_or(false)
}

struct Provisioning {
    provided: Vec<bool>,
    allocated: Vec<u32>,
}

fn provisioning(scale: &[Want], stock: &Stock, gold: Gold) -> Provisioning {
    let mut provided = vec![false; scale.len()];
    let mut allocated = vec![0; scale.len()];
    let mut reserved = Vec::new();
    let mut blocked_goods: Vec<GoodId> = Vec::new();
    let mut reserved_gold = Gold::ZERO;
    let mut gold_blocked = false;

    for (index, want) in scale.iter().enumerate() {
        let WantKind::Good(good) = want.kind else {
            continue;
        };

        if good == GOLD {
            if gold_blocked {
                continue;
            }
            let available = gold
                .saturating_sub(reserved_gold)
                .0
                .min(u64::from(want.qty));
            if available > 0 {
                reserved_gold = reserved_gold.saturating_add(Gold(available));
                allocated[index] = u32::try_from(available).unwrap_or(u32::MAX);
            }
            if available == u64::from(want.qty) {
                provided[index] = true;
            } else {
                gold_blocked = true;
            }
            continue;
        }

        if blocked_goods.contains(&good) {
            continue;
        }
        if matches!(want.horizon, Horizon::Later(_)) {
            continue;
        }
        let available = available_after_reserved(stock, &reserved, good).min(want.qty);
        if available > 0 {
            reserve(&mut reserved, good, available);
            allocated[index] = available;
        }
        if available == want.qty {
            provided[index] = true;
        } else {
            blocked_goods.push(good);
        }
    }

    Provisioning {
        provided,
        allocated,
    }
}

fn preserved_above_target(before: &[bool], after: &[bool], target: usize) -> bool {
    before
        .iter()
        .zip(after)
        .take(target)
        .all(|(was, now)| !*was || *now)
}

fn allocated_gold_before_rank(scale: &[Want], before: &Provisioning, target: usize) -> Gold {
    let grains = scale
        .iter()
        .enumerate()
        .take(target)
        .filter(|(_, want)| want.kind == WantKind::Good(GOLD))
        .map(|(index, _)| u64::from(before.allocated.get(index).copied().unwrap_or(0)))
        .fold(0u64, u64::saturating_add);
    Gold(grains)
}

fn first_gold_gain_price_at_or_above(
    scale: &[Want],
    before: &[bool],
    gold: Gold,
    lost_rank: usize,
) -> Option<Gold> {
    let upper = if lost_rank >= scale.len() {
        scale.len()
    } else {
        lost_rank + 1
    };
    let mut required = 0u64;

    for (index, want) in scale.iter().enumerate().take(upper) {
        if want.kind != WantKind::Good(GOLD) {
            continue;
        }
        required = required.saturating_add(u64::from(want.qty));
        if before.get(index).copied().unwrap_or(false) || required <= gold.0 {
            continue;
        }
        return Some(Gold(required - gold.0));
    }

    None
}

fn gold_want_gained_at_or_above(
    scale: &[Want],
    before: &[bool],
    after: &[bool],
    lost_rank: usize,
) -> bool {
    let upper = if lost_rank >= scale.len() {
        scale.len()
    } else {
        lost_rank + 1
    };
    scale
        .iter()
        .zip(before)
        .zip(after)
        .take(upper)
        .any(|((want, was), now)| want.kind == WantKind::Good(GOLD) && !*was && *now)
}

fn available_after_reserved(stock: &Stock, reservations: &[(GoodId, u32)], good: GoodId) -> u32 {
    let reserved = reservations
        .iter()
        .filter(|(reserved_good, _)| *reserved_good == good)
        .map(|(_, qty)| *qty)
        .sum::<u32>();
    stock.get(good).saturating_sub(reserved)
}

fn reserve(reservations: &mut Vec<(GoodId, u32)>, good: GoodId, qty: u32) {
    if qty == 0 {
        return;
    }
    if let Some((_, reserved)) = reservations
        .iter_mut()
        .find(|(reserved_good, _)| *reserved_good == good)
    {
        *reserved = reserved.saturating_add(qty);
    } else {
        reservations.push((good, qty));
    }
}

#[cfg(test)]
mod tests {
    use super::{Agent, AgentId, Want, WantKind};
    use crate::good::{Gold, Horizon, Stock, FOOD, GOLD, NET, WOOD};

    #[test]
    fn consume_now_wants_respects_scale() {
        let mut stock = Stock::new(3);
        stock.add(FOOD, 1);
        let mut agent = Agent {
            id: AgentId(1),
            scale: vec![
                Want {
                    kind: WantKind::Good(FOOD),
                    horizon: Horizon::Now,
                    qty: 1,
                    satisfied: false,
                },
                Want {
                    kind: WantKind::Good(NET),
                    horizon: Horizon::Now,
                    qty: 1,
                    satisfied: false,
                },
                Want {
                    kind: WantKind::Good(FOOD),
                    horizon: Horizon::Now,
                    qty: 1,
                    satisfied: false,
                },
            ],
            stock,
            labor_capacity: 0,
            hunger_deficit: 0,
            gold: crate::good::Gold::ZERO,
            roles: vec![crate::agent::Role::Household],
            expect: Vec::new(),
        };

        let consumption = agent.consume_now_wants();

        assert_eq!(consumption.food_consumed, 1);
        assert_eq!(consumption.hunger_deficit, 1);
        assert!(agent.scale[0].satisfied);
        assert!(!agent.scale[1].satisfied);
        assert!(!agent.scale[2].satisfied);
        assert_eq!(agent.hunger_deficit, 1);
    }

    #[test]
    fn stock_does_not_satisfy_later_wants() {
        let mut stock = Stock::new(3);
        stock.add(FOOD, 10);
        let mut agent = Agent {
            id: AgentId(1),
            scale: vec![Want {
                kind: WantKind::Good(FOOD),
                horizon: Horizon::Later(4),
                qty: 1,
                satisfied: false,
            }],
            stock,
            labor_capacity: 0,
            hunger_deficit: 0,
            gold: crate::good::Gold::ZERO,
            roles: vec![crate::agent::Role::Household],
            expect: Vec::new(),
        };

        agent.recompute_satisfaction();

        assert!(!agent.scale[0].satisfied);
    }

    #[test]
    fn consume_now_wants_preserves_higher_ranked_next_food() {
        let mut stock = Stock::new(3);
        stock.add(FOOD, 1);
        let mut agent = Agent {
            id: AgentId(1),
            scale: vec![
                Want {
                    kind: WantKind::Good(FOOD),
                    horizon: Horizon::Next,
                    qty: 1,
                    satisfied: false,
                },
                Want {
                    kind: WantKind::Good(FOOD),
                    horizon: Horizon::Now,
                    qty: 1,
                    satisfied: false,
                },
            ],
            stock,
            labor_capacity: 0,
            hunger_deficit: 0,
            gold: crate::good::Gold::ZERO,
            roles: vec![crate::agent::Role::Household],
            expect: Vec::new(),
        };

        agent.recompute_satisfaction();
        let consumption = agent.consume_now_wants();

        assert_eq!(consumption.food_consumed, 0);
        assert_eq!(consumption.hunger_deficit, 1);
        assert_eq!(agent.stock.get(FOOD), 1);
        assert!(agent.scale[0].satisfied);
        assert!(!agent.scale[1].satisfied);
    }

    #[test]
    fn consume_now_wants_reserves_partial_higher_ranked_next_food() {
        let mut stock = Stock::new(3);
        stock.add(FOOD, 1);
        let mut agent = Agent {
            id: AgentId(1),
            scale: vec![
                Want {
                    kind: WantKind::Good(FOOD),
                    horizon: Horizon::Next,
                    qty: 2,
                    satisfied: false,
                },
                Want {
                    kind: WantKind::Good(FOOD),
                    horizon: Horizon::Now,
                    qty: 1,
                    satisfied: false,
                },
            ],
            stock,
            labor_capacity: 0,
            hunger_deficit: 0,
            gold: crate::good::Gold::ZERO,
            roles: vec![crate::agent::Role::Household],
            expect: Vec::new(),
        };

        agent.recompute_satisfaction();
        let consumption = agent.consume_now_wants();

        assert_eq!(consumption.food_consumed, 0);
        assert_eq!(consumption.hunger_deficit, 1);
        assert_eq!(agent.stock.get(FOOD), 1);
        assert!(!agent.scale[0].satisfied);
        assert!(!agent.scale[1].satisfied);
    }

    #[test]
    fn consume_now_wants_refreshes_lower_ranked_next_food() {
        let mut stock = Stock::new(3);
        stock.add(FOOD, 1);
        let mut agent = Agent {
            id: AgentId(1),
            scale: vec![
                Want {
                    kind: WantKind::Good(FOOD),
                    horizon: Horizon::Now,
                    qty: 1,
                    satisfied: false,
                },
                Want {
                    kind: WantKind::Good(FOOD),
                    horizon: Horizon::Next,
                    qty: 1,
                    satisfied: false,
                },
            ],
            stock,
            labor_capacity: 0,
            hunger_deficit: 0,
            gold: crate::good::Gold::ZERO,
            roles: vec![crate::agent::Role::Household],
            expect: Vec::new(),
        };

        agent.recompute_satisfaction();
        let consumption = agent.consume_now_wants();

        assert_eq!(consumption.food_consumed, 1);
        assert_eq!(consumption.hunger_deficit, 0);
        assert_eq!(agent.stock.get(FOOD), 0);
        assert!(agent.scale[0].satisfied);
        assert!(!agent.scale[1].satisfied);
    }

    #[test]
    fn consume_now_wants_does_not_double_reserve_consumed_now_food() {
        let mut stock = Stock::new(3);
        stock.add(FOOD, 2);
        let mut agent = Agent {
            id: AgentId(1),
            scale: vec![
                Want {
                    kind: WantKind::Good(FOOD),
                    horizon: Horizon::Now,
                    qty: 1,
                    satisfied: false,
                },
                Want {
                    kind: WantKind::Good(FOOD),
                    horizon: Horizon::Next,
                    qty: 1,
                    satisfied: false,
                },
            ],
            stock,
            labor_capacity: 0,
            hunger_deficit: 0,
            gold: crate::good::Gold::ZERO,
            roles: vec![crate::agent::Role::Household],
            expect: Vec::new(),
        };

        agent.recompute_satisfaction();
        let consumption = agent.consume_now_wants();

        assert_eq!(consumption.food_consumed, 1);
        assert_eq!(consumption.hunger_deficit, 0);
        assert_eq!(agent.stock.get(FOOD), 1);
        assert!(agent.scale[0].satisfied);
        assert!(agent.scale[1].satisfied);
    }

    #[test]
    fn provided_now_gold_does_not_satisfy_later_gold_again() {
        let mut agent = Agent {
            id: AgentId(1),
            scale: vec![
                Want {
                    kind: WantKind::Good(GOLD),
                    horizon: Horizon::Now,
                    qty: 1,
                    satisfied: false,
                },
                Want {
                    kind: WantKind::Good(GOLD),
                    horizon: Horizon::Later(1),
                    qty: 1,
                    satisfied: false,
                },
            ],
            stock: Stock::new(3),
            labor_capacity: 0,
            hunger_deficit: 0,
            gold: crate::good::Gold(1),
            roles: vec![crate::agent::Role::Household],
            expect: Vec::new(),
        };

        agent.recompute_satisfaction();
        agent.consume_now_wants();

        assert!(agent.scale[0].satisfied);
        assert!(!agent.scale[1].satisfied);
    }

    #[test]
    fn consume_now_wants_consumes_available_partial_qty() {
        let mut stock = Stock::new(3);
        stock.add(FOOD, 1);
        let mut agent = Agent {
            id: AgentId(1),
            scale: vec![Want {
                kind: WantKind::Good(FOOD),
                horizon: Horizon::Now,
                qty: 2,
                satisfied: false,
            }],
            stock,
            labor_capacity: 0,
            hunger_deficit: 0,
            gold: crate::good::Gold::ZERO,
            roles: vec![crate::agent::Role::Household],
            expect: Vec::new(),
        };

        let consumption = agent.consume_now_wants();

        assert_eq!(consumption.food_consumed, 1);
        assert_eq!(consumption.hunger_deficit, 1);
        assert_eq!(agent.stock.get(FOOD), 0);
        assert!(!agent.scale[0].satisfied);
        assert_eq!(agent.hunger_deficit, 1);
    }

    #[test]
    fn consume_now_wants_consumes_non_food_stock() {
        let mut stock = Stock::new(3);
        stock.add(NET, 1);
        let mut agent = Agent {
            id: AgentId(1),
            scale: vec![Want {
                kind: WantKind::Good(NET),
                horizon: Horizon::Now,
                qty: 1,
                satisfied: false,
            }],
            stock,
            labor_capacity: 0,
            hunger_deficit: 0,
            gold: crate::good::Gold::ZERO,
            roles: vec![crate::agent::Role::Household],
            expect: Vec::new(),
        };

        let consumption = agent.consume_now_wants();

        assert_eq!(consumption.food_consumed, 0);
        assert_eq!(consumption.hunger_deficit, 0);
        assert_eq!(agent.stock.get(NET), 0);
        assert!(agent.scale[0].satisfied);
    }

    #[test]
    fn consume_now_wants_preserves_satisfied_leisure() {
        let mut agent = Agent {
            id: AgentId(1),
            scale: vec![Want {
                kind: WantKind::Leisure,
                horizon: Horizon::Now,
                qty: 1,
                satisfied: true,
            }],
            stock: Stock::new(3),
            labor_capacity: 0,
            hunger_deficit: 0,
            gold: crate::good::Gold::ZERO,
            roles: vec![crate::agent::Role::Household],
            expect: Vec::new(),
        };

        let consumption = agent.consume_now_wants();

        assert_eq!(consumption, Default::default());
        assert!(agent.scale[0].satisfied);
    }

    #[test]
    fn reservation_bid_respects_scale() {
        let agent = market_agent(
            Gold(10),
            Stock::new(3),
            vec![
                good_want(GOLD, Horizon::Later(1)),
                good_want(GOLD, Horizon::Later(1)),
                good_want(GOLD, Horizon::Later(1)),
                good_want(FOOD, Horizon::Next),
            ],
        );

        assert_eq!(agent.reservation_bid(FOOD, 1), Some(Gold(7)));
        assert!(agent.would_accept_buy(FOOD, 1, Gold(7)));
        assert!(!agent.would_accept_buy(FOOD, 1, Gold(8)));
    }

    #[test]
    fn reservation_ask_respects_scale() {
        let mut stock = Stock::new(3);
        stock.add(FOOD, 1);
        let agent = market_agent(
            Gold::ZERO,
            stock,
            vec![
                good_want(FOOD, Horizon::Next),
                good_want(GOLD, Horizon::Later(1)),
            ],
        );

        assert_eq!(agent.reservation_ask(FOOD, 1), None);

        let mut stock = Stock::new(3);
        stock.add(FOOD, 1);
        let agent = market_agent(
            Gold::ZERO,
            stock,
            vec![
                good_want(GOLD, Horizon::Later(1)),
                good_want(FOOD, Horizon::Next),
            ],
        );

        assert_eq!(agent.reservation_ask(FOOD, 1), Some(Gold(1)));
        assert!(agent.would_accept_sell(FOOD, 1, Gold(1)));
        assert!(!agent.would_accept_sell(FOOD, 1, Gold::ZERO));
    }

    #[test]
    fn reservation_bid_never_exceeds_free_gold() {
        let agent = market_agent(
            Gold(2),
            Stock::new(3),
            vec![
                good_want(GOLD, Horizon::Later(1)),
                good_want(FOOD, Horizon::Next),
            ],
        );

        assert_eq!(agent.reservation_bid(FOOD, 1), Some(Gold(1)));
    }

    #[test]
    fn reservation_bid_preserves_partial_higher_ranked_gold() {
        let agent = market_agent(
            Gold(1),
            Stock::new(3),
            vec![
                Want {
                    kind: WantKind::Good(GOLD),
                    horizon: Horizon::Later(1),
                    qty: 2,
                    satisfied: false,
                },
                good_want(FOOD, Horizon::Next),
            ],
        );

        assert_eq!(agent.reservation_bid(FOOD, 1), None);
    }

    #[test]
    fn reservation_ask_preserves_partial_higher_ranked_stock() {
        let mut stock = Stock::new(3);
        stock.add(FOOD, 1);
        let agent = market_agent(
            Gold::ZERO,
            stock,
            vec![
                Want {
                    kind: WantKind::Good(FOOD),
                    horizon: Horizon::Next,
                    qty: 2,
                    satisfied: false,
                },
                good_want(GOLD, Horizon::Later(1)),
            ],
        );

        assert_eq!(agent.reservation_ask(FOOD, 1), None);
    }

    #[test]
    fn later_consumer_wants_are_not_bid_targets() {
        let agent = market_agent(
            Gold(5),
            Stock::new(3),
            vec![good_want(WOOD, Horizon::Later(1))],
        );

        assert_eq!(agent.reservation_bid(WOOD, 1), None);
    }

    fn market_agent(gold: Gold, stock: Stock, scale: Vec<Want>) -> Agent {
        Agent {
            id: AgentId(1),
            scale,
            stock,
            gold,
            labor_capacity: 0,
            hunger_deficit: 0,
            roles: vec![crate::agent::Role::Trader],
            expect: Vec::new(),
        }
    }

    fn good_want(good: crate::good::GoodId, horizon: Horizon) -> Want {
        Want {
            kind: WantKind::Good(good),
            horizon,
            qty: 1,
            satisfied: false,
        }
    }
}
