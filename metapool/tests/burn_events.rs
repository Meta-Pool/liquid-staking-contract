// unstake_all() burned stNEAR without the NEP-141 ft_burn event that unstake() emits.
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

fn burn_events() -> usize {
    near_sdk::test_utils::get_logs()
        .iter()
        .filter(|l| l.starts_with("EVENT_JSON:") && l.contains("ft_burn"))
        .count()
}

fn setup() -> MetaPool {
    let mut mp = new_pool();
    let mut acc = Account::default();
    acc.stake_shares = 100 * NEAR;
    mp.accounts.insert(&"alice.near".to_string(), &acc);
    mp.total_stake_shares = 100 * NEAR;
    mp.total_for_staking = 100 * NEAR;
    call_as("alice.near", 1_000 * NEAR);
    mp
}

#[test]
fn unstake_all_emits_one_burn() {
    let mut mp = setup();
    mp.unstake_all();
    assert_eq!(burn_events(), 1);
}

#[test]
fn unstake_still_emits_one_burn() {
    let mut mp = setup();
    mp.unstake((10 * NEAR).into());
    assert_eq!(burn_events(), 1);
}
