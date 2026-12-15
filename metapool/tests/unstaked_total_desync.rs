// A positive sync_unstaked_balance used to raise a pool's booked `unstaked` without raising the
// contract-wide `total_unstaked_and_waiting`, which must equal the sum of all pools' `unstaked`.
// Once desynchronized this way, restaking that pool's full booked `unstaked` (the no-deposit
// branch of on_staking_pool_stake_maybe_deposit) subtracted the same amount from the smaller
// total, which panicked ("attempt to subtract with overflow") because overflow-checks = true.
// That panic rolled back the busy-lock clear the comment says this callback must never skip,
// wedging contract_busy = true until the operator manually unlocked it.
use metapool::*;
use near_sdk::json_types::ValidAccountId;
use near_sdk::test_utils::{testing_env_with_promise_results, VMContextBuilder};
use near_sdk::{testing_env, MockedBlockchain, PromiseResult};
use std::convert::TryFrom;

const NEAR: u128 = 1_000_000_000_000_000_000_000_000;

fn vid(s: &str) -> ValidAccountId {
    ValidAccountId::try_from(s).unwrap()
}

fn setup() -> MetaPool {
    testing_env!(VMContextBuilder::new()
        .current_account_id(vid("meta-pool.near"))
        .predecessor_account_id(vid("meta-pool.near"))
        .signer_account_id(vid("meta-pool.near"))
        .epoch_height(100)
        .account_balance(1_000_000 * NEAR)
        .build());
    MetaPool::new(
        "owner.near".into(),
        "treasury.near".into(),
        "operator.near".into(),
        "meta-token.near".into(),
    )
}

fn success_env() {
    testing_env_with_promise_results(
        VMContextBuilder::new()
            .current_account_id(vid("meta-pool.near"))
            .predecessor_account_id(vid("meta-pool.near"))
            .epoch_height(100)
            .account_balance(1_000_000 * NEAR)
            .build(),
        PromiseResult::Successful(vec![]),
    );
}

#[test]
fn sync_mirrors_a_positive_difference_into_the_contract_total() {
    let mut mp = setup();
    mp.staking_pools.push(StakingPoolInfo::new("sp0.near".into(), 10000));
    mp.staking_pools[0].unstaked = 100 * NEAR;
    mp.staking_pools[0].staked = 1_000 * NEAR;
    mp.total_unstaked_and_waiting = 100 * NEAR;

    // the core pool reports a few yocto more than booked (rounding kept on its side)
    mp.on_get_sp_unstaked_balance(0, (100 * NEAR + 7).into());

    assert_eq!(mp.staking_pools[0].unstaked, 100 * NEAR + 7);
    assert_eq!(
        mp.total_unstaked_and_waiting,
        100 * NEAR + 7,
        "the contract-wide total must grow by the same difference, or it no longer equals \
         the sum of every pool's booked `unstaked`"
    );
}

#[test]
fn restaking_a_pool_whose_unstaked_the_sync_raised_does_not_panic_or_leave_the_contract_busy() {
    let mut mp = setup();
    mp.staking_pools.push(StakingPoolInfo::new("sp0.near".into(), 10000));
    mp.staking_pools[0].unstaked = 100 * NEAR;
    mp.total_unstaked_and_waiting = 100 * NEAR;

    // desync the old way this bug could still arise (e.g. state carried over from before this
    // fix, or any other drift): one pool's booked unstaked ends up above the contract total.
    mp.staking_pools[0].unstaked = 100 * NEAR + 7;
    // total_unstaked_and_waiting intentionally left at 100 * NEAR, 7 yocto short.

    mp.contract_busy = true;
    mp.staking_pools[0].busy_lock = true;
    success_env();
    // restake the whole booked unstaked (the no-deposit branch): amount > total_unstaked_and_waiting
    let ok = mp.on_staking_pool_stake_maybe_deposit(0, 100 * NEAR + 7, false);

    assert!(ok, "the callback itself must report success");
    assert!(!mp.contract_busy, "a busy-lock-clearing callback must never leave the lock set");
    assert!(!mp.staking_pools[0].busy_lock);
    assert_eq!(mp.total_unstaked_and_waiting, 0, "saturates instead of underflowing");
}
