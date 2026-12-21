// ft_transfer_call deducts the sender's stake_shares synchronously, then (in a later, separate
// receipt) calls the receiver's ft_on_transfer, then (in a further receipt) ft_resolve_transfer
// refunds whatever the receiver reports as "unused" back to the sender. Between the first and
// last of these receipts, the sender can submit an entirely separate transaction. If the
// transfer took their balance to zero, storage_unregister's can_be_closed() check now passes,
// so the sender can unregister (and get their storage deposit refunded) while the transfer is
// still in flight. When ft_resolve_transfer later runs, unwrap_or_default() on a sender who no
// longer has an account would silently re-create one and credit it with the refund -- a fresh
// registered account with real token balance that never had its storage cost collected.
use metapool::account::Account;
use metapool::*;
use near_sdk::json_types::{ValidAccountId, U128};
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
        .account_balance(1_000_000 * NEAR)
        .build());
    MetaPool::new(
        "owner.near".into(),
        "treasury.near".into(),
        "operator.near".into(),
        "meta-token.near".into(),
    )
}

fn give_stake_shares(mp: &mut MetaPool, account_id: &str, shares: u128) {
    let mut acc = Account::default();
    acc.stake_shares = shares;
    mp.accounts.insert(&account_id.to_string(), &acc);
    // keep the pool's totals consistent so amount_from_stake_shares stays 1:1-ish
    mp.total_for_staking += shares;
    mp.total_actually_staked += shares;
    mp.total_stake_shares += shares;
}

#[test]
fn sender_who_unregistered_mid_flight_is_not_silently_re_registered_with_the_refund() {
    let mut mp = setup();

    // receiver already holds the full transferred amount (as if ft_transfer_call just ran)
    give_stake_shares(&mut mp, "receiver.near", 100 * NEAR);

    // the sender's own account was already removed by storage_unregister() in a separate,
    // interleaved transaction submitted after ft_transfer_call zeroed their balance but
    // before this callback executes
    assert!(mp.accounts.get(&"sender.near".to_string()).is_none());

    // ft_on_transfer reported the full amount as unused -> a full refund would be attempted
    testing_env_with_promise_results(
        VMContextBuilder::new()
            .current_account_id(vid("meta-pool.near"))
            .predecessor_account_id(vid("meta-pool.near"))
            .account_balance(1_000_000 * NEAR)
            .build(),
        PromiseResult::Successful(near_sdk::serde_json::to_vec(&U128(100 * NEAR)).unwrap()),
    );

    let (used_amount, burned_amount) = mp.int_ft_resolve_transfer(
        &"sender.near".to_string(),
        vid("receiver.near"),
        U128(100 * NEAR),
    );

    // the sender must still not exist -- no free re-registration
    assert!(
        mp.accounts.get(&"sender.near".to_string()).is_none(),
        "the unregistered sender must not be silently re-created by the refund path"
    );
    // the tokens stay with the receiver (who did actually receive them in this transfer)
    // rather than being refunded to a reconstructed, storage-unpaid sender account
    assert_eq!(
        mp.accounts.get(&"receiver.near".to_string()).unwrap().stake_shares,
        100 * NEAR,
        "receiver keeps the tokens since the intended refund target no longer exists"
    );
    assert_eq!(used_amount, 100 * NEAR);
    assert_eq!(burned_amount, 0);
}

#[test]
fn sender_who_is_still_registered_gets_the_normal_refund() {
    let mut mp = setup();

    give_stake_shares(&mut mp, "receiver.near", 100 * NEAR);
    give_stake_shares(&mut mp, "sender.near", 0); // still registered, balance already spent

    testing_env_with_promise_results(
        VMContextBuilder::new()
            .current_account_id(vid("meta-pool.near"))
            .predecessor_account_id(vid("meta-pool.near"))
            .account_balance(1_000_000 * NEAR)
            .build(),
        PromiseResult::Successful(near_sdk::serde_json::to_vec(&U128(100 * NEAR)).unwrap()),
    );

    let (used_amount, _burned_amount) = mp.int_ft_resolve_transfer(
        &"sender.near".to_string(),
        vid("receiver.near"),
        U128(100 * NEAR),
    );

    assert_eq!(
        mp.accounts.get(&"sender.near".to_string()).unwrap().stake_shares,
        100 * NEAR,
        "a still-registered sender gets the normal refund"
    );
    assert_eq!(
        mp.accounts.get(&"receiver.near".to_string()).unwrap().stake_shares,
        0
    );
    assert_eq!(used_amount, 0);
}
