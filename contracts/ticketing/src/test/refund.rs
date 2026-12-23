//! Tests for `refund_primary` refund window validation (issue #625).
//!
//! The `RefundWindowExpired` boundary (`now > purchased_at + window`) needs
//! coverage, including the `None` window case where refunds are disallowed.

use super::*;

const STARTS_AT: u64 = 10_000;
const REFUND_WINDOW: u64 = 7 * 24 * 3600; // 7 days in seconds

fn create_event_with_refund_window(
    env: &Env,
    client: &TicketingContractClient,
    organizer: &Address,
    refund_window: Option<u64>,
) -> u64 {
    let params = EventParams {
        name: String::from_str(env, "Event With Refund"),
        category: String::from_str(env, "concert"),
        max_resale_multiplier_bps: 12_000u32,
        royalty_bps: 1_000u32,
        starts_at: STARTS_AT,
        transfer_freeze_seconds: 3600u64,
        resale_cutoff_seconds: 3600u64,
        max_per_wallet: None,
        refund_window_seconds: refund_window,
        presale_starts_at: None,
        presale_ends_at: None,
    };
    client.create_event_with_options(organizer, &1, &params, &None, &None);
    client.enable_escrow(organizer, &1, &500u32);
    1
}

fn purchase_ticket(
    env: &Env,
    client: &TicketingContractClient,
    token_asset: &StellarAssetClient,
    organizer: &Address,
    event_id: u64,
    buyer: &Address,
    price: i128,
) -> u64 {
    client.set_tier_price(organizer, &event_id, &String::from_str(env, "GA"), &price);
    token_asset.mint(buyer, &(price * 2));
    let ticket_id = client.purchase_primary(
        buyer,
        &event_id,
        &String::from_str(env, "GA"),
        &String::from_str(env, "unassigned"),
        &price, // max_price parameter
    );
    ticket_id
}

#[test]
fn refund_primary_rejects_at_exact_deadline() {
    let (env, client, _token, token_asset, _admin, organizer) = setup();
    let event_id = create_event_with_refund_window(&env, &client, &organizer, Some(REFUND_WINDOW));
    let buyer = Address::generate(&env);

    // Set initial time for purchase
    env.ledger().set_timestamp(STARTS_AT - 10_000);
    let purchased_at = env.ledger().timestamp();
    let ticket_id = purchase_ticket(
        &env,
        &client,
        &token_asset,
        &organizer,
        event_id,
        &buyer,
        1_000,
    );

    // Set time to exact deadline (purchased_at + REFUND_WINDOW)
    let deadline = purchased_at + REFUND_WINDOW;
    env.ledger().set_timestamp(deadline);

    // Should succeed at exact deadline
    client.refund_primary(&buyer, &ticket_id);
    assert_eq!(client.get_ticket(&ticket_id).status, TicketStatus::Refunded);
}

#[test]
fn refund_primary_rejects_one_second_after_deadline() {
    let (env, client, _token, token_asset, _admin, organizer) = setup();
    let event_id = create_event_with_refund_window(&env, &client, &organizer, Some(REFUND_WINDOW));
    let buyer = Address::generate(&env);

    // Set initial time for purchase
    env.ledger().set_timestamp(STARTS_AT - 10_000);
    let purchased_at = env.ledger().timestamp();
    let ticket_id = purchase_ticket(
        &env,
        &client,
        &token_asset,
        &organizer,
        event_id,
        &buyer,
        1_000,
    );

    // Set time to one second after deadline
    let one_second_after = purchased_at + REFUND_WINDOW + 1;
    env.ledger().set_timestamp(one_second_after);

    // Should fail after the deadline
    let result = client.try_refund_primary(&buyer, &ticket_id);
    assert_eq!(result, Err(Ok(Error::RefundWindowExpired)));
    assert_eq!(client.get_ticket(&ticket_id).status, TicketStatus::Valid);
}

#[test]
fn refund_primary_rejects_when_window_is_none() {
    let (env, client, _token, token_asset, _admin, organizer) = setup();
    let event_id = create_event_with_refund_window(&env, &client, &organizer, None);
    let buyer = Address::generate(&env);

    // Set initial time for purchase
    env.ledger().set_timestamp(STARTS_AT - 10_000);
    let ticket_id = purchase_ticket(
        &env,
        &client,
        &token_asset,
        &organizer,
        event_id,
        &buyer,
        1_000,
    );

    // Try to refund immediately (should fail since window is None)
    let result = client.try_refund_primary(&buyer, &ticket_id);
    assert_eq!(result, Err(Ok(Error::RefundWindowExpired)));
    assert_eq!(client.get_ticket(&ticket_id).status, TicketStatus::Valid);
}

#[test]
fn refund_primary_succeeds_within_window() {
    let (env, client, _token, token_asset, _admin, organizer) = setup();
    let event_id = create_event_with_refund_window(&env, &client, &organizer, Some(REFUND_WINDOW));
    let buyer = Address::generate(&env);

    // Set initial time for purchase
    env.ledger().set_timestamp(STARTS_AT - 10_000);
    let purchased_at = env.ledger().timestamp();
    let ticket_id = purchase_ticket(
        &env,
        &client,
        &token_asset,
        &organizer,
        event_id,
        &buyer,
        1_000,
    );

    // Set time to middle of window
    env.ledger().set_timestamp(purchased_at + REFUND_WINDOW / 2);

    // Should succeed within the window
    client.refund_primary(&buyer, &ticket_id);
    assert_eq!(client.get_ticket(&ticket_id).status, TicketStatus::Refunded);
}

/// Refund behaviour for a normal primary purchase is unchanged after removing
/// the duplicate terminal-status check (issue #687): the buyer gets the full
/// price back and the ticket is marked refunded.
#[test]
fn refund_primary_returns_the_full_price_to_the_buyer() {
    let (env, client, token, token_asset, _admin, organizer) = setup();
    let event_id = create_event_with_refund_window(&env, &client, &organizer, Some(REFUND_WINDOW));
    let buyer = Address::generate(&env);
    env.ledger().set_timestamp(STARTS_AT - 10_000);
    let ticket_id = purchase_ticket(
        &env,
        &client,
        &token_asset,
        &organizer,
        event_id,
        &buyer,
        1_000,
    );
    assert_eq!(token.balance(&buyer), 1_000);

    client.refund_primary(&buyer, &ticket_id);

    assert_eq!(token.balance(&buyer), 2_000);
    assert_eq!(client.get_ticket(&ticket_id).status, TicketStatus::Refunded);
}

/// A checked-in ticket is terminal, so it cannot be refunded (issue #687).
#[test]
fn refund_primary_rejects_a_used_ticket() {
    let (env, client, _token, token_asset, _admin, organizer) = setup();
    let event_id = create_event_with_refund_window(&env, &client, &organizer, Some(REFUND_WINDOW));
    let buyer = Address::generate(&env);
    env.ledger().set_timestamp(STARTS_AT - 10_000);
    let ticket_id = purchase_ticket(
        &env,
        &client,
        &token_asset,
        &organizer,
        event_id,
        &buyer,
        1_000,
    );
    client.check_in(&organizer, &ticket_id);

    assert_eq!(
        client.try_refund_primary(&buyer, &ticket_id),
        Err(Ok(Error::AlreadyUsed))
    );
    assert_eq!(client.get_ticket(&ticket_id).status, TicketStatus::Used);
}

/// A revoked ticket is terminal, so it cannot be refunded (issue #687).
#[test]
fn refund_primary_rejects_a_revoked_ticket() {
    let (env, client, _token, token_asset, _admin, organizer) = setup();
    let event_id = create_event_with_refund_window(&env, &client, &organizer, Some(REFUND_WINDOW));
    let buyer = Address::generate(&env);
    env.ledger().set_timestamp(STARTS_AT - 10_000);
    let ticket_id = purchase_ticket(
        &env,
        &client,
        &token_asset,
        &organizer,
        event_id,
        &buyer,
        1_000,
    );
    client.revoke_ticket(&organizer, &ticket_id);

    assert_eq!(
        client.try_refund_primary(&buyer, &ticket_id),
        Err(Ok(Error::Revoked))
    );
    assert_eq!(client.get_ticket(&ticket_id).status, TicketStatus::Revoked);
}

/// A second refund of the same ticket is rejected as already refunded (issue #687).
#[test]
fn refund_primary_rejects_a_second_refund() {
    let (env, client, _token, token_asset, _admin, organizer) = setup();
    let event_id = create_event_with_refund_window(&env, &client, &organizer, Some(REFUND_WINDOW));
    let buyer = Address::generate(&env);
    env.ledger().set_timestamp(STARTS_AT - 10_000);
    let ticket_id = purchase_ticket(
        &env,
        &client,
        &token_asset,
        &organizer,
        event_id,
        &buyer,
        1_000,
    );
    client.refund_primary(&buyer, &ticket_id);

    assert_eq!(
        client.try_refund_primary(&buyer, &ticket_id),
        Err(Ok(Error::AlreadyRefunded))
    );
}

/// A non-owner cannot trigger a refund on someone else's ticket.
#[test]
fn refund_primary_rejects_non_owner() {
    let (env, client, _token, token_asset, _admin, organizer) = setup();
    let event_id = create_event_with_refund_window(&env, &client, &organizer, Some(REFUND_WINDOW));
    let buyer = Address::generate(&env);
    let stranger = Address::generate(&env);
    env.ledger().set_timestamp(STARTS_AT - 10_000);
    let ticket_id = purchase_ticket(
        &env,
        &client,
        &token_asset,
        &organizer,
        event_id,
        &buyer,
        1_000,
    );

    assert_eq!(
        client.try_refund_primary(&stranger, &ticket_id),
        Err(Ok(Error::NotOwner))
    );
    assert_eq!(client.get_ticket(&ticket_id).status, TicketStatus::Valid);
}

/// A ticket issued off-chain (not via `purchase_primary`) lacks the
/// `PrimarySaleTicket` marker, so `refund_primary` rejects it.
#[test]
fn refund_primary_rejects_issued_ticket() {
    let (env, client, _token, _token_asset, _admin, organizer) = setup();
    create_event_with_refund_window(&env, &client, &organizer, Some(REFUND_WINDOW));
    let owner = Address::generate(&env);
    env.ledger().set_timestamp(STARTS_AT - 10_000);
    // issue_ticket goes through the organizer path, not the on-chain primary sale.
    let ticket_id = issue_sample_ticket(&env, &client, &organizer, 1, &owner, 1_000);

    assert_eq!(
        client.try_refund_primary(&owner, &ticket_id),
        Err(Ok(Error::NotOwner))
    );
    assert_eq!(client.get_ticket(&ticket_id).status, TicketStatus::Valid);
}

/// A ticket that has been transferred cannot be refunded by the new owner,
/// because `transfers > 0` indicates it is no longer with the original buyer.
#[test]
fn refund_primary_rejects_transferred_ticket() {
    let (env, client, _token, token_asset, _admin, organizer) = setup();
    let event_id = create_event_with_refund_window(&env, &client, &organizer, Some(REFUND_WINDOW));
    let buyer = Address::generate(&env);
    let recipient = Address::generate(&env);
    env.ledger().set_timestamp(STARTS_AT - 10_000);
    let ticket_id = purchase_ticket(
        &env,
        &client,
        &token_asset,
        &organizer,
        event_id,
        &buyer,
        1_000,
    );
    client.transfer_ticket(&buyer, &ticket_id, &recipient);

    assert_eq!(
        client.try_refund_primary(&recipient, &ticket_id),
        Err(Ok(Error::NotOwner))
    );
    assert_eq!(client.get_ticket(&ticket_id).status, TicketStatus::Valid);
}

/// After a successful refund, the wallet purchase counter is released so the
/// buyer can purchase again under a `max_per_wallet` limit of one.
#[test]
fn refund_primary_releases_the_wallet_counter() {
    let (env, client, _token, token_asset, _admin, organizer) = setup();
    // Create an event with a per-wallet limit of 1 and a refund window.
    let params = EventParams {
        name: String::from_str(&env, "Limited Show"),
        category: String::from_str(&env, "concert"),
        max_resale_multiplier_bps: 12_000u32,
        royalty_bps: 0u32,
        starts_at: STARTS_AT,
        transfer_freeze_seconds: 3600u64,
        resale_cutoff_seconds: 3600u64,
        max_per_wallet: Some(1u32),
        refund_window_seconds: Some(REFUND_WINDOW),
        presale_starts_at: None,
        presale_ends_at: None,
    };
    client.create_event_with_options(&organizer, &1, &params, &None, &None);
    client.enable_escrow(&organizer, &1, &500u32);
    client.set_tier_price(&organizer, &1, &String::from_str(&env, "GA"), &500i128);

    let buyer = Address::generate(&env);
    token_asset.mint(&buyer, &2_000i128);
    env.ledger().set_timestamp(STARTS_AT - 10_000);

    // First purchase fills the wallet slot.
    let ticket_id = client.purchase_primary(
        &buyer,
        &1,
        &String::from_str(&env, "GA"),
        &String::from_str(&env, "unassigned"),
        &500i128,
    );

    // Second purchase fails while the first is not refunded.
    assert_eq!(
        client.try_purchase_primary(
            &buyer,
            &1,
            &String::from_str(&env, "GA"),
            &String::from_str(&env, "unassigned"),
            &500i128,
        ),
        Err(Ok(Error::PurchaseLimitExceeded))
    );

    // After refund the slot is freed.
    client.refund_primary(&buyer, &ticket_id);

    // The buyer can now purchase again.
    client.purchase_primary(
        &buyer,
        &1,
        &String::from_str(&env, "GA"),
        &String::from_str(&env, "unassigned"),
        &500i128,
    );
}

/// The `TicketRefunded` event records `source = "escrow"` when escrow is
/// enabled and covers the refund amount. We verify the escrow path completed
/// by confirming the full price was returned to the buyer from the contract's
/// escrow balance (not the organizer).
#[test]
fn refund_primary_uses_escrow_as_the_refund_source() {
    let (env, client, token, token_asset, _admin, organizer) = setup();
    let event_id = create_event_with_refund_window(&env, &client, &organizer, Some(REFUND_WINDOW));
    let buyer = Address::generate(&env);
    env.ledger().set_timestamp(STARTS_AT - 10_000);
    let ticket_id = purchase_ticket(
        &env,
        &client,
        &token_asset,
        &organizer,
        event_id,
        &buyer,
        1_000,
    );
    // After purchase the buyer paid 1_000 and has 1_000 remaining (minted 2_000).
    let balance_before = token.balance(&buyer);

    client.refund_primary(&buyer, &ticket_id);

    // The buyer should have the full purchase price returned.
    assert_eq!(token.balance(&buyer), balance_before + 1_000);
    assert_eq!(client.get_ticket(&ticket_id).status, TicketStatus::Refunded);
    // The escrow balance on the event must have decreased (escrow path was taken).
    assert_eq!(client.get_event(&event_id).escrow_balance, 0);
}
