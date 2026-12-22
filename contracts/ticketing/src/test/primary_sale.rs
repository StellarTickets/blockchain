//! `PrimarySale` event on `purchase_primary` (issue #118).
//!
//! A primary sale mints a ticket and moves money, so indexers need the buyer
//! and the price paid. These tests compare the exact XDR event the contract
//! publishes.

use super::*;
use soroban_sdk::testutils::Events as _;
use soroban_sdk::Event as _;

#[test]
fn purchase_primary_publishes_primary_sale_with_buyer_and_price() {
    let (env, client, _token, token_asset, _admin, organizer) = setup();
    make_event(&env, &client, &organizer, 1);
    let buyer = Address::generate(&env);
    token_asset.mint(&buyer, &10_000i128);
    client.set_tier_price(&organizer, &1, &String::from_str(&env, "GA"), &2_000i128);

    let ticket_id = client.purchase_primary(
        &buyer,
        &1,
        &String::from_str(&env, "GA"),
        &String::from_str(&env, "1"), &i128::MAX,
    );

    let expected = PrimarySale {
        ticket_id,
        buyer: buyer.clone(),
        price: 2_000,
    }
    .to_xdr(&env, &client.address);
    let published = env
        .events()
        .all()
        .events()
        .iter()
        .filter(|event| **event == expected)
        .count();
    assert_eq!(published, 1);
}

#[test]
fn rejected_purchase_publishes_no_primary_sale() {
    let (env, client, _token, token_asset, _admin, organizer) = setup();
    make_event(&env, &client, &organizer, 1);
    let buyer = Address::generate(&env);
    token_asset.mint(&buyer, &10_000i128);

    // No tier price is set, so the purchase is rejected before any mint.
    let result = client.try_purchase_primary(
        &buyer,
        &1,
        &String::from_str(&env, "GA"),
        &String::from_str(&env, "1"),
        &i128::MAX,
    );
    assert_eq!(result, Err(Ok(Error::TierPriceNotSet)));

    // A failed invocation publishes no events (events().all() reflects the
    // latest invocation only).
    assert_eq!(env.events().all().events().len(), 0);
}

#[test]
fn purchase_primary_with_zero_price_publishes_primary_sale() {
    let (env, client, _token, _token_asset, _admin, organizer) = setup();
    make_event(&env, &client, &organizer, 1);
    let buyer = Address::generate(&env);
    
    // Set tier price to zero (free ticket).
    client.set_tier_price(&organizer, &1, &String::from_str(&env, "GA"), &0i128);

    let ticket_id = client.purchase_primary(
        &buyer,
        &1,
        &String::from_str(&env, "GA"),
        &String::from_str(&env, "1"),
        &i128::MAX,
    );

    // Verify the PrimarySale event is published with zero price.
    let expected = PrimarySale {
        ticket_id,
        buyer: buyer.clone(),
        price: 0,
    }
    .to_xdr(&env, &client.address);
    let published = env
        .events()
        .all()
        .events()
        .iter()
        .filter(|event| **event == expected)
        .count();
    assert_eq!(published, 1);
}

#[test]
fn purchase_primary_with_zero_price_skips_token_transfers() {
    let (env, client, token, token_asset, _admin, organizer) = setup();
    make_event(&env, &client, &organizer, 1);
    let buyer = Address::generate(&env);
    
    // Set tier price to zero (free ticket).
    client.set_tier_price(&organizer, &1, &String::from_str(&env, "GA"), &0i128);

    // Record initial balances.
    let buyer_balance_before = token.balance(&buyer);
    let organizer_balance_before = token.balance(&organizer);
    let contract_balance_before = token.balance(&client.address);

    client.purchase_primary(
        &buyer,
        &1,
        &String::from_str(&env, "GA"),
        &String::from_str(&env, "1"),
        &i128::MAX,
    );

    // Verify no token transfers occurred.
    assert_eq!(token.balance(&buyer), buyer_balance_before);
    assert_eq!(token.balance(&organizer), organizer_balance_before);
    assert_eq!(token.balance(&client.address), contract_balance_before);
}
