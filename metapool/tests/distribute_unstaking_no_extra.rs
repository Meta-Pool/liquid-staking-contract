// distribute_unstaking() is open to anyone. When no pool can be unstaked,
// internal_get_staking_pool_requiring_unstake() returns its default (sp_inx 0, extra 0), and that
// default used to be taken as "unstake everything from pool 0".
use metapool::*;
use near_sdk::json_types::ValidAccountId;
use near_sdk::test_utils::VMContextBuilder;
use near_sdk::{testing_env, MockedBlockchain};
use std::convert::TryFrom;

const NEAR: u128 = 1_000_000_000_000_000_000_000_000;

fn vid(s: &str) -> ValidAccountId {
    ValidAccountId::try_from(s).unwrap()
}

fn call_as(who: &str) {
    testing_env!(VMContextBuilder::new()
        .current_account_id(vid("meta-pool.near"))
        .predecessor_account_id(vid(who))
        .signer_account_id(vid(who))
        .epoch_height(100)
        .account_balance(1_000_000 * NEAR)
        .build());
}

/// pool 0 is waiting since epoch 98 and pool 1 holds exactly its weight or more
fn setup(pool0_staked: u128, pool0_unstaked: u128, pool1_staked: u128, orders: u128) -> MetaPool {
    call_as("owner.near");
    let mut mp = MetaPool::new(
        "owner.near".into(),
        "treasury.near".into(),
        "operator.near".into(),
        "meta-token.near".into(),
    );
    mp.staking_pools.push(StakingPoolInfo::new("sp0.near".into(), 5000));
    mp.staking_pools.push(StakingPoolInfo::new("sp1.near".into(), 5000));
    mp.staking_pools[0].staked = pool0_staked;
    mp.staking_pools[0].unstaked = pool0_unstaked;
    mp.staking_pools[0].unstk_req_epoch_height = 98;
    mp.staking_pools[1].staked = pool1_staked;
    mp.total_actually_staked = pool0_staked + pool1_staked;
    mp.total_for_staking = 1_000 * NEAR;
    mp.epoch_unstake_orders = orders;
    mp
}

#[test]
fn a_waiting_pool_0_is_not_unstaked_again() {
    let mut mp = setup(600 * NEAR, 300 * NEAR, 500 * NEAR, 100 * NEAR);
    call_as("anyone.near");
    assert!(!mp.distribute_unstaking());
    assert!(!mp.contract_busy);
    assert!(!mp.staking_pools[0].busy_lock);
    assert_eq!(mp.epoch_unstake_orders, 100 * NEAR);
}

#[test]
fn an_empty_pool_0_does_not_make_it_panic() {
    let mut mp = setup(0, 0, 500 * NEAR, 100 * NEAR);
    call_as("anyone.near");
    assert!(!mp.distribute_unstaking());
    assert_eq!(mp.epoch_unstake_orders, 100 * NEAR);
}

#[test]
fn a_pool_with_extra_is_still_unstaked() {
    let mut mp = setup(500 * NEAR, 300 * NEAR, 600 * NEAR, 100 * NEAR);
    call_as("anyone.near");
    mp.distribute_unstaking();
    assert!(mp.staking_pools[1].busy_lock);
    assert!(!mp.staking_pools[0].busy_lock);
    assert_eq!(mp.epoch_unstake_orders, 0);
}

#[test]
fn a_dust_order_can_only_be_distributed_by_the_operator() {
    let mut mp = setup(500 * NEAR, 0, 600 * NEAR, NEAR / 100);
    call_as("anyone.near");
    assert!(!mp.distribute_unstaking());
    assert!(!mp.staking_pools[1].busy_lock);
    call_as("operator.near");
    mp.distribute_unstaking();
    assert!(mp.staking_pools[1].busy_lock);
}
