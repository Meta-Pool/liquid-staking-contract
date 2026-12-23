// Removing a pool shifts the index that in-flight callbacks use to find their pool.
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

fn setup() -> MetaPool {
    let mut mp = new_pool();
    mp.staking_pools.push(StakingPoolInfo::new("sp0.near".into(), 0));
    mp.staking_pools.push(StakingPoolInfo::new("sp1.near".into(), 10000));
    mp
}

#[test]
#[should_panic(expected = "Contract is busy")]
fn a_pool_cannot_be_removed_while_a_call_is_in_flight() {
    let mut mp = setup();
    mp.contract_busy = true;
    call_as("operator.near", NEAR);
    mp.remove_staking_pool(0);
}

#[test]
fn an_empty_pool_can_be_removed_when_idle() {
    let mut mp = setup();
    call_as("operator.near", NEAR);
    mp.remove_staking_pool(0);
    assert_eq!(mp.staking_pools.len(), 1);
}
