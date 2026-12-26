//! Escrow on primary sales, together with a per-event payment token
//! (issue #331).
//!
//! Escrow and per-event payment tokens are covered on their own elsewhere,
//! but they also have to work together. When an event names its own payment
//! token and opts into escrow, the escrow balance must be held in the event's
//! own token — not in the contract-wide one — so the buyer, the admin and the
//! organizer all settle in the token the event accepts.

use super::*;

/// Registers a second token contract, returning its address and clients.
///
/// The contract-wide token is the one the contract was initialized with, so a
/// per-event token has to be a different contract for the two balances to be
/// observable separately.
fn register_event_token(env: &Env) -> (Address, TokenClient<'_>, StellarAssetClient<'_>) {
    let token_admin = Address::generate(env);
    let token_contract = env.register_stellar_asset_contract_v2(token_admin);
    let token = TokenClient::new(env, &token_contract.address());
    let token_asset = StellarAssetClient::new(env, &token_contract.address());
    (token_contract.address(), token, token_asset)
}

/// A primary sale on an event that uses both escrow and a per-event payment
/// token must leave the escrow in the event's own token.
///
/// The balance assertion is the point of the test: the contract holds exactly
/// the sale proceeds in the event token, and the contract-wide token is not
/// touched at all.
#[test]
fn purchase_primary_holds_escrow_in_the_per_event_payment_token() {
    let (env, client, token, _token_asset, _admin, organizer) = setup();
    make_event(&env, &client, &organizer, 1);

    let (event_token_address, event_token, event_token_asset) = register_event_token(&env);
    client.set_event_payment_token(&organizer, &1, &Some(event_token_address.clone()));
    client.enable_escrow(&organizer, &1, &500u32);
    assert_eq!(client.event_payment_token(&1), event_token_address);

    let price = 2_000i128;
    client.set_tier_price(&organizer, &1, &String::from_str(&env, "GA"), &price);

    let buyer = Address::generate(&env);
    event_token_asset.mint(&buyer, &10_000i128);

    client.purchase_primary(
        &buyer,
        &1,
        &String::from_str(&env, "GA"),
        &String::from_str(&env, "1"), &i128::MAX,
    );

    // The escrow is held in the event's own token: the contract holds exactly
    // the sale proceeds there.
    assert_eq!(event_token.balance(&client.address), price);
    assert_eq!(client.get_event(&1).escrow_balance, price);

    // The contract-wide token is not involved in the sale at all.
    assert_eq!(token.balance(&client.address), 0);
    assert_eq!(token.balance(&organizer), 0);

    // The buyer paid in the event token and nothing has been released yet.
    assert_eq!(event_token.balance(&buyer), 10_000 - price);
    assert_eq!(event_token.balance(&organizer), 0);
}

/// The platform fee is paid straight to the admin, so escrow holds only the
/// organizer's share — and both the fee and the escrow are in the event token
/// when the event names one. Releasing the escrow empties the contract's
/// event-token balance and pays the organizer in that same token.
#[test]
fn escrowed_sale_in_a_per_event_token_splits_the_fee_and_releases_in_that_token() {
    let (env, client, token, _token_asset, admin, organizer) = setup();
    make_event(&env, &client, &organizer, 1);

    let (event_token_address, event_token, event_token_asset) = register_event_token(&env);
    client.set_event_payment_token(&organizer, &1, &Some(event_token_address));
    client.enable_escrow(&organizer, &1, &500u32);
    client.set_platform_fee_bps(&admin, &250); // 2.5%

    let price = 2_000i128;
    client.set_tier_price(&organizer, &1, &String::from_str(&env, "GA"), &price);

    let buyer = Address::generate(&env);
    event_token_asset.mint(&buyer, &10_000i128);

    client.purchase_primary(
        &buyer,
        &1,
        &String::from_str(&env, "GA"),
        &String::from_str(&env, "1"), &i128::MAX,
    );

    // 2.5% of 2_000 is 50, paid to the admin in the event token.
    let fee = 50i128;
    assert_eq!(event_token.balance(&admin), fee);
    // Escrow holds only the organizer's share, also in the event token.
    assert_eq!(event_token.balance(&client.address), price - fee);
    assert_eq!(client.get_event(&1).escrow_balance, price - fee);
    assert_eq!(event_token.balance(&buyer), 10_000 - price);
    // Nothing landed in the contract-wide token.
    assert_eq!(token.balance(&admin), 0);
    assert_eq!(token.balance(&client.address), 0);

    env.ledger().set_sequence_number(500);
    client.release_escrow(&organizer, &1);

    // The release pays out in the event token too, leaving nothing behind.
    assert_eq!(event_token.balance(&organizer), price - fee);
    assert_eq!(event_token.balance(&client.address), 0);
    assert_eq!(token.balance(&organizer), 0);
    assert_eq!(token.balance(&client.address), 0);
    assert_eq!(client.get_event(&1).escrow_balance, 0);
}

// ── Issue #698: auctions stay in the token they started in ───────────────────

/// The contract's payment token rotates while an auction runs. Bids, the
/// outbid refund and the settlement payout all stay in the token the auction
/// started with, and the per-token resale-funds total for that token returns
/// to zero, so a later rotation is not blocked by stale accounting.
#[test]
fn auction_bids_and_settlement_use_the_token_pinned_at_start() {
    let (env, client, token, token_asset, admin, organizer) = setup();
    make_event(&env, &client, &organizer, 1);
    let seller = Address::generate(&env);
    let first = Address::generate(&env);
    let second = Address::generate(&env);
    mint_tokens(&token_asset, &first, 1_000);
    mint_tokens(&token_asset, &second, 1_000);
    let ticket_id = issue_sample_ticket(&env, &client, &organizer, 1, &seller, 1_000);
    client.start_auction(&seller, &ticket_id, &500, &5_000);
    assert_eq!(client.get_auction(&ticket_id).token, token.address);

    // No bids yet, so nothing is outstanding and the rotation is allowed.
    let new_token = env
        .register_stellar_asset_contract_v2(Address::generate(&env))
        .address();
    client.propose_payment_token(&admin, &new_token);
    env.ledger().set_sequence_number(100_000);
    client.apply_payment_token(&admin);
    assert_eq!(client.event_payment_token(&1), new_token);

    client.place_bid(&first, &ticket_id, &600);
    client.place_bid(&second, &ticket_id, &800);
    assert_eq!(token.balance(&first), 1_000);
    assert_eq!(token.balance(&client.address), 800);

    env.ledger().set_timestamp(5_000);
    client.settle_auction(&ticket_id);

    assert_eq!(client.owner_of(&ticket_id), second);
    assert_eq!(token.balance(&organizer), 40);
    assert_eq!(token.balance(&seller), 760);
    assert_eq!(token.balance(&client.address), 0);
    env.as_contract(&client.address, || {
        assert_eq!(
            TicketingContract::resale_funds_outstanding(&env, &token.address),
            0
        );
        assert_eq!(
            TicketingContract::resale_funds_outstanding(&env, &new_token),
            0
        );
    });
}

// ── Escrow accounting invariants ──────────────────────────────────────────────

/// Helper to get the contract-wide OutstandingEscrow counter for a token.
fn outstanding_escrow(env: &Env, contract: &Address, token: &Address) -> i128 {
    env.as_contract(contract, || {
        env.storage()
            .instance()
            .get::<_, i128>(&DataKey::OutstandingEscrow(token.clone()))
            .unwrap_or(0)
    })
}

/// Asserts that Event.escrow_balance and OutstandingEscrow are equal.
fn assert_counters_match(
    env: &Env,
    client: &TicketingContractClient,
    token: &Address,
    event_id: u64,
) {
    let event = client.get_event(&event_id);
    let outstanding = outstanding_escrow(env, &client.address, token);
    assert_eq!(
        event.escrow_balance, outstanding,
        "Event.escrow_balance must equal OutstandingEscrow"
    );
}

/// The two escrow counters (Event.escrow_balance and OutstandingEscrow) must
/// match after a single purchase.
#[test]
fn escrow_counters_match_after_single_purchase() {
    let (env, client, token, token_asset, _admin, organizer) = setup();
    make_event(&env, &client, &organizer, 1);
    client.enable_escrow(&organizer, &1, &500u32);
    client.set_tier_price(&organizer, &1, &String::from_str(&env, "GA"), &1_000i128);

    let buyer = Address::generate(&env);
    token_asset.mint(&buyer, &10_000i128);

    client.purchase_primary(
        &buyer,
        &1,
        &String::from_str(&env, "GA"),
        &String::from_str(&env, "1"),
        &i128::MAX,
    );

    assert_counters_match(&env, &client, &token.address, 1);
    let event = client.get_event(&1);
    assert_eq!(event.escrow_balance, 1_000);
}

/// The two escrow counters must remain synchronized after multiple purchases.
#[test]
fn escrow_counters_match_after_multiple_purchases() {
    let (env, client, token, token_asset, _admin, organizer) = setup();
    make_event(&env, &client, &organizer, 1);
    client.enable_escrow(&organizer, &1, &500u32);
    client.set_tier_price(&organizer, &1, &String::from_str(&env, "GA"), &1_000i128);

    for i in 0..3 {
        let buyer = Address::generate(&env);
        token_asset.mint(&buyer, &10_000i128);
        client.purchase_primary(
            &buyer,
            &1,
            &String::from_str(&env, "GA"),
            &String::from_str(&env, &i.to_string()),
            &i128::MAX,
        );
        // Verify counters match after each purchase.
        assert_counters_match(&env, &client, &token.address, 1);
    }

    let event = client.get_event(&1);
    assert_eq!(event.escrow_balance, 3_000);
}

/// The two escrow counters must stay synchronized when a refund reduces them.
#[test]
fn escrow_counters_match_after_refund() {
    let (env, client, token, token_asset, _admin, organizer) = setup();
    
    env.ledger().set_timestamp(1_000);
    client.create_event_with_options(
        &organizer,
        &1,
        &EventParams {
            name: String::from_str(&env, "Refund Test"),
            category: String::from_str(&env, "concert"),
            max_resale_multiplier_bps: 12_000,
            royalty_bps: 500,
            starts_at: 10_000,
            transfer_freeze_seconds: 100,
            resale_cutoff_seconds: 200,
            max_per_wallet: None,
            refund_window_seconds: Some(5_000),
            presale_starts_at: None,
            presale_ends_at: None,
        },
        &None,
        &None,
    );
    client.enable_escrow(&organizer, &1, &500u32);
    client.set_tier_price(&organizer, &1, &String::from_str(&env, "GA"), &1_000i128);

    let buyer = Address::generate(&env);
    token_asset.mint(&buyer, &10_000i128);
    let ticket_id = client.purchase_primary(
        &buyer,
        &1,
        &String::from_str(&env, "GA"),
        &String::from_str(&env, "1"),
        &i128::MAX,
    );

    assert_counters_match(&env, &client, &token.address, 1);
    assert_eq!(client.get_event(&1).escrow_balance, 1_000);

    // Refund reduces both counters.
    client.refund_primary(&buyer, &ticket_id);
    
    assert_counters_match(&env, &client, &token.address, 1);
    assert_eq!(client.get_event(&1).escrow_balance, 0);
}

/// The two escrow counters must stay synchronized across purchases and refunds.
#[test]
fn escrow_counters_match_across_mixed_purchases_and_refunds() {
    let (env, client, token, token_asset, _admin, organizer) = setup();
    
    env.ledger().set_timestamp(1_000);
    client.create_event_with_options(
        &organizer,
        &1,
        &EventParams {
            name: String::from_str(&env, "Mixed Operations"),
            category: String::from_str(&env, "concert"),
            max_resale_multiplier_bps: 12_000,
            royalty_bps: 500,
            starts_at: 10_000,
            transfer_freeze_seconds: 100,
            resale_cutoff_seconds: 200,
            max_per_wallet: None,
            refund_window_seconds: Some(5_000),
            presale_starts_at: None,
            presale_ends_at: None,
        },
        &None,
        &None,
    );
    client.enable_escrow(&organizer, &1, &500u32);
    client.set_tier_price(&organizer, &1, &String::from_str(&env, "GA"), &1_000i128);

    // Buy three tickets.
    let buyer1 = Address::generate(&env);
    let buyer2 = Address::generate(&env);
    let buyer3 = Address::generate(&env);
    token_asset.mint(&buyer1, &10_000i128);
    token_asset.mint(&buyer2, &10_000i128);
    token_asset.mint(&buyer3, &10_000i128);

    let ticket1 = client.purchase_primary(
        &buyer1, &1, &String::from_str(&env, "GA"), &String::from_str(&env, "1"), &i128::MAX,
    );
    assert_counters_match(&env, &client, &token.address, 1);

    let ticket2 = client.purchase_primary(
        &buyer2, &1, &String::from_str(&env, "GA"), &String::from_str(&env, "2"), &i128::MAX,
    );
    assert_counters_match(&env, &client, &token.address, 1);

    client.purchase_primary(
        &buyer3, &1, &String::from_str(&env, "GA"), &String::from_str(&env, "3"), &i128::MAX,
    );
    assert_counters_match(&env, &client, &token.address, 1);
    assert_eq!(client.get_event(&1).escrow_balance, 3_000);

    // Refund one ticket.
    client.refund_primary(&buyer1, &ticket1);
    assert_counters_match(&env, &client, &token.address, 1);
    assert_eq!(client.get_event(&1).escrow_balance, 2_000);

    // Refund another ticket.
    client.refund_primary(&buyer2, &ticket2);
    assert_counters_match(&env, &client, &token.address, 1);
    assert_eq!(client.get_event(&1).escrow_balance, 1_000);
}

/// The two escrow counters must both drop to zero after releasing escrow.
#[test]
fn escrow_counters_match_after_release() {
    let (env, client, token, token_asset, _admin, organizer) = setup();
    make_event(&env, &client, &organizer, 1);
    client.enable_escrow(&organizer, &1, &500u32);
    client.set_tier_price(&organizer, &1, &String::from_str(&env, "GA"), &1_000i128);

    let buyer = Address::generate(&env);
    token_asset.mint(&buyer, &10_000i128);
    client.purchase_primary(
        &buyer,
        &1,
        &String::from_str(&env, "GA"),
        &String::from_str(&env, "1"),
        &i128::MAX,
    );

    assert_counters_match(&env, &client, &token.address, 1);
    assert_eq!(client.get_event(&1).escrow_balance, 1_000);

    // Release escrow zeroes both counters.
    env.ledger().set_sequence_number(500);
    client.release_escrow(&organizer, &1);

    assert_counters_match(&env, &client, &token.address, 1);
    assert_eq!(client.get_event(&1).escrow_balance, 0);
    assert_eq!(outstanding_escrow(&env, &client.address, &token.address), 0);
}

/// The two escrow counters must remain synchronized across the full lifecycle:
/// multiple purchases, partial refunds, and final release.
#[test]
fn escrow_counters_match_across_full_lifecycle() {
    let (env, client, token, token_asset, _admin, organizer) = setup();
    
    env.ledger().set_timestamp(1_000);
    client.create_event_with_options(
        &organizer,
        &1,
        &EventParams {
            name: String::from_str(&env, "Full Lifecycle"),
            category: String::from_str(&env, "concert"),
            max_resale_multiplier_bps: 12_000,
            royalty_bps: 500,
            starts_at: 10_000,
            transfer_freeze_seconds: 100,
            resale_cutoff_seconds: 200,
            max_per_wallet: None,
            refund_window_seconds: Some(5_000),
            presale_starts_at: None,
            presale_ends_at: None,
        },
        &None,
        &None,
    );
    client.enable_escrow(&organizer, &1, &500u32);
    client.set_tier_price(&organizer, &1, &String::from_str(&env, "GA"), &1_000i128);

    // Buy four tickets.
    let mut buyers = Vec::new(&env);
    let mut tickets = Vec::new(&env);
    for i in 0..4 {
        let buyer = Address::generate(&env);
        token_asset.mint(&buyer, &10_000i128);
        let ticket_id = client.purchase_primary(
            &buyer,
            &1,
            &String::from_str(&env, "GA"),
            &String::from_str(&env, &i.to_string()),
            &i128::MAX,
        );
        buyers.push_back(buyer);
        tickets.push_back(ticket_id);
        assert_counters_match(&env, &client, &token.address, 1);
    }
    assert_eq!(client.get_event(&1).escrow_balance, 4_000);

    // Refund two tickets.
    client.refund_primary(&buyers.get(0).unwrap(), &tickets.get(0).unwrap());
    assert_counters_match(&env, &client, &token.address, 1);
    assert_eq!(client.get_event(&1).escrow_balance, 3_000);

    client.refund_primary(&buyers.get(1).unwrap(), &tickets.get(1).unwrap());
    assert_counters_match(&env, &client, &token.address, 1);
    assert_eq!(client.get_event(&1).escrow_balance, 2_000);

    // Release remaining escrow.
    env.ledger().set_sequence_number(500);
    client.release_escrow(&organizer, &1);
    
    assert_counters_match(&env, &client, &token.address, 1);
    assert_eq!(client.get_event(&1).escrow_balance, 0);
    assert_eq!(outstanding_escrow(&env, &client.address, &token.address), 0);
}
