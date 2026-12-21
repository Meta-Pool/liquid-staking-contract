// distribute_rewards(sp_inx) is deliberately permissionless (its operator-or-owner check is
// commented out). Its old early-return guard was `if sp.staked == 0 && sp.unstaked <=
// YOCTO_DUST { return; }` -- an AND, so a registered pool where we have fully unstaked
// (sp.staked == 0) but still carry a pending sp.unstaked balance above YOCTO_DUST falls
// through it. Past the guard, the function sets contract_busy and the pool's own busy_lock to
// true *before* querying the external pool's get_account_total_balance() -- a view that
// panics if that external pool's own total_stake_shares has reached zero, which is exactly
// the state an external pool can be in once our stake there has gone to zero, if we were its
// last or only depositor. Because the callback uses an old-style #[callback] argument, that
// panic happens while decoding the argument, before the callback body (which clears both busy
// flags) ever runs -- leaving the whole contract stuck "busy" for every user, and repeatably
// so, since anyone can call distribute_rewards on the same pool index again right after the
// operator manually clears the locks.
use metapool::*;
use near_sdk::json_types::ValidAccountId;
use near_sdk::test_utils::VMContextBuilder;
use near_sdk::{testing_env, MockedBlockchain};
use std::convert::TryFrom;

const NEAR: u128 = 1_000_000_000_000_000_000_000_000;

fn vid(s: &str) -> ValidAccountId {
    ValidAccountId::try_from(s).unwrap()
}

fn setup() -> MetaPool {
    testing_env!(VMContextBuilder::new()
        .current_account_id(vid("meta-pool.near"))
        .predecessor_account_id(vid("someone-else.near")) // not operator or owner: permissionless call
        .account_balance(1_000_000 * NEAR)
        .epoch_height(10)
        .build());
    let mut mp = MetaPool::new(
        "owner.near".into(),
        "treasury.near".into(),
        "operator.near".into(),
        "meta-token.near".into(),
    );
    let mut sp = StakingPoolInfo::default();
    sp.account_id = "latam-pool.pool.near".to_string();
    sp.staked = 0; // we've fully unstaked from this pool...
    sp.unstaked = 1000 * NEAR; // ...but still carry a pending unstaked balance well above YOCTO_DUST
    sp.last_asked_rewards_epoch_height = 1; // different from the current epoch (10), so that guard doesn't short-circuit first
    mp.staking_pools.push(sp);
    mp
}

#[test]
fn an_unprivileged_caller_cannot_commit_the_busy_locks_for_a_fully_unstaked_pool() {
    let mut mp = setup();

    mp.distribute_rewards(0);

    // with the fix, the function returns before ever committing the busy locks or making the
    // risky cross-contract call to the external pool
    assert!(
        !mp.contract_busy,
        "a fully-unstaked pool (sp.staked == 0) must not commit the global busy lock, \
         regardless of any leftover sp.unstaked balance"
    );
    assert!(
        !mp.staking_pools[0].busy_lock,
        "a fully-unstaked pool must not commit its own busy_lock either"
    );
}

#[test]
fn a_pool_that_still_has_real_stake_is_unaffected() {
    let mut mp = setup();
    mp.staking_pools[0].staked = 500 * NEAR; // still genuinely staked here

    mp.distribute_rewards(0);

    // the normal path still runs and commits the busy locks while the cross-contract call is
    // in flight -- the fix only closes the zero-stake case, it does not disable the feature
    assert!(mp.contract_busy, "a pool with real stake should still be queryable as before");
    assert!(mp.staking_pools[0].busy_lock);
}
