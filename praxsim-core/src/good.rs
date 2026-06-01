//! Goods, horizons, and the `Stock` container.

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct GoodId(pub u16);

pub const FOOD: GoodId = GoodId(1);
pub const WOOD: GoodId = GoodId(2);
pub const NET: GoodId = GoodId(3);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Horizon {
    Now,
    Next,
    Later(u8),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stock {
    quantities: Vec<u32>,
}

impl Stock {
    pub fn new(max_good_id: u16) -> Self {
        Self {
            quantities: vec![0; usize::from(max_good_id) + 1],
        }
    }

    pub fn get(&self, good: GoodId) -> u32 {
        self.quantities
            .get(usize::from(good.0))
            .copied()
            .unwrap_or(0)
    }

    pub fn add(&mut self, good: GoodId, qty: u32) {
        let index = usize::from(good.0);
        if index >= self.quantities.len() {
            self.quantities.resize(index + 1, 0);
        }
        self.quantities[index] = self.quantities[index].saturating_add(qty);
    }

    pub fn remove(&mut self, good: GoodId, qty: u32) -> bool {
        if qty == 0 {
            return true;
        }

        let index = usize::from(good.0);
        let Some(quantity) = self.quantities.get_mut(index) else {
            return false;
        };
        if *quantity < qty {
            return false;
        }
        *quantity -= qty;
        true
    }

    pub fn can_remove(&self, good: GoodId, qty: u32) -> bool {
        self.get(good) >= qty
    }
}

#[cfg(test)]
mod tests {
    use super::{Stock, FOOD};

    #[test]
    fn stock_remove_is_atomic() {
        let mut stock = Stock::new(3);
        stock.add(FOOD, 1);

        assert!(!stock.remove(FOOD, 2));
        assert_eq!(stock.get(FOOD), 1);

        assert!(stock.remove(FOOD, 1));
        assert_eq!(stock.get(FOOD), 0);
    }

    #[test]
    fn removing_zero_from_unknown_good_is_noop() {
        let mut stock = Stock::new(3);

        assert!(stock.remove(super::GoodId(99), 0));
        assert_eq!(stock.get(FOOD), 0);
    }
}
