// set_contract_params() is callable by the operator alone (assert_operator_or_owner), unlike
// operator_rewards_fee_basis_points which is deliberately routed through the owner-only,
// 10%-capped set_reward_fee instead. operator_swap_cut_basis_points and
// treasury_swap_cut_basis_points were not given the same treatment: nothing stopped the
// operator from setting either to an arbitrarily large basis-points value, up to grabbing (or,
// combined with the fixed developers cut, exceeding) the entire liquid_unstake swap fee --
// starving the NSLP/treasury/developers of their intended share, or reverting every
// liquid_unstake call outright once the cuts sum past the fee itself.
use metapool::*;
use near_sdk::json_types::{ValidAccountId, U128};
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
        .predecessor_account_id(vid("operator.near"))
        .signer_account_id(vid("operator.near"))
        .account_balance(1_000_000 * NEAR)
        .build());
    MetaPool::new(
        "owner.near".into(),
        "treasury.near".into(),
        "operator.near".into(),
        "meta-token.near".into(),
    )
}

fn base_params(mp: &MetaPool) -> ContractParamsJSON {
    ContractParamsJSON {
        nslp_liquidity_target: U128(mp.nslp_liquidity_target),
        nslp_max_discount_basis_points: mp.nslp_max_discount_basis_points,
        nslp_min_discount_basis_points: mp.nslp_min_discount_basis_points,
        staker_meta_mult_pct: mp.staker_meta_mult_pct,
        stnear_sell_meta_mult_pct: mp.stnear_sell_meta_mult_pct,
        lp_provider_meta_mult_pct: mp.lp_provider_meta_mult_pct,
        operator_rewards_fee_basis_points: mp.operator_rewards_fee_basis_points,
        operator_swap_cut_basis_points: mp.operator_swap_cut_basis_points,
        treasury_swap_cut_basis_points: mp.treasury_swap_cut_basis_points,
        min_deposit_amount: U128(mp.min_deposit_amount),
        min_stake_unstake_amount_movement: U128(0),
        unstake_for_rebalance_cap_bp: mp.unstake_for_rebalance_cap_bp,
    }
}

#[test]
#[should_panic(expected = "operator_swap_cut_basis_points must be <= 10%")]
fn operator_cannot_set_its_own_swap_cut_above_10_percent() {
    let mut mp = setup();
    let mut params = base_params(&mp);
    params.operator_swap_cut_basis_points = 1001;
    mp.set_contract_params(params);
}

#[test]
#[should_panic(expected = "treasury_swap_cut_basis_points must be <= 50%")]
fn operator_cannot_set_treasury_swap_cut_above_50_percent() {
    let mut mp = setup();
    let mut params = base_params(&mp);
    params.treasury_swap_cut_basis_points = 5001;
    mp.set_contract_params(params);
}

#[test]
fn the_individual_caps_already_keep_the_three_cuts_well_under_100_percent() {
    // defense-in-depth: with operator capped at 10% and treasury at 50%, the sum with the
    // fixed 2% developers cut can reach at most 62% -- the total-swap-cut assert in
    // set_contract_params is unreachable today given these caps, but stays in place in case
    // either individual cap is ever raised independently.
    let mut mp = setup();
    let mut params = base_params(&mp);
    params.operator_swap_cut_basis_points = 1000; // 10%, the max allowed
    params.treasury_swap_cut_basis_points = 5000; // 50%, the max allowed
    mp.set_contract_params(params);
    assert_eq!(mp.operator_swap_cut_basis_points, 1000);
    assert_eq!(mp.treasury_swap_cut_basis_points, 5000);
}

#[test]
fn a_reasonable_swap_cut_change_within_caps_still_works() {
    let mut mp = setup();
    let mut params = base_params(&mp);
    params.operator_swap_cut_basis_points = 500; // 5%
    params.treasury_swap_cut_basis_points = 3000; // 30%
    mp.set_contract_params(params);
    assert_eq!(mp.operator_swap_cut_basis_points, 500);
    assert_eq!(mp.treasury_swap_cut_basis_points, 3000);
}

#[test]
#[should_panic(expected = "nslp_max_discount_basis_points must be <= 10%")]
fn operator_cannot_set_the_swap_fee_above_10_percent() {
    let mut mp = setup();
    let mut params = base_params(&mp);
    params.nslp_max_discount_basis_points = 9_999;
    mp.set_contract_params(params);
}

#[test]
#[should_panic(expected = "nslp_min_discount_basis_points must be > 0")]
fn the_minimum_swap_fee_cannot_be_zero() {
    let mut mp = setup();
    let mut params = base_params(&mp);
    params.nslp_min_discount_basis_points = 0;
    mp.set_contract_params(params);
}
