//! Present-gold for future-gold loan books and debt settlement.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

use crate::agent::{Agent, AgentId};
use crate::good::Gold;
use crate::project::Tick;
use crate::purpose::{DebtPurpose, LoanPurpose, M2ProjectId};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct DebtId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DebtState {
    Open,
    Settled,
    Defaulted,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DebtContract {
    pub id: DebtId,
    pub lender: AgentId,
    pub borrower: AgentId,
    pub opened_tick: Tick,
    pub due_tick: Tick,
    pub principal: Gold,
    pub due: Gold,
    pub paid: Gold,
    pub state: DebtState,
    pub purpose: DebtPurpose,
}

impl DebtContract {
    pub fn remaining_due(&self) -> Gold {
        self.due.saturating_sub(self.paid)
    }

    pub fn is_open(&self) -> bool {
        self.state == DebtState::Open
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoanSide {
    Lend,
    Borrow,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoanOrder {
    pub agent: AgentId,
    pub side: LoanSide,
    pub present: Gold,
    pub future_limit: Gold,
    pub horizon: u8,
    pub seq: u64,
    pub expires_tick: u64,
    pub purpose: LoanPurpose,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoanTrade {
    pub tick: u64,
    pub lender: AgentId,
    pub borrower: AgentId,
    pub present: Gold,
    pub future_due: Gold,
    pub horizon: u8,
    pub debt: DebtId,
    pub purpose: LoanPurpose,
    pub project: Option<M2ProjectId>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DebtSettlementSummary {
    pub settled: u32,
    pub defaulted: u32,
    pub paid: Gold,
    pub unpaid: Gold,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LoanReservations {
    present_gold: Vec<(AgentId, Gold)>,
    future_due: Vec<(AgentId, u8, Gold)>,
}

impl LoanReservations {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn reserved_gold(&self, agent: AgentId) -> Gold {
        self.present_gold
            .iter()
            .find(|(entry, _)| *entry == agent)
            .map(|(_, gold)| *gold)
            .unwrap_or(Gold::ZERO)
    }

    pub fn reserved_future_due(&self, agent: AgentId, horizon: u8) -> Gold {
        self.future_due
            .iter()
            .filter(|(entry, entry_horizon, _)| *entry == agent && *entry_horizon == horizon)
            .fold(Gold::ZERO, |total, (_, _, due)| total.saturating_add(*due))
    }

    pub fn reserved_future_due_entries(&self, agent: AgentId) -> Vec<(u8, Gold)> {
        self.future_due
            .iter()
            .filter(|(entry, _, _)| *entry == agent)
            .map(|(_, horizon, due)| (*horizon, *due))
            .collect()
    }

    pub fn future_due_entries(&self) -> &[(AgentId, u8, Gold)] {
        &self.future_due
    }

    pub fn reserve_order(&mut self, agents: &[Agent], order: &LoanOrder) -> bool {
        match order.side {
            LoanSide::Lend => {
                let Some(agent) = agents.iter().find(|agent| agent.id == order.agent) else {
                    return false;
                };
                if agent.gold.saturating_sub(self.reserved_gold(order.agent)) < order.present {
                    return false;
                }
                self.add_present(order.agent, order.present);
                true
            }
            LoanSide::Borrow => {
                self.add_future(order.agent, order.horizon, order.future_limit);
                true
            }
        }
    }

    pub fn release_order(&mut self, order: &LoanOrder) {
        match order.side {
            LoanSide::Lend => self.release_present(order.agent, order.present),
            LoanSide::Borrow => self.release_future(order.agent, order.horizon, order.future_limit),
        }
    }

    fn release_filled(&mut self, order: &LoanOrder) {
        self.release_order(order);
    }

    fn add_present(&mut self, agent: AgentId, amount: Gold) {
        if amount == Gold::ZERO {
            return;
        }
        if let Some((_, reserved)) = self
            .present_gold
            .iter_mut()
            .find(|(entry, _)| *entry == agent)
        {
            *reserved = reserved.saturating_add(amount);
        } else {
            self.present_gold.push((agent, amount));
            self.present_gold.sort_by_key(|(entry, _)| *entry);
        }
    }

    fn add_future(&mut self, agent: AgentId, horizon: u8, due: Gold) {
        if due == Gold::ZERO {
            return;
        }
        self.future_due.push((agent, horizon, due));
        self.future_due
            .sort_by_key(|(entry, entry_horizon, _)| (*entry, *entry_horizon));
    }

    fn release_present(&mut self, agent: AgentId, amount: Gold) {
        if let Some((_, reserved)) = self
            .present_gold
            .iter_mut()
            .find(|(entry, _)| *entry == agent)
        {
            *reserved = reserved.saturating_sub(amount);
        }
        self.present_gold.retain(|(_, gold)| *gold > Gold::ZERO);
    }

    fn release_future(&mut self, agent: AgentId, horizon: u8, due: Gold) {
        if let Some(index) = self
            .future_due
            .iter()
            .position(|entry| entry.0 == agent && entry.1 == horizon && entry.2 == due)
        {
            self.future_due.remove(index);
        }
    }
}

pub struct LoanOrderBook {
    pub lends: BTreeMap<(Gold, u64), LoanOrder>,
    pub borrows: BTreeMap<(Reverse<Gold>, u64), LoanOrder>,
    live_seqs: BTreeSet<u64>,
    pub tape: Vec<LoanTrade>,
}

impl LoanOrderBook {
    pub fn new() -> Self {
        Self {
            lends: BTreeMap::new(),
            borrows: BTreeMap::new(),
            live_seqs: BTreeSet::new(),
            tape: Vec::new(),
        }
    }

    pub fn add_order(
        &mut self,
        mut order: LoanOrder,
        tick: u64,
        agents: &mut [Agent],
        reservations: &mut LoanReservations,
        debts: &mut Vec<DebtContract>,
        next_debt_id: &mut u64,
    ) -> Vec<LoanTrade> {
        if order.present == Gold::ZERO
            || order.future_limit == Gold::ZERO
            || order.horizon == 0
            || order.expires_tick <= tick
        {
            reservations.release_order(&order);
            return Vec::new();
        }

        let trades = match order.side {
            LoanSide::Borrow => {
                self.match_borrow(&mut order, tick, agents, reservations, debts, next_debt_id)
            }
            LoanSide::Lend => {
                self.match_lend(&mut order, tick, agents, reservations, debts, next_debt_id)
            }
        };

        if !trades
            .iter()
            .any(|trade| trade.lender == order.agent || trade.borrower == order.agent)
        {
            self.insert(order);
        }
        self.tape.extend(trades.iter().cloned());
        trades
    }

    pub fn purge_expired(&mut self, tick: u64, reservations: &mut LoanReservations) -> u32 {
        let mut expired = 0;
        let lend_keys = self
            .lends
            .iter()
            .filter(|(_, order)| order.expires_tick <= tick)
            .map(|(key, _)| *key)
            .collect::<Vec<_>>();
        for key in lend_keys {
            if let Some(order) = self.lends.remove(&key) {
                self.live_seqs.remove(&order.seq);
                reservations.release_order(&order);
                expired += 1;
            }
        }

        let borrow_keys = self
            .borrows
            .iter()
            .filter(|(_, order)| order.expires_tick <= tick)
            .map(|(key, _)| *key)
            .collect::<Vec<_>>();
        for key in borrow_keys {
            if let Some(order) = self.borrows.remove(&key) {
                self.live_seqs.remove(&order.seq);
                reservations.release_order(&order);
                expired += 1;
            }
        }
        expired
    }

    pub fn has_live(&self, agent: AgentId, side: LoanSide, present: Gold, horizon: u8) -> bool {
        let matches_order = |order: &LoanOrder| {
            order.agent == agent
                && order.side == side
                && order.present == present
                && order.horizon == horizon
        };
        match side {
            LoanSide::Lend => self.lends.values().any(matches_order),
            LoanSide::Borrow => self.borrows.values().any(matches_order),
        }
    }

    pub fn has_live_with_purpose(
        &self,
        agent: AgentId,
        side: LoanSide,
        present: Gold,
        horizon: u8,
        purpose: &LoanPurpose,
    ) -> bool {
        let matches_order = |order: &LoanOrder| {
            order.agent == agent
                && order.side == side
                && order.present == present
                && order.horizon == horizon
                && order.purpose == *purpose
        };
        match side {
            LoanSide::Lend => self.lends.values().any(matches_order),
            LoanSide::Borrow => self.borrows.values().any(matches_order),
        }
    }

    pub fn live_order_counts(&self) -> (u32, u32) {
        (
            u32::try_from(self.lends.len()).unwrap_or(u32::MAX),
            u32::try_from(self.borrows.len()).unwrap_or(u32::MAX),
        )
    }

    fn match_borrow(
        &mut self,
        order: &mut LoanOrder,
        tick: u64,
        agents: &mut [Agent],
        reservations: &mut LoanReservations,
        debts: &mut Vec<DebtContract>,
        next_debt_id: &mut u64,
    ) -> Vec<LoanTrade> {
        let mut trades = Vec::new();
        let mut skipped_resting = BTreeSet::new();
        loop {
            let mut selected = None;
            for (key, resting) in &self.lends {
                if skipped_resting.contains(&resting.seq) {
                    continue;
                }
                if resting.future_limit > order.future_limit {
                    break;
                }
                if resting.present == order.present
                    && resting.horizon == order.horizon
                    && resting.agent != order.agent
                {
                    selected = Some((*key, resting.clone()));
                    break;
                }
            }
            let Some((key, resting)) = selected else {
                break;
            };
            self.lends.remove(&key);
            self.live_seqs.remove(&resting.seq);
            let mut settlement = LoanSettlement {
                agents,
                reservations,
                debts,
                next_debt_id,
            };
            let Some(trade) =
                apply_loan_trade(tick, &resting, order, resting.future_limit, &mut settlement)
            else {
                skipped_resting.insert(resting.seq);
                self.insert(resting);
                continue;
            };
            trades.push(trade);
            break;
        }
        trades
    }

    fn match_lend(
        &mut self,
        order: &mut LoanOrder,
        tick: u64,
        agents: &mut [Agent],
        reservations: &mut LoanReservations,
        debts: &mut Vec<DebtContract>,
        next_debt_id: &mut u64,
    ) -> Vec<LoanTrade> {
        let mut trades = Vec::new();
        let mut skipped_resting = BTreeSet::new();
        loop {
            let mut selected = None;
            for (key, resting) in &self.borrows {
                if skipped_resting.contains(&resting.seq) {
                    continue;
                }
                if resting.future_limit < order.future_limit {
                    break;
                }
                if resting.present == order.present
                    && resting.horizon == order.horizon
                    && resting.agent != order.agent
                {
                    selected = Some((*key, resting.clone()));
                    break;
                }
            }
            let Some((key, resting)) = selected else {
                break;
            };
            self.borrows.remove(&key);
            self.live_seqs.remove(&resting.seq);
            let mut settlement = LoanSettlement {
                agents,
                reservations,
                debts,
                next_debt_id,
            };
            let Some(trade) =
                apply_loan_trade(tick, order, &resting, resting.future_limit, &mut settlement)
            else {
                skipped_resting.insert(resting.seq);
                self.insert(resting);
                continue;
            };
            trades.push(trade);
            break;
        }
        trades
    }

    fn insert(&mut self, order: LoanOrder) {
        self.live_seqs.insert(order.seq);
        match order.side {
            LoanSide::Lend => {
                self.lends.insert((order.future_limit, order.seq), order);
            }
            LoanSide::Borrow => {
                self.borrows
                    .insert((Reverse(order.future_limit), order.seq), order);
            }
        }
    }
}

impl Default for LoanOrderBook {
    fn default() -> Self {
        Self::new()
    }
}

struct LoanSettlement<'a> {
    agents: &'a mut [Agent],
    reservations: &'a mut LoanReservations,
    debts: &'a mut Vec<DebtContract>,
    next_debt_id: &'a mut u64,
}

fn apply_loan_trade(
    tick: u64,
    lend: &LoanOrder,
    borrow: &LoanOrder,
    future_due: Gold,
    settlement: &mut LoanSettlement<'_>,
) -> Option<LoanTrade> {
    if lend.agent == borrow.agent
        || lend.side != LoanSide::Lend
        || borrow.side != LoanSide::Borrow
        || lend.present != borrow.present
        || lend.horizon != borrow.horizon
    {
        return None;
    }
    let id = DebtId(*settlement.next_debt_id);
    let next_debt_id = settlement.next_debt_id.checked_add(1)?;
    let agent_index = sorted_agent_index(settlement.agents);
    let lender_pos = agent_position(&agent_index, lend.agent)?;
    let borrower_pos = agent_position(&agent_index, borrow.agent)?;
    if lender_pos == borrower_pos || settlement.agents[lender_pos].gold < lend.present {
        return None;
    }
    let borrower_gold = settlement.agents[borrower_pos]
        .gold
        .checked_add(lend.present)?;
    let lender_gold = settlement.agents[lender_pos]
        .gold
        .checked_sub(lend.present)?;

    settlement.reservations.release_filled(lend);
    settlement.reservations.release_filled(borrow);
    settlement.agents[lender_pos].gold = lender_gold;
    settlement.agents[borrower_pos].gold = borrower_gold;

    *settlement.next_debt_id = next_debt_id;
    let purpose = match borrow.purpose {
        LoanPurpose::Consumption => DebtPurpose::Consumption,
        LoanPurpose::ProjectFunding(plan) => DebtPurpose::ProjectFunding {
            plan,
            project: None,
        },
    };
    let debt = DebtContract {
        id,
        lender: lend.agent,
        borrower: borrow.agent,
        opened_tick: Tick(tick),
        due_tick: Tick(tick.saturating_add(u64::from(lend.horizon))),
        principal: lend.present,
        due: future_due,
        paid: Gold::ZERO,
        state: DebtState::Open,
        purpose,
    };
    settlement.debts.push(debt);

    Some(LoanTrade {
        tick,
        lender: lend.agent,
        borrower: borrow.agent,
        present: lend.present,
        future_due,
        horizon: lend.horizon,
        debt: id,
        purpose: borrow.purpose.clone(),
        project: None,
    })
}

pub fn settle_due_debts(
    agents: &mut [Agent],
    debts: &mut [DebtContract],
    tick: Tick,
) -> DebtSettlementSummary {
    let mut summary = DebtSettlementSummary::default();
    let agent_index = sorted_agent_index(agents);
    for debt in debts.iter_mut() {
        if debt.state != DebtState::Open || debt.due_tick > tick {
            continue;
        }
        let Some(lender_pos) = agent_position(&agent_index, debt.lender) else {
            continue;
        };
        let Some(borrower_pos) = agent_position(&agent_index, debt.borrower) else {
            continue;
        };
        if lender_pos == borrower_pos {
            continue;
        }
        let owed = debt.remaining_due();
        if owed == Gold::ZERO {
            debt.state = DebtState::Settled;
            summary.settled += 1;
            continue;
        }

        let lender_headroom = Gold(u64::MAX.saturating_sub(agents[lender_pos].gold.0));
        let paid_headroom = Gold(u64::MAX.saturating_sub(debt.paid.0));
        let payment = agents[borrower_pos]
            .gold
            .min(owed)
            .min(lender_headroom)
            .min(paid_headroom);
        if payment > Gold::ZERO {
            let Some(borrower_gold) = agents[borrower_pos].gold.checked_sub(payment) else {
                continue;
            };
            let Some(lender_gold) = agents[lender_pos].gold.checked_add(payment) else {
                continue;
            };
            let Some(paid) = debt.paid.checked_add(payment) else {
                continue;
            };
            agents[borrower_pos].gold = borrower_gold;
            agents[lender_pos].gold = lender_gold;
            debt.paid = paid;
            summary.paid = summary.paid.saturating_add(payment);
        }

        if debt.paid >= debt.due {
            debt.state = DebtState::Settled;
            summary.settled += 1;
        } else {
            debt.state = DebtState::Defaulted;
            summary.defaulted += 1;
            summary.unpaid = summary.unpaid.saturating_add(debt.remaining_due());
        }
    }
    summary
}

fn sorted_agent_index(agents: &[Agent]) -> Vec<(AgentId, usize)> {
    let mut index = agents
        .iter()
        .enumerate()
        .map(|(position, agent)| (agent.id, position))
        .collect::<Vec<_>>();
    index.sort_by_key(|(agent, _)| *agent);
    index
}

fn agent_position(index: &[(AgentId, usize)], agent: AgentId) -> Option<usize> {
    index
        .binary_search_by_key(&agent, |(entry, _)| *entry)
        .ok()
        .map(|position| index[position].1)
}

#[cfg(test)]
mod tests {
    use super::{
        settle_due_debts, DebtContract, DebtId, DebtState, LoanOrder, LoanOrderBook,
        LoanReservations, LoanSide,
    };
    use crate::agent::{Agent, AgentId, Role, Want, WantKind};
    use crate::good::{Gold, Horizon, Stock, GOLD};
    use crate::project::Tick;
    use crate::purpose::{DebtPurpose, LoanPurpose};

    fn agent(id: u32, gold: Gold) -> Agent {
        Agent {
            id: AgentId(id),
            scale: vec![Want {
                kind: WantKind::Good(GOLD),
                horizon: Horizon::Later(4),
                qty: 1,
                satisfied: false,
            }],
            stock: Stock::new(3),
            gold,
            labor_capacity: 0,
            hunger_deficit: 0,
            roles: vec![Role::Trader],
            expect: Vec::new(),
        }
    }

    fn order(agent: u32, side: LoanSide, future_limit: Gold, seq: u64) -> LoanOrder {
        LoanOrder {
            agent: AgentId(agent),
            side,
            present: Gold(1),
            future_limit,
            horizon: 4,
            seq,
            expires_tick: 3,
            purpose: LoanPurpose::Consumption,
        }
    }

    #[test]
    fn loan_book_matches_at_resting_future_due() {
        let mut agents = vec![agent(1, Gold(5)), agent(2, Gold(4))];
        let mut reservations = LoanReservations::new();
        let mut book = LoanOrderBook::new();
        let mut debts = Vec::new();
        let mut next_debt_id = 1;

        let lend = order(1, LoanSide::Lend, Gold(2), 1);
        assert!(reservations.reserve_order(&agents, &lend));
        assert!(book
            .add_order(
                lend,
                0,
                &mut agents,
                &mut reservations,
                &mut debts,
                &mut next_debt_id,
            )
            .is_empty());
        let borrow = order(2, LoanSide::Borrow, Gold(3), 2);
        assert!(reservations.reserve_order(&agents, &borrow));
        let trades = book.add_order(
            borrow,
            0,
            &mut agents,
            &mut reservations,
            &mut debts,
            &mut next_debt_id,
        );

        assert_eq!(trades.len(), 1);
        assert_eq!(trades[0].future_due, Gold(2));
        assert_eq!(agents[0].gold, Gold(4));
        assert_eq!(agents[1].gold, Gold(5));
        assert_eq!(debts[0].due, Gold(2));
    }

    #[test]
    fn loan_book_rejects_self_loans() {
        let mut agents = vec![agent(1, Gold(5))];
        let mut reservations = LoanReservations::new();
        let mut book = LoanOrderBook::new();
        let mut debts = Vec::new();
        let mut next_debt_id = 1;
        let lend = order(1, LoanSide::Lend, Gold(2), 1);
        assert!(reservations.reserve_order(&agents, &lend));
        book.add_order(
            lend,
            0,
            &mut agents,
            &mut reservations,
            &mut debts,
            &mut next_debt_id,
        );
        let borrow = order(1, LoanSide::Borrow, Gold(3), 2);
        assert!(reservations.reserve_order(&agents, &borrow));

        let trades = book.add_order(
            borrow,
            0,
            &mut agents,
            &mut reservations,
            &mut debts,
            &mut next_debt_id,
        );

        assert!(trades.is_empty());
        assert_eq!(book.live_order_counts(), (1, 1));
        assert!(debts.is_empty());
    }

    #[test]
    fn loan_book_skips_failed_resting_lend() {
        let mut agents = vec![agent(1, Gold(1)), agent(2, Gold(4)), agent(3, Gold(5))];
        let mut reservations = LoanReservations::new();
        let mut book = LoanOrderBook::new();
        let mut debts = Vec::new();
        let mut next_debt_id = 1;
        let stale_lend = order(1, LoanSide::Lend, Gold(2), 1);
        assert!(reservations.reserve_order(&agents, &stale_lend));
        assert!(book
            .add_order(
                stale_lend,
                0,
                &mut agents,
                &mut reservations,
                &mut debts,
                &mut next_debt_id,
            )
            .is_empty());
        agents[0].gold = Gold::ZERO;

        let valid_lend = order(3, LoanSide::Lend, Gold(2), 2);
        assert!(reservations.reserve_order(&agents, &valid_lend));
        assert!(book
            .add_order(
                valid_lend,
                0,
                &mut agents,
                &mut reservations,
                &mut debts,
                &mut next_debt_id,
            )
            .is_empty());
        let borrow = order(2, LoanSide::Borrow, Gold(3), 3);
        assert!(reservations.reserve_order(&agents, &borrow));
        let trades = book.add_order(
            borrow,
            0,
            &mut agents,
            &mut reservations,
            &mut debts,
            &mut next_debt_id,
        );

        assert_eq!(trades.len(), 1);
        assert_eq!(trades[0].lender, AgentId(3));
        assert_eq!(agents[2].gold, Gold(4));
        assert_eq!(agents[1].gold, Gold(5));
    }

    #[test]
    fn exhausted_debt_id_counter_rejects_loan_without_collision() {
        let mut agents = vec![agent(1, Gold(5)), agent(2, Gold(4))];
        let mut reservations = LoanReservations::new();
        let mut book = LoanOrderBook::new();
        let mut debts = Vec::new();
        let mut next_debt_id = u64::MAX;
        let lend = order(1, LoanSide::Lend, Gold(2), 1);
        assert!(reservations.reserve_order(&agents, &lend));
        assert!(book
            .add_order(
                lend,
                0,
                &mut agents,
                &mut reservations,
                &mut debts,
                &mut next_debt_id,
            )
            .is_empty());
        let borrow = order(2, LoanSide::Borrow, Gold(3), 2);
        assert!(reservations.reserve_order(&agents, &borrow));
        let trades = book.add_order(
            borrow,
            0,
            &mut agents,
            &mut reservations,
            &mut debts,
            &mut next_debt_id,
        );

        assert!(trades.is_empty());
        assert!(debts.is_empty());
        assert_eq!(next_debt_id, u64::MAX);
        assert_eq!(agents[0].gold, Gold(5));
        assert_eq!(agents[1].gold, Gold(4));
        assert_eq!(book.live_order_counts(), (1, 1));
    }

    #[test]
    fn loan_expiry_releases_present_gold_reserve() {
        let agents = vec![agent(1, Gold(5))];
        let mut reservations = LoanReservations::new();
        let mut book = LoanOrderBook::new();
        let lend = order(1, LoanSide::Lend, Gold(2), 1);
        assert!(reservations.reserve_order(&agents, &lend));
        assert_eq!(reservations.reserved_gold(AgentId(1)), Gold(1));
        book.add_order(
            lend,
            0,
            &mut agents.clone(),
            &mut reservations,
            &mut Vec::new(),
            &mut 1,
        );

        assert_eq!(book.purge_expired(3, &mut reservations), 1);
        assert_eq!(reservations.reserved_gold(AgentId(1)), Gold::ZERO);
    }

    #[test]
    fn debt_settlement_transfers_existing_gold() {
        let mut agents = vec![agent(1, Gold(0)), agent(2, Gold(5))];
        let mut debts = vec![DebtContract {
            id: DebtId(1),
            lender: AgentId(1),
            borrower: AgentId(2),
            opened_tick: Tick(0),
            due_tick: Tick(1),
            principal: Gold(1),
            due: Gold(3),
            paid: Gold::ZERO,
            state: DebtState::Open,
            purpose: DebtPurpose::Consumption,
        }];

        let summary = settle_due_debts(&mut agents, &mut debts, Tick(1));

        assert_eq!(summary.settled, 1);
        assert_eq!(agents[0].gold, Gold(3));
        assert_eq!(agents[1].gold, Gold(2));
        assert_eq!(debts[0].state, DebtState::Settled);
    }

    #[test]
    fn debt_default_conserves_gold() {
        let mut agents = vec![agent(1, Gold(1)), agent(2, Gold(2))];
        let initial = agents
            .iter()
            .fold(Gold::ZERO, |total, agent| total.saturating_add(agent.gold));
        let mut debts = vec![DebtContract {
            id: DebtId(1),
            lender: AgentId(1),
            borrower: AgentId(2),
            opened_tick: Tick(0),
            due_tick: Tick(1),
            principal: Gold(1),
            due: Gold(5),
            paid: Gold::ZERO,
            state: DebtState::Open,
            purpose: DebtPurpose::Consumption,
        }];

        let summary = settle_due_debts(&mut agents, &mut debts, Tick(1));
        let final_gold = agents
            .iter()
            .fold(Gold::ZERO, |total, agent| total.saturating_add(agent.gold));

        assert_eq!(summary.defaulted, 1);
        assert_eq!(final_gold, initial);
        assert_eq!(agents[0].gold, Gold(3));
        assert_eq!(agents[1].gold, Gold::ZERO);
        assert_eq!(debts[0].state, DebtState::Defaulted);
    }

    #[test]
    fn debt_settlement_receiver_overflow_defaults_without_partial_transfer() {
        let mut agents = vec![agent(1, Gold(u64::MAX)), agent(2, Gold(1))];
        let mut debts = vec![DebtContract {
            id: DebtId(1),
            lender: AgentId(1),
            borrower: AgentId(2),
            opened_tick: Tick(0),
            due_tick: Tick(1),
            principal: Gold(1),
            due: Gold(1),
            paid: Gold::ZERO,
            state: DebtState::Open,
            purpose: DebtPurpose::Consumption,
        }];

        let summary = settle_due_debts(&mut agents, &mut debts, Tick(1));

        assert_eq!(summary.defaulted, 1);
        assert_eq!(summary.unpaid, Gold(1));
        assert_eq!(agents[0].gold, Gold(u64::MAX));
        assert_eq!(agents[1].gold, Gold(1));
        assert_eq!(debts[0].paid, Gold::ZERO);
        assert_eq!(debts[0].state, DebtState::Defaulted);
    }
}
