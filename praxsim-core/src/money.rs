//! Designated commodity money and monetary-regime markers.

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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Regime {
    #[default]
    SoundGold,
    FractionalConvertible,
    SuspendedConvertibility,
    Fiat,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReserveRatioBps(pub u16);

impl ReserveRatioBps {
    pub const FULL: Self = Self(10_000);
}
