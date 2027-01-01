// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

/// Whole kolikko belonging to the player on this island.
#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
#[serde(transparent)]
pub struct Wallet(u64);

impl Wallet {
    pub fn balance(&self) -> u64 {
        self.0
    }

    pub fn can_afford(&self, price: u64) -> bool {
        self.0 >= price
    }

    #[must_use]
    pub fn credit(&mut self, amount: u64) -> bool {
        let Some(total) = self.0.checked_add(amount) else { return false };
        self.0 = total;
        true
    }

    #[must_use]
    pub fn try_spend(&mut self, price: u64) -> bool {
        let Some(left) = self.0.checked_sub(price) else { return false };
        self.0 = left;
        true
    }
}

#[test]
fn kolikko_transactions_are_all_or_nothing() {
    let mut wallet = Wallet::default();
    assert!(wallet.credit(7));
    assert!(!wallet.credit(u64::MAX));
    assert!(!wallet.can_afford(8));
    assert!(!wallet.try_spend(8));
    assert_eq!(wallet.balance(), 7);
    assert!(wallet.can_afford(7));
    assert!(wallet.try_spend(7));
    assert_eq!(wallet.balance(), 0);
}
