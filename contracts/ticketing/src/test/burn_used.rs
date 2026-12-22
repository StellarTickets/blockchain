//! Burning used tickets after their retention period (issue #113).
//!
//! The retention period runs from the event's `starts_at`. Until it ends, a
//! used ticket's record stays readable. Once it ends, the organizer can burn
//! the record to release its storage.

use super::*;

/// `make_event` creates events starting at this timestamp.
const STARTS_AT: u64 = 10_000;

fn used_ticket(env: &Env, client: &TicketingContractClient, organizer: &Address) -> (Address, u64) {
    make_event(env, client, organizer, 1);
    let owner = Address::generate(env);
    let ticket_id = issue_sample_ticket(env, client, organizer, 1, &owner, 1_000);
    client.check_in(organizer, &ticket_id);
    (owner, ticket_id)
}

fn set_time_after_retention(env: &Env) {
    env.ledger()
        .set_timestamp(STARTS_AT + USED_TICKET_RETENTION_SECONDS);
}

#[test]
fn burn_removes_a_used_ticket_once_retention_has_elapsed() {
    let (env, client, _token, _token_asset, _admin, organizer) = setup();
    let (_owner, ticket_id) = used_ticket(&env, &client, &organizer);
    set_time_after_retention(&env);

    client.burn_used_ticket(&organizer, &ticket_id);

    assert_eq!(
        client.try_get_ticket(&ticket_id),
        Err(Ok(Error::TicketNotFound))
    );
}

#[test]
fn burn_is_allowed_at_the_exact_retention_boundary() {
    let (env, client, _token, _token_asset, _admin, organizer) = setup();
    let (_owner, ticket_id) = used_ticket(&env, &client, &organizer);
    env.ledger()
        .set_timestamp(STARTS_AT + USED_TICKET_RETENTION_SECONDS - 1);
    assert_eq!(
        client.try_burn_used_ticket(&organizer, &ticket_id),
        Err(Ok(Error::RetentionPeriodNotElapsed))
    );

    set_time_after_retention(&env);
    client.burn_used_ticket(&organizer, &ticket_id);

    assert_eq!(
        client.try_get_ticket(&ticket_id),
        Err(Ok(Error::TicketNotFound))
    );
}

#[test]
fn burn_is_rejected_before_retention_elapses() {
    let (env, client, _token, _token_asset, _admin, organizer) = setup();
    let (owner, ticket_id) = used_ticket(&env, &client, &organizer);

    let result = client.try_burn_used_ticket(&organizer, &ticket_id);
    assert_eq!(result, Err(Ok(Error::RetentionPeriodNotElapsed)));
    assert_eq!(client.get_ticket(&ticket_id).owner, owner);
    assert_eq!(client.get_ticket(&ticket_id).status, TicketStatus::Used);
}

#[test]
fn burn_rejects_a_ticket_that_was_never_checked_in() {
    let (env, client, _token, _token_asset, _admin, organizer) = setup();
    make_event(&env, &client, &organizer, 1);
    let owner = Address::generate(&env);
    let ticket_id = issue_sample_ticket(&env, &client, &organizer, 1, &owner, 1_000);
    set_time_after_retention(&env);

    let result = client.try_burn_used_ticket(&organizer, &ticket_id);
    assert_eq!(result, Err(Ok(Error::TicketNotUsed)));
    assert_eq!(client.get_ticket(&ticket_id).status, TicketStatus::Valid);
}

#[test]
fn burn_rejects_a_revoked_ticket() {
    let (env, client, _token, _token_asset, _admin, organizer) = setup();
    make_event(&env, &client, &organizer, 1);
    let owner = Address::generate(&env);
    let ticket_id = issue_sample_ticket(&env, &client, &organizer, 1, &owner, 1_000);
    client.revoke_ticket(&organizer, &ticket_id);
    set_time_after_retention(&env);

    let result = client.try_burn_used_ticket(&organizer, &ticket_id);
    assert_eq!(result, Err(Ok(Error::TicketNotUsed)));
    assert_eq!(client.get_ticket(&ticket_id).status, TicketStatus::Revoked);
}

#[test]
fn burn_is_organizer_only() {
    let (env, client, _token, _token_asset, _admin, organizer) = setup();
    let (_owner, ticket_id) = used_ticket(&env, &client, &organizer);
    set_time_after_retention(&env);
    let stranger = Address::generate(&env);

    let result = client.try_burn_used_ticket(&stranger, &ticket_id);
    assert_eq!(result, Err(Ok(Error::NotOrganizer)));
    assert_eq!(client.get_ticket(&ticket_id).status, TicketStatus::Used);
}

#[test]
fn burn_reports_not_found_for_an_unknown_ticket() {
    let (env, client, _token, _token_asset, _admin, organizer) = setup();
    make_event(&env, &client, &organizer, 1);
    set_time_after_retention(&env);

    let result = client.try_burn_used_ticket(&organizer, &999);
    assert_eq!(result, Err(Ok(Error::TicketNotFound)));
}

#[test]
fn burned_ticket_cannot_be_burned_again() {
    let (env, client, _token, _token_asset, _admin, organizer) = setup();
    let (_owner, ticket_id) = used_ticket(&env, &client, &organizer);
    set_time_after_retention(&env);
    client.burn_used_ticket(&organizer, &ticket_id);

    let result = client.try_burn_used_ticket(&organizer, &ticket_id);
    assert_eq!(result, Err(Ok(Error::TicketNotFound)));
}

#[test]
fn burn_removes_the_metadata_uri_with_the_ticket() {
    let (env, client, _token, _token_asset, _admin, organizer) = setup();
    make_event(&env, &client, &organizer, 1);
    let owner = Address::generate(&env);
    let ticket_id = client.issue_ticket_with_metadata(
        &organizer,
        &1,
        &owner,
        &String::from_str(&env, "GA"),
        &String::from_str(&env, "unassigned"),
        &1_000i128,
        &Some(String::from_str(&env, "ipfs://ticket")),
    );
    client.check_in(&organizer, &ticket_id);
    set_time_after_retention(&env);

    client.burn_used_ticket(&organizer, &ticket_id);

    assert_eq!(
        client.try_token_uri(&ticket_id),
        Err(Ok(Error::TicketNotFound))
    );
}

#[test]
fn burn_retires_active_supply_but_keeps_lifetime_issuance_counters() {
    let (env, client, _token, _token_asset, _admin, organizer) = setup();
    let (_owner, ticket_id) = used_ticket(&env, &client, &organizer);
    assert_eq!(client.active_supply(&1), 1);
    set_time_after_retention(&env);

    client.burn_used_ticket(&organizer, &ticket_id);

    assert_eq!(client.get_event(&1).tickets_issued, 1);
    assert_eq!(client.total_tickets(), 1);
    assert_eq!(client.active_supply(&1), 0);
}

#[test]
fn burn_releases_the_owners_balance() {
    let (env, client, _token, _token_asset, _admin, organizer) = setup();
    let (owner, ticket_id) = used_ticket(&env, &client, &organizer);
    assert_eq!(client.balance(&owner), 1);
    set_time_after_retention(&env);

    client.burn_used_ticket(&organizer, &ticket_id);

    assert_eq!(client.balance(&owner), 0);
}

#[test]
fn burned_ticket_cannot_be_transferred() {
    let (env, client, _token, _token_asset, _admin, organizer) = setup();
    let (owner, ticket_id) = used_ticket(&env, &client, &organizer);
    set_time_after_retention(&env);
    client.burn_used_ticket(&organizer, &ticket_id);
    let recipient = Address::generate(&env);

    let result = client.try_transfer_ticket(&owner, &ticket_id, &recipient);
    assert_eq!(result, Err(Ok(Error::TicketNotFound)));
}

#[test]
fn burn_measures_retention_from_ends_at_for_multi_day_event() {
    let (env, client, _token, _token_asset, _admin, organizer) = setup();
    // Create a 30-day event (longer than the 30-day retention period).
    let starts_at = STARTS_AT;
    let ends_at = starts_at + 30 * 24 * 3600; // 30 days later
    let params = EventParams {
        name: String::from_str(&env, "Multi-Day Festival"),
        category: String::from_str(&env, "festival"),
        max_resale_multiplier_bps: 12_000u32,
        royalty_bps: 1_000u32,
        starts_at,
        transfer_freeze_seconds: 3600u64,
        resale_cutoff_seconds: 3600u64,
        max_per_wallet: None,
        refund_window_seconds: None,
        presale_starts_at: None,
        presale_ends_at: None,
    };
    client.create_event_with_options(&organizer, &1, &params, &None, &None);

    // Now we need to set ends_at on the event
    client.set_event_check_in_window(&organizer, &1, &None, &Some(ends_at));

    let owner = Address::generate(&env);
    let ticket_id = issue_sample_ticket(&env, &client, &organizer, 1, &owner, 1_000);
    client.check_in(&organizer, &ticket_id);

    // Retention should start from ends_at, not starts_at.
    // Try to burn immediately after starts_at + retention (should fail).
    env.ledger()
        .set_timestamp(starts_at + USED_TICKET_RETENTION_SECONDS);
    assert_eq!(
        client.try_burn_used_ticket(&organizer, &ticket_id),
        Err(Ok(Error::RetentionPeriodNotElapsed))
    );

    // Now set time to ends_at + retention (should succeed).
    env.ledger()
        .set_timestamp(ends_at + USED_TICKET_RETENTION_SECONDS);
    client.burn_used_ticket(&organizer, &ticket_id);

    assert_eq!(
        client.try_get_ticket(&ticket_id),
        Err(Ok(Error::TicketNotFound))
    );
}

/// Burning a used ticket also removes its owner history entry (issue #688).
#[test]
fn burn_removes_the_owner_history_entry() {
    let (env, client, _token, _token_asset, _admin, organizer) = setup();
    make_event(&env, &client, &organizer, 1);
    let first = Address::generate(&env);
    let second = Address::generate(&env);
    let ticket_id = issue_sample_ticket(&env, &client, &organizer, 1, &first, 1_000);
    client.transfer_ticket(&first, &ticket_id, &second);
    client.check_in(&organizer, &ticket_id);
    assert_eq!(client.owner_history(&ticket_id).len(), 1);
    set_time_after_retention(&env);

    client.burn_used_ticket(&organizer, &ticket_id);

    let key = DataKey::OwnerHistory(ticket_id);
    assert!(!env.as_contract(&client.address, || env.storage().persistent().has(&key)));
}

/// Burning one ticket leaves the owner history of other tickets alone (issue #688).
#[test]
fn burn_leaves_other_tickets_owner_history_untouched() {
    let (env, client, _token, _token_asset, _admin, organizer) = setup();
    make_event(&env, &client, &organizer, 1);
    let first = Address::generate(&env);
    let second = Address::generate(&env);
    let third = Address::generate(&env);
    let burned = issue_sample_ticket(&env, &client, &organizer, 1, &first, 1_000);
    let kept = issue_sample_ticket(&env, &client, &organizer, 1, &first, 1_000);
    client.transfer_ticket(&first, &burned, &second);
    client.transfer_ticket(&first, &kept, &third);
    client.check_in(&organizer, &burned);
    set_time_after_retention(&env);

    client.burn_used_ticket(&organizer, &burned);

    assert_eq!(client.owner_history(&kept).len(), 1);
    assert_eq!(client.owner_history(&kept).get(0), Some(first.clone()));
    let kept_key = DataKey::OwnerHistory(kept);
    assert!(env.as_contract(&client.address, || env
        .storage()
        .persistent()
        .has(&kept_key)));
}
