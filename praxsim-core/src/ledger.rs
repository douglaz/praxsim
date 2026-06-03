//! Monetary ledgers for M3 scenarios.

use crate::agent::{Agent, AgentId};
use crate::good::Gold;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct BankId(pub u32);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentMoneyBalance {
    pub agent: AgentId,
    pub public_specie: Gold,
    pub public_fiat: Gold,
    pub demand_claims: Vec<(BankId, Gold)>,
}

impl Default for AgentMoneyBalance {
    fn default() -> Self {
        Self {
            agent: AgentId(0),
            public_specie: Gold::ZERO,
            public_fiat: Gold::ZERO,
            demand_claims: Vec::new(),
        }
    }
}

impl AgentMoneyBalance {
    pub fn spendable_total(&self) -> Gold {
        self.public_specie
            .saturating_add(self.public_fiat)
            .saturating_add(sum_claims(&self.demand_claims))
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BaseLedger {
    pub commodity_base: Gold,
    pub fiat_base: Gold,
    pub issuer_gold_vault: Gold,
    pub issuer_fiat_unissued: Gold,
    pub bank_reserves: Gold,
    pub bank_fiat_reserves: Gold,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ClaimsLedger {
    pub demand_claims: Gold,
    pub fiduciary: Gold,
    pub time_deposits: Gold,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MoneyStock {
    pub public_specie: Gold,
    pub public_fiat: Gold,
    pub demand_claims: Gold,
    pub bank_reserves: Gold,
    pub fiduciary: Gold,
    pub time_deposits: Gold,
}

impl MoneyStock {
    pub fn tms(&self) -> Gold {
        self.public_specie
            .saturating_add(self.public_fiat)
            .saturating_add(self.demand_claims)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MoneyComposition {
    pub specie: Gold,
    pub fiat: Gold,
    pub claims: Vec<(BankId, Gold)>,
}

impl MoneyComposition {
    pub fn total(&self) -> Gold {
        self.specie
            .saturating_add(self.fiat)
            .saturating_add(sum_claims(&self.claims))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MoneyError {
    AgentNotFound(AgentId),
    InsufficientFunds {
        agent: AgentId,
        requested: Gold,
        available: Gold,
    },
    Overflow,
    ReserveBackingExceedsClaim {
        amount: Gold,
        backed_by_reserves: Gold,
    },
    ReconciliationFailed,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MoneySystem {
    pub base: BaseLedger,
    pub claims: ClaimsLedger,
    pub balances: Vec<AgentMoneyBalance>,
}

impl MoneySystem {
    pub fn from_agents(agents: &[Agent]) -> Self {
        let mut balances = agents
            .iter()
            .map(|agent| AgentMoneyBalance {
                agent: agent.id,
                public_specie: agent.gold,
                public_fiat: Gold::ZERO,
                demand_claims: Vec::new(),
            })
            .collect::<Vec<_>>();
        balances.sort_by_key(|balance| balance.agent);
        let commodity_base = sum_agent_gold(agents);
        Self {
            base: BaseLedger {
                commodity_base,
                ..BaseLedger::default()
            },
            claims: ClaimsLedger::default(),
            balances,
        }
    }

    pub fn spendable_total(&self, agent: AgentId) -> Gold {
        self.balance(agent)
            .map(AgentMoneyBalance::spendable_total)
            .unwrap_or(Gold::ZERO)
    }

    pub fn credit_specie(&mut self, agent: AgentId, amount: Gold) -> Result<(), MoneyError> {
        if amount == Gold::ZERO {
            self.ensure_balance(agent);
            return Ok(());
        }
        let mut balance = self.balance(agent).cloned().unwrap_or(AgentMoneyBalance {
            agent,
            ..AgentMoneyBalance::default()
        });
        balance.public_specie = balance
            .public_specie
            .checked_add(amount)
            .ok_or(MoneyError::Overflow)?;
        let commodity_base = self
            .base
            .commodity_base
            .checked_add(amount)
            .ok_or(MoneyError::Overflow)?;
        self.set_balance(balance);
        self.base.commodity_base = commodity_base;
        Ok(())
    }

    pub fn credit_fiat(&mut self, agent: AgentId, amount: Gold) -> Result<(), MoneyError> {
        if amount == Gold::ZERO {
            self.ensure_balance(agent);
            return Ok(());
        }
        let mut balance = self.balance(agent).cloned().unwrap_or(AgentMoneyBalance {
            agent,
            ..AgentMoneyBalance::default()
        });
        balance.public_fiat = balance
            .public_fiat
            .checked_add(amount)
            .ok_or(MoneyError::Overflow)?;
        let fiat_base = self
            .base
            .fiat_base
            .checked_add(amount)
            .ok_or(MoneyError::Overflow)?;
        self.set_balance(balance);
        self.base.fiat_base = fiat_base;
        Ok(())
    }

    pub fn issue_demand_claim(
        &mut self,
        bank: BankId,
        agent: AgentId,
        amount: Gold,
        backed_by_reserves: Gold,
    ) -> Result<(), MoneyError> {
        if backed_by_reserves > amount {
            return Err(MoneyError::ReserveBackingExceedsClaim {
                amount,
                backed_by_reserves,
            });
        }
        if amount == Gold::ZERO {
            self.ensure_balance(agent);
            return Ok(());
        }
        let mut balance = self.balance(agent).cloned().unwrap_or(AgentMoneyBalance {
            agent,
            ..AgentMoneyBalance::default()
        });
        if balance.public_specie < backed_by_reserves {
            return Err(MoneyError::InsufficientFunds {
                agent,
                requested: backed_by_reserves,
                available: balance.public_specie,
            });
        }
        balance.public_specie = balance
            .public_specie
            .checked_sub(backed_by_reserves)
            .ok_or(MoneyError::Overflow)?;
        add_claim(&mut balance.demand_claims, bank, amount)?;
        let ledger_demand_claims = self
            .claims
            .demand_claims
            .checked_add(amount)
            .ok_or(MoneyError::Overflow)?;
        let bank_reserves = self
            .base
            .bank_reserves
            .checked_add(backed_by_reserves)
            .ok_or(MoneyError::Overflow)?;

        self.set_balance(balance);
        self.claims.demand_claims = ledger_demand_claims;
        self.base.bank_reserves = bank_reserves;
        self.refresh_fiduciary();
        Ok(())
    }

    pub fn transfer_spendable(
        &mut self,
        from: AgentId,
        to: AgentId,
        amount: Gold,
    ) -> Result<MoneyComposition, MoneyError> {
        let composition = self.debit_plan(from, amount)?;
        if from == to {
            return Ok(composition);
        }
        self.credited_balance(to, &composition)?;
        self.apply_debit(from, &composition)?;
        if let Err(err) = self.credit_composition(to, &composition) {
            let rollback = self.credit_composition(from, &composition);
            debug_assert!(rollback.is_ok());
            return Err(err);
        }
        Ok(composition)
    }

    pub fn debit_for_repayment(
        &mut self,
        from: AgentId,
        amount: Gold,
    ) -> Result<MoneyComposition, MoneyError> {
        let available = self.spendable_total(from);
        if available < amount {
            return Err(MoneyError::InsufficientFunds {
                agent: from,
                requested: amount,
                available,
            });
        }
        let composition = self.debit_plan(from, amount)?;
        self.apply_debit(from, &composition)?;
        Ok(composition)
    }

    fn apply_debit(
        &mut self,
        from: AgentId,
        composition: &MoneyComposition,
    ) -> Result<(), MoneyError> {
        let balance = self.balance_mut(from)?;
        balance.public_fiat = balance
            .public_fiat
            .checked_sub(composition.fiat)
            .ok_or(MoneyError::Overflow)?;
        for (bank, claim) in &composition.claims {
            remove_claim(&mut balance.demand_claims, from, *bank, *claim)?;
        }
        balance.public_specie = balance
            .public_specie
            .checked_sub(composition.specie)
            .ok_or(MoneyError::Overflow)?;
        Ok(())
    }

    pub fn snapshot(&self) -> MoneyStock {
        let public_specie = self.balances.iter().fold(Gold::ZERO, |total, balance| {
            total.saturating_add(balance.public_specie)
        });
        let public_fiat = self.balances.iter().fold(Gold::ZERO, |total, balance| {
            total.saturating_add(balance.public_fiat)
        });
        let demand_claims = self.balances.iter().fold(Gold::ZERO, |total, balance| {
            total.saturating_add(sum_claims(&balance.demand_claims))
        });
        MoneyStock {
            public_specie,
            public_fiat,
            demand_claims,
            bank_reserves: self
                .base
                .bank_reserves
                .saturating_add(self.base.bank_fiat_reserves),
            fiduciary: self.claims.fiduciary,
            time_deposits: self.claims.time_deposits,
        }
    }

    pub fn reconcile_agent_cache(&self, agents: &mut [Agent]) {
        for agent in agents {
            agent.gold = self.spendable_total(agent.id);
        }
    }

    pub fn mirror_public_specie_from_agents(&mut self, agents: &[Agent]) -> Result<(), MoneyError> {
        if !self.is_public_specie_only() {
            return Err(MoneyError::ReconciliationFailed);
        }
        let public_specie = sum_agent_gold(agents);
        if public_specie
            .saturating_add(self.base.bank_reserves)
            .saturating_add(self.base.issuer_gold_vault)
            != self.base.commodity_base
        {
            return Err(MoneyError::ReconciliationFailed);
        }
        self.balances = agents
            .iter()
            .map(|agent| AgentMoneyBalance {
                agent: agent.id,
                public_specie: agent.gold,
                public_fiat: Gold::ZERO,
                demand_claims: Vec::new(),
            })
            .collect();
        self.balances.sort_by_key(|balance| balance.agent);
        Ok(())
    }

    pub fn invariants_hold(&self, agents: &[Agent]) -> bool {
        let Some(stock) = self.checked_snapshot() else {
            return false;
        };
        let public_specie_reconciles = checked_sum3(
            stock.public_specie,
            self.base.bank_reserves,
            self.base.issuer_gold_vault,
        )
        .is_some_and(|total| total == self.base.commodity_base);
        let public_fiat_reconciles = checked_sum3(
            stock.public_fiat,
            self.base.bank_fiat_reserves,
            self.base.issuer_fiat_unissued,
        )
        .is_some_and(|total| total == self.base.fiat_base);
        let claims_reconcile = stock.demand_claims == self.claims.demand_claims;
        let Some(fiduciary) = self.checked_derived_fiduciary() else {
            return false;
        };
        let fiduciary_reconciles = self.claims.fiduciary == fiduciary
            && self.claims.fiduciary <= self.claims.demand_claims;
        let tms_reconciles =
            checked_sum3(stock.public_specie, stock.public_fiat, stock.demand_claims)
                .is_some_and(|total| total == stock.tms());
        let agent_caches_reconcile = agents.iter().all(|agent| {
            let spendable = self
                .balance(agent.id)
                .map(checked_spendable_total)
                .unwrap_or(Some(Gold::ZERO));
            spendable.is_some_and(|spendable| agent.gold == spendable)
        });

        public_specie_reconciles
            && public_fiat_reconciles
            && claims_reconcile
            && fiduciary_reconciles
            && tms_reconciles
            && agent_caches_reconcile
    }

    fn checked_snapshot(&self) -> Option<MoneyStock> {
        let public_specie = self
            .balances
            .iter()
            .map(|balance| balance.public_specie)
            .try_fold(Gold::ZERO, Gold::checked_add)?;
        let public_fiat = self
            .balances
            .iter()
            .map(|balance| balance.public_fiat)
            .try_fold(Gold::ZERO, Gold::checked_add)?;
        let demand_claims = self
            .balances
            .iter()
            .try_fold(Gold::ZERO, |total, balance| {
                total.checked_add(checked_sum_claims(&balance.demand_claims)?)
            })?;
        Some(MoneyStock {
            public_specie,
            public_fiat,
            demand_claims,
            bank_reserves: self
                .base
                .bank_reserves
                .checked_add(self.base.bank_fiat_reserves)?,
            fiduciary: self.claims.fiduciary,
            time_deposits: self.claims.time_deposits,
        })
    }

    fn credited_balance(
        &self,
        to: AgentId,
        composition: &MoneyComposition,
    ) -> Result<AgentMoneyBalance, MoneyError> {
        let mut balance = self.balance(to).cloned().unwrap_or(AgentMoneyBalance {
            agent: to,
            ..AgentMoneyBalance::default()
        });
        balance.public_fiat = balance
            .public_fiat
            .checked_add(composition.fiat)
            .ok_or(MoneyError::Overflow)?;
        for (bank, claim) in &composition.claims {
            add_claim(&mut balance.demand_claims, *bank, *claim)?;
        }
        balance.public_specie = balance
            .public_specie
            .checked_add(composition.specie)
            .ok_or(MoneyError::Overflow)?;
        Ok(balance)
    }

    fn credit_composition(
        &mut self,
        to: AgentId,
        composition: &MoneyComposition,
    ) -> Result<(), MoneyError> {
        let balance = self.credited_balance(to, composition)?;
        self.set_balance(balance);
        Ok(())
    }

    fn debit_plan(&self, agent: AgentId, amount: Gold) -> Result<MoneyComposition, MoneyError> {
        let balance = self
            .balance(agent)
            .ok_or(MoneyError::AgentNotFound(agent))?;
        let mut remaining = amount;
        let mut composition = MoneyComposition::default();

        let fiat = balance.public_fiat.min(remaining);
        composition.fiat = fiat;
        remaining = remaining.saturating_sub(fiat);

        for (bank, held) in &balance.demand_claims {
            if remaining == Gold::ZERO {
                break;
            }
            let claim = (*held).min(remaining);
            if claim > Gold::ZERO {
                composition.claims.push((*bank, claim));
                remaining = remaining.saturating_sub(claim);
            }
        }

        let specie = balance.public_specie.min(remaining);
        composition.specie = specie;
        remaining = remaining.saturating_sub(specie);
        if remaining == Gold::ZERO {
            Ok(composition)
        } else {
            Err(MoneyError::InsufficientFunds {
                agent,
                requested: amount,
                available: balance.spendable_total(),
            })
        }
    }

    fn balance(&self, agent: AgentId) -> Option<&AgentMoneyBalance> {
        self.balances
            .binary_search_by_key(&agent, |balance| balance.agent)
            .ok()
            .map(|index| &self.balances[index])
    }

    fn balance_mut(&mut self, agent: AgentId) -> Result<&mut AgentMoneyBalance, MoneyError> {
        let index = self.ensure_balance(agent);
        self.balances
            .get_mut(index)
            .ok_or(MoneyError::AgentNotFound(agent))
    }

    fn ensure_balance(&mut self, agent: AgentId) -> usize {
        match self
            .balances
            .binary_search_by_key(&agent, |balance| balance.agent)
        {
            Ok(index) => index,
            Err(index) => {
                self.balances.insert(
                    index,
                    AgentMoneyBalance {
                        agent,
                        ..AgentMoneyBalance::default()
                    },
                );
                index
            }
        }
    }

    fn set_balance(&mut self, balance: AgentMoneyBalance) {
        match self
            .balances
            .binary_search_by_key(&balance.agent, |entry| entry.agent)
        {
            Ok(index) => self.balances[index] = balance,
            Err(index) => self.balances.insert(index, balance),
        }
    }

    fn refresh_fiduciary(&mut self) {
        self.claims.fiduciary = self.derived_fiduciary();
    }

    fn is_public_specie_only(&self) -> bool {
        self.base.fiat_base == Gold::ZERO
            && self.base.issuer_fiat_unissued == Gold::ZERO
            && self.base.bank_fiat_reserves == Gold::ZERO
            && self.claims.demand_claims == Gold::ZERO
            && self.claims.fiduciary == Gold::ZERO
            && self.claims.time_deposits == Gold::ZERO
            && self.balances.iter().all(|balance| {
                balance.public_fiat == Gold::ZERO && balance.demand_claims.is_empty()
            })
    }

    fn derived_fiduciary(&self) -> Gold {
        let backing = self
            .base
            .bank_reserves
            .saturating_add(self.base.bank_fiat_reserves);
        self.claims.demand_claims.saturating_sub(backing)
    }

    fn checked_derived_fiduciary(&self) -> Option<Gold> {
        let backing = self
            .base
            .bank_reserves
            .checked_add(self.base.bank_fiat_reserves)?;
        Some(self.claims.demand_claims.saturating_sub(backing))
    }
}

fn add_claim(
    claims: &mut Vec<(BankId, Gold)>,
    bank: BankId,
    amount: Gold,
) -> Result<(), MoneyError> {
    if amount == Gold::ZERO {
        return Ok(());
    }
    match claims.binary_search_by_key(&bank, |(entry, _)| *entry) {
        Ok(index) => {
            claims[index].1 = claims[index]
                .1
                .checked_add(amount)
                .ok_or(MoneyError::Overflow)?;
        }
        Err(index) => claims.insert(index, (bank, amount)),
    }
    Ok(())
}

fn remove_claim(
    claims: &mut Vec<(BankId, Gold)>,
    agent: AgentId,
    bank: BankId,
    amount: Gold,
) -> Result<(), MoneyError> {
    if amount == Gold::ZERO {
        return Ok(());
    }
    let Ok(index) = claims.binary_search_by_key(&bank, |(entry, _)| *entry) else {
        return Err(MoneyError::InsufficientFunds {
            agent,
            requested: amount,
            available: Gold::ZERO,
        });
    };
    if claims[index].1 < amount {
        return Err(MoneyError::InsufficientFunds {
            agent,
            requested: amount,
            available: claims[index].1,
        });
    }
    claims[index].1 = claims[index].1.saturating_sub(amount);
    if claims[index].1 == Gold::ZERO {
        claims.remove(index);
    }
    Ok(())
}

fn sum_claims(claims: &[(BankId, Gold)]) -> Gold {
    claims.iter().fold(Gold::ZERO, |total, (_, amount)| {
        total.saturating_add(*amount)
    })
}

fn checked_sum_claims(claims: &[(BankId, Gold)]) -> Option<Gold> {
    claims
        .iter()
        .map(|(_, amount)| *amount)
        .try_fold(Gold::ZERO, Gold::checked_add)
}

fn checked_sum3(a: Gold, b: Gold, c: Gold) -> Option<Gold> {
    a.checked_add(b)?.checked_add(c)
}

fn checked_spendable_total(balance: &AgentMoneyBalance) -> Option<Gold> {
    balance
        .public_specie
        .checked_add(balance.public_fiat)?
        .checked_add(checked_sum_claims(&balance.demand_claims)?)
}

fn sum_agent_gold(agents: &[Agent]) -> Gold {
    agents
        .iter()
        .fold(Gold::ZERO, |total, agent| total.saturating_add(agent.gold))
}

#[cfg(test)]
mod tests {
    use super::{BankId, MoneyError, MoneyStock, MoneySystem};
    use crate::agent::{Agent, AgentId, Role};
    use crate::good::{Gold, Stock};

    fn agent(id: u32, gold: Gold) -> Agent {
        Agent {
            id: AgentId(id),
            scale: Vec::new(),
            stock: Stock::new(3),
            gold,
            labor_capacity: 0,
            hunger_deficit: 0,
            roles: vec![Role::Trader],
            expect: Vec::new(),
        }
    }

    #[test]
    fn money_transfer_preserves_composition() {
        let mut system = MoneySystem::from_agents(&[agent(1, Gold(5)), agent(2, Gold::ZERO)]);
        system.credit_fiat(AgentId(1), Gold(2)).unwrap();
        system
            .issue_demand_claim(BankId(1), AgentId(1), Gold(3), Gold::ZERO)
            .unwrap();

        let composition = system
            .transfer_spendable(AgentId(1), AgentId(2), Gold(9))
            .unwrap();

        assert_eq!(composition.fiat, Gold(2));
        assert_eq!(composition.claims, vec![(BankId(1), Gold(3))]);
        assert_eq!(composition.specie, Gold(4));
        let receiver = system
            .balances
            .iter()
            .find(|balance| balance.agent == AgentId(2))
            .unwrap();
        assert_eq!(receiver.public_fiat, Gold(2));
        assert_eq!(receiver.demand_claims, vec![(BankId(1), Gold(3))]);
        assert_eq!(receiver.public_specie, Gold(4));
    }

    #[test]
    fn demand_claim_transfer_preserves_bank_claim() {
        let mut system = MoneySystem::from_agents(&[agent(1, Gold::ZERO), agent(2, Gold::ZERO)]);
        system
            .issue_demand_claim(BankId(9), AgentId(1), Gold(3), Gold::ZERO)
            .unwrap();

        let composition = system
            .transfer_spendable(AgentId(1), AgentId(2), Gold(2))
            .unwrap();

        assert_eq!(composition.claims, vec![(BankId(9), Gold(2))]);
        let sender = system
            .balances
            .iter()
            .find(|balance| balance.agent == AgentId(1))
            .unwrap();
        let receiver = system
            .balances
            .iter()
            .find(|balance| balance.agent == AgentId(2))
            .unwrap();
        assert_eq!(sender.demand_claims, vec![(BankId(9), Gold(1))]);
        assert_eq!(receiver.demand_claims, vec![(BankId(9), Gold(2))]);
        assert_eq!(system.claims.demand_claims, Gold(3));
    }

    #[test]
    fn reserve_backed_demand_claim_moves_specie_to_reserves() {
        let mut agents = vec![agent(1, Gold(5))];
        let mut system = MoneySystem::from_agents(&agents);

        system
            .issue_demand_claim(BankId(1), AgentId(1), Gold(5), Gold(5))
            .unwrap();
        system.reconcile_agent_cache(&mut agents);

        let balance = system
            .balances
            .iter()
            .find(|balance| balance.agent == AgentId(1))
            .unwrap();
        assert_eq!(balance.public_specie, Gold::ZERO);
        assert_eq!(balance.demand_claims, vec![(BankId(1), Gold(5))]);
        assert_eq!(system.base.bank_reserves, Gold(5));
        assert_eq!(system.claims.demand_claims, Gold(5));
        assert_eq!(system.claims.fiduciary, Gold::ZERO);
        assert_eq!(agents[0].gold, Gold(5));
        assert!(system.invariants_hold(&agents));
    }

    #[test]
    fn failed_transfer_does_not_debit_sender() {
        let mut system = MoneySystem::from_agents(&[agent(1, Gold::ZERO), agent(2, Gold::ZERO)]);
        system.credit_fiat(AgentId(1), Gold(1)).unwrap();
        system
            .balances
            .iter_mut()
            .find(|balance| balance.agent == AgentId(2))
            .unwrap()
            .public_fiat = Gold(u64::MAX);
        let balances_before = system.balances.clone();

        assert_eq!(
            system.transfer_spendable(AgentId(1), AgentId(2), Gold(1)),
            Err(MoneyError::Overflow)
        );
        assert_eq!(system.balances, balances_before);
    }

    #[test]
    fn specie_conservation_reconciles() {
        let agents = [agent(1, Gold(7)), agent(2, Gold(4))];
        let mut system = MoneySystem::from_agents(&agents);

        system
            .transfer_spendable(AgentId(1), AgentId(2), Gold(3))
            .unwrap();
        let mut reconciled_agents = agents.to_vec();
        system.reconcile_agent_cache(&mut reconciled_agents);

        assert!(system.invariants_hold(&reconciled_agents));
        assert_eq!(system.snapshot().public_specie, Gold(11));
        assert_eq!(system.base.commodity_base, Gold(11));
    }

    #[test]
    fn tms_excludes_bank_reserves() {
        let stock = MoneyStock {
            public_specie: Gold(10),
            public_fiat: Gold(4),
            demand_claims: Gold(6),
            bank_reserves: Gold(99),
            fiduciary: Gold::ZERO,
            time_deposits: Gold::ZERO,
        };

        assert_eq!(stock.tms(), Gold(20));
    }

    #[test]
    fn time_deposits_excluded_from_tms() {
        let stock = MoneyStock {
            public_specie: Gold(3),
            public_fiat: Gold(2),
            demand_claims: Gold(1),
            bank_reserves: Gold::ZERO,
            fiduciary: Gold::ZERO,
            time_deposits: Gold(100),
        };

        assert_eq!(stock.tms(), Gold(6));
    }

    #[test]
    fn agent_gold_cache_matches_spendable_total() {
        let mut agents = vec![agent(1, Gold::ZERO)];
        let mut system = MoneySystem::from_agents(&agents);
        system.credit_specie(AgentId(1), Gold(5)).unwrap();
        system.credit_fiat(AgentId(1), Gold(2)).unwrap();
        system
            .issue_demand_claim(BankId(7), AgentId(1), Gold(3), Gold::ZERO)
            .unwrap();

        system.reconcile_agent_cache(&mut agents);

        assert_eq!(agents[0].gold, Gold(10));
        assert_eq!(agents[0].gold, system.spendable_total(AgentId(1)));
    }

    #[test]
    fn public_specie_mirror_refuses_to_clear_non_specie_state() {
        let agents = [agent(1, Gold(5))];
        let mut system = MoneySystem::from_agents(&agents);
        system.credit_fiat(AgentId(1), Gold(2)).unwrap();
        system
            .issue_demand_claim(BankId(3), AgentId(1), Gold(4), Gold::ZERO)
            .unwrap();

        assert_eq!(
            system.mirror_public_specie_from_agents(&agents),
            Err(MoneyError::ReconciliationFailed)
        );

        let stock = system.snapshot();
        assert_eq!(stock.public_fiat, Gold(2));
        assert_eq!(stock.demand_claims, Gold(4));
        assert_eq!(system.base.fiat_base, Gold(2));
        assert_eq!(system.claims.demand_claims, Gold(4));
    }
}
