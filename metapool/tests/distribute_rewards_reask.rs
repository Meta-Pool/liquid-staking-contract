// distribute_rewards() called before a pool is pinged books zero rewards and marks the pool as
// asked for the epoch. The operator must be able to ask again after the ping.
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
    mp.staking_pools.push(StakingPoolInfo::new("sp0.near".into(), 10000));
    mp.staking_pools[0].staked = 1_000 * NEAR;
    // someone already asked in this epoch
    mp.staking_pools[0].last_asked_rewards_epoch_height = 100;
    mp
}

#[test]
fn the_operator_can_ask_again_in_the_same_epoch() {
    let mut mp = setup();
    call_as("operator.near", 1_000_000 * NEAR);
    mp.distribute_rewards(0);
    assert!(mp.staking_pools[0].busy_lock);
}

#[test]
fn anyone_else_is_still_limited_to_once_per_epoch() {
    let mut mp = setup();
    call_as("anyone.near", 1_000_000 * NEAR);
    mp.distribute_rewards(0);
    assert!(!mp.staking_pools[0].busy_lock);
    assert!(!mp.contract_busy);
}
