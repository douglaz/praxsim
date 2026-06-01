//! The acting man: ordinal value scale, wants, satisfaction, and consumption.

use crate::good::{GoodId, Horizon, Stock, FOOD};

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

#[derive(Clone, Debug)]
pub struct Agent {
    pub id: AgentId,
    pub scale: Vec<Want>,
    pub stock: Stock,
    pub labor_capacity: u32,
    /// Lifetime diagnostic count of missed food units; it never affects planning.
    pub hunger_deficit: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Consumption {
    pub food_consumed: u32,
    pub hunger_deficit: u32,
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
    /// Clear tick-local satisfaction and mark on-hand `Next` goods provisioned.
    ///
    /// Higher-ranked `Now` wants reserve stock for the consumption pass but are
    /// not marked satisfied here. `Later` goods require a capital-using recipe
    /// in the simulator.
    pub fn recompute_satisfaction(&mut self) {
        for want in &mut self.scale {
            want.satisfied = false;
        }

        let mut reserved = Vec::new();
        let mut blocked_goods: Vec<GoodId> = Vec::new();
        for want in &mut self.scale {
            if let WantKind::Good(good) = want.kind {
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
        self.first_unsatisfied_rank(WantKind::Good(good))
    }

    pub fn first_unsatisfied_leisure_rank(&self) -> Option<usize> {
        self.first_unsatisfied_rank(WantKind::Leisure)
    }

    pub fn consume_now_wants(&mut self) -> Consumption {
        self.consume_now_wants_with_provisions().0
    }

    pub(crate) fn consume_now_wants_with_provisions(&mut self) -> (Consumption, TickProvisions) {
        let (consumption, allocations) = self.consume_now_wants_with_allocations();
        let provisions = self.provisions_after_consumption(&allocations);
        self.recompute_satisfaction_with_provisions(&provisions);

        (consumption, provisions)
    }

    pub(crate) fn recompute_satisfaction_with_provisions(&mut self, provisions: &TickProvisions) {
        for want in &mut self.scale {
            want.satisfied = false;
        }

        let mut reserved = Vec::new();
        for (good, qty) in &provisions.reserved {
            reserve(&mut reserved, *good, *qty);
        }

        let stock = &self.stock;
        let mut blocked_goods: Vec<GoodId> = Vec::new();
        for (index, want) in self.scale.iter_mut().enumerate() {
            if provisions.provided.get(index).copied().unwrap_or(false) {
                continue;
            }

            if let WantKind::Good(good) = want.kind {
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
                    if matches!(want.horizon, Horizon::Next) {
                        reserve(&mut reserved, good, want.qty);
                    }
                }
                continue;
            }
            if let WantKind::Good(good) = want.kind {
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
    use crate::good::{Horizon, Stock, FOOD, NET};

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
        };

        let consumption = agent.consume_now_wants();

        assert_eq!(consumption, Default::default());
        assert!(agent.scale[0].satisfied);
    }
}
