use super::*;

// ─── Cost budget regression guards (issue #227) ─────────────────────────────
//
// Thresholds are documented in docs/GAS_AND_FEES.md. They sit far above the
// costs currently measured in the native-Rust test environment, so only a
// large cost regression trips them. The test budget resets before every
// top-level contract invocation, so each test below meters exactly the one
// call named in its name.

const CPU_INSTRUCTION_COST_LIMIT: u64 = 10_000_000;
const MEMORY_BYTES_COST_LIMIT: u64 = 1_000_000;

fn assert_budget_under_thresholds(env: &Env) {
    let budget = env.cost_estimate().budget();
    let cpu = budget.cpu_instruction_cost();
    let memory = budget.memory_bytes_cost();
    assert!(
        cpu < CPU_INSTRUCTION_COST_LIMIT,
        "cpu instruction cost {cpu} exceeded limit {CPU_INSTRUCTION_COST_LIMIT}"
    );
    assert!(
        memory < MEMORY_BYTES_COST_LIMIT,
        "memory bytes cost {memory} exceeded limit {MEMORY_BYTES_COST_LIMIT}"
    );
}

#[test]
fn issue_ticket_stays_under_cost_thresholds() {
    let (env, client, _token, _token_asset, _admin, organizer) = setup();
    make_event(&env, &client, &organizer, 1);

    let buyer = Address::generate(&env);
    client.issue_ticket(
        &organizer,
        &1,
        &buyer,
        &String::from_str(&env, "GA"),
        &String::from_str(&env, "unassigned"),
        &1_000i128,
    );
    assert_budget_under_thresholds(&env);
}

#[test]
fn create_event_stays_under_cost_thresholds() {
    let (env, client, _token, _token_asset, _admin, organizer) = setup();

    client.create_event(
        &organizer,
        &1,
        &EventParams {
            name: String::from_str(&env, "Budget Concert"),
            category: String::from_str(&env, "concert"),
            max_resale_multiplier_bps: 12_000,
            royalty_bps: 500,
            starts_at: 10_000,
            transfer_freeze_seconds: 100,
            resale_cutoff_seconds: 200,
            max_per_wallet: None,
            refund_window_seconds: None,
            presale_starts_at: None,
            presale_ends_at: None,
        },
    );
    assert_budget_under_thresholds(&env);
}

#[test]
fn verify_ticket_stays_under_cost_thresholds() {
    let (env, client, _token, _token_asset, _admin, organizer) = setup();
    make_event(&env, &client, &organizer, 1);
    let buyer = Address::generate(&env);
    let ticket_id = client.issue_ticket(
        &organizer,
        &1,
        &buyer,
        &String::from_str(&env, "GA"),
        &String::from_str(&env, "unassigned"),
        &1_000i128,
    );

    client.get_ticket(&ticket_id);
    assert_budget_under_thresholds(&env);
}

#[test]
fn transfer_ticket_stays_under_cost_thresholds() {
    let (env, client, _token, _token_asset, _admin, organizer) = setup();
    make_event(&env, &client, &organizer, 1);
    let buyer = Address::generate(&env);
    let recipient = Address::generate(&env);
    let ticket_id = client.issue_ticket(
        &organizer,
        &1,
        &buyer,
        &String::from_str(&env, "GA"),
        &String::from_str(&env, "unassigned"),
        &1_000i128,
    );

    client.transfer_ticket(&buyer, &ticket_id, &recipient);
    assert_budget_under_thresholds(&env);
}

#[test]
fn check_in_stays_under_cost_thresholds() {
    let (env, client, _token, _token_asset, _admin, organizer) = setup();
    make_event(&env, &client, &organizer, 1);
    let buyer = Address::generate(&env);
    let ticket_id = client.issue_ticket(
        &organizer,
        &1,
        &buyer,
        &String::from_str(&env, "GA"),
        &String::from_str(&env, "unassigned"),
        &1_000i128,
    );

    client.check_in(&organizer, &ticket_id);
    assert_budget_under_thresholds(&env);
}

#[test]
fn extend_ticket_ttl_stays_under_cost_thresholds() {
    let (env, client, _token, _token_asset, _admin, organizer) = setup();
    make_event(&env, &client, &organizer, 1);
    let buyer = Address::generate(&env);
    let ticket_id = client.issue_ticket(
        &organizer,
        &1,
        &buyer,
        &String::from_str(&env, "GA"),
        &String::from_str(&env, "unassigned"),
        &1_000i128,
    );

    client.extend_ticket_ttl(&ticket_id);
    assert_budget_under_thresholds(&env);
}

#[test]
fn buy_resale_stays_under_cost_thresholds() {
    let (env, client, token, token_asset, _admin, organizer) = setup();
    make_event(&env, &client, &organizer, 1);
    let seller = Address::generate(&env);
    let buyer = Address::generate(&env);
    let ticket_id = client.issue_ticket(
        &organizer,
        &1,
        &seller,
        &String::from_str(&env, "GA"),
        &String::from_str(&env, "unassigned"),
        &1_000i128,
    );
    client.list_for_resale(&seller, &ticket_id, &1_100i128, &None);
    token_asset.mint(&buyer, &10_000i128);

    client.buy_resale(&buyer, &ticket_id);
    assert_eq!(token.balance(&organizer), 55);
    assert_budget_under_thresholds(&env);
}

const AUCTION_END_FOR_BUDGET: u64 = 5_000;

#[test]
fn place_bid_stays_under_cost_thresholds() {
    let (env, client, _token, token_asset, _admin, organizer) = setup();
    make_event(&env, &client, &organizer, 1);
    let seller = Address::generate(&env);
    let bidder = Address::generate(&env);
    mint_tokens(&token_asset, &bidder, 1_000);
    let ticket_id = issue_sample_ticket(&env, &client, &organizer, 1, &seller, 1_000);
    client.start_auction(&seller, &ticket_id, &500, &AUCTION_END_FOR_BUDGET);

    // Measured in the native test env: cpu 576_727, memory 251_841.
    client.place_bid(&bidder, &ticket_id, &600);
    assert_budget_under_thresholds(&env);
}

#[test]
fn settle_auction_stays_under_cost_thresholds() {
    let (env, client, _token, token_asset, _admin, organizer) = setup();
    make_event(&env, &client, &organizer, 1);
    let seller = Address::generate(&env);
    let bidder = Address::generate(&env);
    mint_tokens(&token_asset, &bidder, 1_000);
    let ticket_id = issue_sample_ticket(&env, &client, &organizer, 1, &seller, 1_000);
    client.start_auction(&seller, &ticket_id, &500, &AUCTION_END_FOR_BUDGET);
    client.place_bid(&bidder, &ticket_id, &600);

    env.ledger().set_timestamp(AUCTION_END_FOR_BUDGET);
    // Measured in the native test env: cpu 1_328_959, memory 440_851.
    client.settle_auction(&ticket_id);
    // Read the budget before any other contract call, since each top-level call resets it.
    assert_budget_under_thresholds(&env);
    assert_eq!(client.owner_of(&ticket_id), bidder);
}

#[test]
fn accept_offer_stays_under_cost_thresholds() {
    let (env, client, _token, token_asset, _admin, organizer) = setup();
    make_event(&env, &client, &organizer, 1);
    let seller = Address::generate(&env);
    let buyer = Address::generate(&env);
    mint_tokens(&token_asset, &buyer, 900);
    let ticket_id = issue_sample_ticket(&env, &client, &organizer, 1, &seller, 1_000);
    client.list_for_resale(&seller, &ticket_id, &1_000, &None);
    client.make_offer(&buyer, &ticket_id, &900);

    // Measured in the native test env: cpu 1_442_267, memory 474_735.
    client.accept_offer(&seller, &ticket_id, &buyer);
    assert_budget_under_thresholds(&env);
    assert_eq!(client.owner_of(&ticket_id), buyer);
}

// Issue #572: worst-case resale. The split list is filled to the contract's
// own `MAX_ROYALTY_SPLITS` bound, with shares that add up to the event's
// `royalty_bps`, so `buy_resale` pays every recipient on one call.
#[test]
fn buy_resale_with_max_royalty_splits_stays_under_cost_thresholds() {
    let (env, client, token, token_asset, _admin, organizer) = setup();
    make_event(&env, &client, &organizer, 1); // royalty_bps = 500
    let event_royalty_bps: u32 = 500;
    let recipient_count = MAX_ROYALTY_SPLITS;
    let share = event_royalty_bps / recipient_count;

    let mut splits: Vec<(Address, u32)> = Vec::new(&env);
    let mut recipients: Vec<Address> = Vec::new(&env);
    for i in 0..recipient_count {
        let recipient = Address::generate(&env);
        let bps = if i + 1 == recipient_count {
            event_royalty_bps - share * (recipient_count - 1)
        } else {
            share
        };
        splits.push_back((recipient.clone(), bps));
        recipients.push_back(recipient);
    }
    client.set_royalty_splits(&organizer, &1, &Some(splits));

    let seller = Address::generate(&env);
    let buyer = Address::generate(&env);
    let ticket_id = issue_sample_ticket(&env, &client, &organizer, 1, &seller, 1_000);
    client.list_for_resale(&seller, &ticket_id, &1_100i128, &None);
    token_asset.mint(&buyer, &10_000i128);

    // Measured in the native test env: cpu 2_864_298, memory 797_950.
    client.buy_resale(&buyer, &ticket_id);
    // Read the budget before any other contract call, since each top-level call resets it.
    assert_budget_under_thresholds(&env);

    // 5% of the 1_100 resale price is 55, shared across every recipient.
    let mut paid_to_splits: i128 = 0;
    for recipient in recipients.iter() {
        paid_to_splits += token.balance(&recipient);
    }
    assert_eq!(paid_to_splits, 55);
    assert_eq!(token.balance(&organizer), 0);
}
