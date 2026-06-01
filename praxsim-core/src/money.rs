//! Designated commodity money for M1.

use crate::good::GoodId;

pub trait MoneyRegime {
    fn money_good(&self) -> GoodId;

    fn is_money_good(&self, good: GoodId) -> bool {
        self.money_good() == good
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DesignatedMoney {
    pub good: GoodId,
}

impl MoneyRegime for DesignatedMoney {
    fn money_good(&self) -> GoodId {
        self.good
    }
}
