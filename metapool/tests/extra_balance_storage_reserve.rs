// transfer_extra_balance_accumulated() is open to anyone and sends the extra balance to the
// operator. Storage deposits and funds just retrieved from a pool are not extra balance.
use metapool::*;
use near_sdk::json_types::ValidAccountId;
use near_sdk::test_utils::VMContextBuilder;
use near_sdk::{testing_env, MockedBlockchain};
use std::convert::TryFrom;

const NEAR: u128 = 1_000_000_000_000_000_000_000_000;

fn vid(s: &str) -> ValidAccountId {
    ValidAccountId::try_from(s).unwrap()
}

fn call_as(who: &str, balance: u128) {
    testing_env!(VMContextBuilder::new()
        .current_account_id(vid("meta-pool.near"))
        .predecessor_account_id(vid(who))
        .signer_account_id(vid(who))
        .epoch_height(100)
        .account_balance(balance)
        .build());
}

fn new_pool() -> MetaPool {
    call_as("owner.near", 1_000_000 * NEAR);
    MetaPool::new(
        "owner.near".into(),
        "treasury.near".into(),
        "operator.near".into(),
        "meta-token.near".into(),
    )
}

const STORAGE_DEPOSIT: u128 = NEAR / 100_000 * 125;

fn setup(accounts: u32) -> MetaPool {
    let mut mp = new_pool();
    for i in 0..accounts {
        mp.accounts.insert(&format!("user{}.near", i), &Account::default());
    }
    mp.contract_account_balance = 1_000 * NEAR;
    mp
}

fn call_with(balance: u128, storage_usage: u64) {
    testing_env!(VMContextBuilder::new()
        .current_account_id(vid("meta-pool.near"))
        .predecessor_account_id(vid("anyone.near"))
        .signer_account_id(vid("anyone.near"))
        .account_balance(balance)
        .storage_usage(storage_usage)
        .build());
}

#[test]
fn storage_deposits_are_not_extra_balance() {
    let mut mp = setup(100);
    call_with(1_000 * NEAR + 100 * STORAGE_DEPOSIT, 100);
    assert_eq!(mp.extra_balance_accumulated().0, 0);
    assert_eq!(mp.transfer_extra_balance_accumulated().0, 0);
}

#[test]
fn the_real_storage_cost_is_not_extra_balance() {
    let mp = setup(1);
    // 500 KB of storage costs 5 NEAR
    call_with(1_000 * NEAR + 5 * NEAR, 500_000);
    assert_eq!(mp.extra_balance_accumulated().0, 0);
}

#[test]
fn a_real_surplus_is_still_sent() {
    let mut mp = setup(1);
    call_with(1_000 * NEAR + 5 * NEAR + 3 * NEAR, 500_000);
    assert_eq!(mp.transfer_extra_balance_accumulated().0, 3 * NEAR);
}

#[test]
#[should_panic(expected = "Contract is busy")]
fn funds_in_transit_from_a_pool_cannot_be_swept() {
    let mut mp = setup(1);
    mp.contract_busy = true; // retrieve_funds_from_a_pool is in flight
    call_with(1_000 * NEAR + 50_000 * NEAR, 100);
    mp.transfer_extra_balance_accumulated();
}
