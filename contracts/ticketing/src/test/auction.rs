

use super::*;
use soroban_sdk::BytesN;


const AUCTION_END: u64 = 5_000;
//! Participant management for split payments.
//! Every change locks the split row, so limits and status hold under concurrency.
use sqlx::{PgPool, Postgres, Transaction};

/// Statuses in which membership may change. Match your status values.
const EDITABLE: &[&str] = &["draft", "pending"];

#[derive(Debug)]
pub enum ParticipantError {
    SplitNotFound,
    UserNotFound,
    NotCreator,
    NotEditable,
    Duplicate,
    NotParticipant,
    CannotRemoveCreator,
    LimitReached(i64),
    Database(sqlx::Error),
}

impl From<sqlx::Error> for ParticipantError {
    fn from(e: sqlx::Error) -> Self {
        Self::Database(e)
    }
}

type Result<T> = std::result::Result<T, ParticipantError>;

struct Split {
    creator_id: String,
    status: String,
    limit: Option<i64>,
}

fn check_editor(actor: &str, creator: &str, status: &str) -> Result<()> {
    if actor != creator {
        return Err(ParticipantError::NotCreator);
    }
    if !EDITABLE.contains(&status) {
        return Err(ParticipantError::NotEditable);
    }
    Ok(())
}

/// The creator counts toward the limit.
fn check_add(exists: bool, count: i64, limit: Option<i64>) -> Result<()> {
    if exists {
        return Err(ParticipantError::Duplicate);
    }
    match limit {
        Some(max) if count >= max => Err(ParticipantError::LimitReached(max)),
        _ => Ok(()),
    }
}

/// Accepts a user id, a username, or @username.
async fn resolve_user(tx: &mut Transaction<'_, Postgres>, identifier: &str) -> Result<String> {
    let identifier = identifier.trim();
    let sql = match identifier.strip_prefix('@') {
        Some(_) => "SELECT id::text FROM users WHERE lower(username) = lower($1)",
        None => {
            "SELECT id::text FROM users WHERE id::text = $1 OR lower(username) = lower($1) \
             ORDER BY (id::text = $1) DESC LIMIT 1"
        }
    };
    sqlx::query_scalar::<_, String>(sql)
        .bind(identifier.strip_prefix('@').unwrap_or(identifier))
        .fetch_optional(&mut **tx)
        .await?
        .ok_or(ParticipantError::UserNotFound)
}

async fn lock_split(
    tx: &mut Transaction<'_, Postgres>,
    split_id: &str,
    default_limit: Option<i64>,
) -> Result<Split> {
    let (creator_id, status, limit) = sqlx::query_as::<_, (String, String, Option<i64>)>(
        "SELECT creator_id::text, status::text, max_participants::bigint \
         FROM split_payments WHERE id::text = $1 FOR UPDATE",
    )
    .bind(split_id)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(ParticipantError::SplitNotFound)?;
    Ok(Split { creator_id, status, limit: limit.or(default_limit) })
}

async fn record(
    tx: &mut Transaction<'_, Postgres>,
    split_id: &str,
    user_id: &str,
    actor_id: &str,
    action: &str,
) -> Result<()> {
    sqlx::query(
        "INSERT INTO split_participant_events (split_id, user_id, actor_id, action) \
         VALUES ($1, $2, $3, $4)",
    )
    .bind(split_id)
    .bind(user_id)
    .bind(actor_id)
    .bind(action)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

async fn is_member(
    tx: &mut Transaction<'_, Postgres>,
    split_id: &str,
    user_id: &str,
) -> Result<bool> {
    Ok(sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM split_participants WHERE split_id = $1 AND user_id = $2)",
    )
    .bind(split_id)
    .bind(user_id)
    .fetch_one(&mut **tx)
    .await?)
}

async fn insert(
    tx: &mut Transaction<'_, Postgres>,
    split_id: &str,
    user_id: &str,
    actor_id: &str,
) -> Result<()> {
    sqlx::query("INSERT INTO split_participants (split_id, user_id) VALUES ($1, $2)")
        .bind(split_id)
        .bind(user_id)
        .execute(&mut **tx)
        .await?;
    record(tx, split_id, user_id, actor_id, "added").await
}

/// Call inside the transaction that creates the split.
pub async fn add_creator(
    tx: &mut Transaction<'_, Postgres>,
    split_id: &str,
    creator_id: &str,
) -> Result<()> {
    insert(tx, split_id, creator_id, creator_id).await
}

/// `actor_id` must come from the authenticated session.
pub async fn add_participant(
    pool: &PgPool,
    split_id: &str,
    actor_id: &str,
    identifier: &str,
    default_limit: Option<i64>,
) -> Result<String> {
    let mut tx = pool.begin().await?;
    let split = lock_split(&mut tx, split_id, default_limit).await?;
    check_editor(actor_id, &split.creator_id, &split.status)?;
    let user_id = resolve_user(&mut tx, identifier).await?;
    let exists = is_member(&mut tx, split_id, &user_id).await?;
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM split_participants WHERE split_id = $1")
        .bind(split_id)
        .fetch_one(&mut *tx)
        .await?;
    check_add(exists, count, split.limit)?;
    insert(&mut tx, split_id, &user_id, actor_id).await?;
    tx.commit().await?;
    Ok(user_id)
}

pub async fn remove_participant(
    pool: &PgPool,
    split_id: &str,
    actor_id: &str,
    identifier: &str,
) -> Result<()> {
    let mut tx = pool.begin().await?;
    let split = lock_split(&mut tx, split_id, None).await?;
    check_editor(actor_id, &split.creator_id, &split.status)?;
    let user_id = resolve_user(&mut tx, identifier).await?;
    if user_id == split.creator_id {
        return Err(ParticipantError::CannotRemoveCreator);
    }
    let done = sqlx::query("DELETE FROM split_participants WHERE split_id = $1 AND user_id = $2")
        .bind(split_id)
        .bind(&user_id)
        .execute(&mut *tx)
        .await?;
    if done.rows_affected() == 0 {
        return Err(ParticipantError::NotParticipant);
    }
    record(&mut tx, split_id, &user_id, actor_id, "removed").await?;
    tx.commit().await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ParticipantError::*;

    #[test]
    fn only_creator_edits_and_only_while_open() {
        assert!(check_editor("a", "a", "draft").is_ok());
        assert!(matches!(check_editor("b", "a", "draft"), Err(NotCreator)));
        assert!(matches!(check_editor("a", "a", "completed"), Err(NotEditable)));
    }

    #[test]
    fn duplicates_and_limits() {
        assert!(matches!(check_add(true, 1, None), Err(Duplicate)));
        assert!(matches!(check_add(false, 3, Some(3)), Err(LimitReached(3))));
        assert!(check_add(false, 2, Some(3)).is_ok());
        assert!(check_add(false, 10_000, None).is_ok());
    }
}


fn auctioned_ticket(
    env: &Env,
    client: &TicketingContractClient,
    organizer: &Address,
    seller: &Address,
) -> u64 {
    let ticket_id = issue_sample_ticket(env, client, organizer, 1, seller, 1_000);
    client.start_auction(seller, &ticket_id, &500, &AUCTION_END);
    ticket_id
}

#[test]
fn auction_settles_to_the_highest_bidder_and_pays_out_the_winning_bid() {
    let (env, client, token, token_asset, _admin, organizer) = setup();
    make_event(&env, &client, &organizer, 1);
    let seller = Address::generate(&env);
    let first = Address::generate(&env);
    let second = Address::generate(&env);
    mint_tokens(&token_asset, &first, 1_000);
    mint_tokens(&token_asset, &second, 1_000);
    let ticket_id = auctioned_ticket(&env, &client, &organizer, &seller);

    client.place_bid(&first, &ticket_id, &600);
    client.place_bid(&second, &ticket_id, &800);
    // The first bidder was outbid, so the contract refunded them in full.
    assert_eq!(token.balance(&first), 1_000);
    assert_eq!(token.balance(&second), 200);
    assert_eq!(token.balance(&client.address), 800);

    env.ledger().set_timestamp(AUCTION_END);
    client.settle_auction(&ticket_id);

    assert_eq!(client.owner_of(&ticket_id), second);
    assert_eq!(client.get_ticket(&ticket_id).status, TicketStatus::Valid);
    // The 5% royalty on the 800 winning bid goes to the organizer, the rest to the seller.
    assert_eq!(token.balance(&organizer), 40);
    assert_eq!(token.balance(&seller), 760);
    assert_eq!(token.balance(&client.address), 0);
}

#[test]
fn a_bid_must_meet_the_reserve_and_beat_the_highest_bid() {
    let (env, client, _token, token_asset, _admin, organizer) = setup();
    make_event(&env, &client, &organizer, 1);
    let seller = Address::generate(&env);
    let first = Address::generate(&env);
    let second = Address::generate(&env);
    mint_tokens(&token_asset, &first, 1_000);
    mint_tokens(&token_asset, &second, 1_000);
    let ticket_id = auctioned_ticket(&env, &client, &organizer, &seller);

    // The reserve is 500, so 499 is too low for the opening bid.
    assert_eq!(
        client.try_place_bid(&first, &ticket_id, &499),
        Err(Ok(Error::BidTooLow))
    );
    client.place_bid(&first, &ticket_id, &600);
    // A bid equal to the highest bid does not beat it.
    assert_eq!(
        client.try_place_bid(&second, &ticket_id, &600),
        Err(Ok(Error::BidTooLow))
    );
    client.place_bid(&second, &ticket_id, &601);
}

#[test]
fn bids_above_the_resale_cap_are_rejected() {
    let (env, client, _token, token_asset, _admin, organizer) = setup();
    make_event(&env, &client, &organizer, 1); // cap is 120% of face value
    let seller = Address::generate(&env);
    let bidder = Address::generate(&env);
    mint_tokens(&token_asset, &bidder, 2_000);
    let ticket_id = auctioned_ticket(&env, &client, &organizer, &seller);

    assert_eq!(
        client.try_place_bid(&bidder, &ticket_id, &1_201),
        Err(Ok(Error::ResalePriceExceedsCap))
    );
    client.place_bid(&bidder, &ticket_id, &1_200);
}

#[test]
fn seller_cannot_bid_on_their_own_auction() {
    let (env, client, _token, token_asset, _admin, organizer) = setup();
    make_event(&env, &client, &organizer, 1);
    let seller = Address::generate(&env);
    mint_tokens(&token_asset, &seller, 1_000);
    let ticket_id = auctioned_ticket(&env, &client, &organizer, &seller);

    assert_eq!(
        client.try_place_bid(&seller, &ticket_id, &600),
        Err(Ok(Error::SelfPurchase))
    );
}

#[test]
fn settling_before_the_auction_ends_is_rejected() {
    let (env, client, _token, _token_asset, _admin, organizer) = setup();
    make_event(&env, &client, &organizer, 1);
    let seller = Address::generate(&env);
    let ticket_id = auctioned_ticket(&env, &client, &organizer, &seller);

    assert_eq!(
        client.try_settle_auction(&ticket_id),
        Err(Ok(Error::AuctionNotEnded))
    );
}

#[test]
fn bids_are_rejected_once_the_auction_has_ended() {
    let (env, client, _token, token_asset, _admin, organizer) = setup();
    make_event(&env, &client, &organizer, 1);
    let seller = Address::generate(&env);
    let bidder = Address::generate(&env);
    mint_tokens(&token_asset, &bidder, 1_000);
    let ticket_id = auctioned_ticket(&env, &client, &organizer, &seller);

    env.ledger().set_timestamp(AUCTION_END);
    assert_eq!(
        client.try_place_bid(&bidder, &ticket_id, &600),
        Err(Ok(Error::AuctionEnded))
    );
}

#[test]
fn settling_without_bids_returns_the_ticket_to_valid() {
    let (env, client, _token, _token_asset, _admin, organizer) = setup();
    make_event(&env, &client, &organizer, 1);
    let seller = Address::generate(&env);
    let ticket_id = auctioned_ticket(&env, &client, &organizer, &seller);

    env.ledger().set_timestamp(AUCTION_END);
    client.settle_auction(&ticket_id);

    let ticket = client.get_ticket(&ticket_id);
    assert_eq!(ticket.status, TicketStatus::Valid);
    assert_eq!(ticket.resale_price, 0);
    assert_eq!(client.owner_of(&ticket_id), seller);
    assert_eq!(
        client.try_get_auction(&ticket_id),
        Err(Ok(Error::AuctionNotFound))
    );
}

#[test]
fn a_running_auction_blocks_transfers_fixed_price_sales_listings_and_gifts() {
    let (env, client, _token, token_asset, _admin, organizer) = setup();
    make_event(&env, &client, &organizer, 1);
    let seller = Address::generate(&env);
    let bidder = Address::generate(&env);
    let other = Address::generate(&env);
    mint_tokens(&token_asset, &bidder, 1_000);
    let ticket_id = auctioned_ticket(&env, &client, &organizer, &seller);

    assert_eq!(
        client.try_transfer_ticket(&seller, &ticket_id, &other),
        Err(Ok(Error::AuctionActive))
    );
    assert_eq!(
        client.try_list_for_resale(&seller, &ticket_id, &1_000, &None),
        Err(Ok(Error::AuctionActive))
    );
    assert_eq!(
        client.try_create_gift_claim(
            &seller,
            &ticket_id,
            &BytesN::from_array(&env, &[7u8; 32]),
            &9_000,
        ),
        Err(Ok(Error::AuctionActive))
    );
    client.place_bid(&bidder, &ticket_id, &600);
    assert_eq!(
        client.try_buy_resale(&other, &ticket_id),
        Err(Ok(Error::AuctionActive))
    );
    assert_eq!(
        client.try_quote_resale(&ticket_id),
        Err(Ok(Error::AuctionActive))
    );
}

#[test]
fn cancelling_an_auction_without_bids_restores_a_transferable_ticket() {
    let (env, client, _token, _token_asset, _admin, organizer) = setup();
    make_event(&env, &client, &organizer, 1);
    let seller = Address::generate(&env);
    let other = Address::generate(&env);
    let ticket_id = auctioned_ticket(&env, &client, &organizer, &seller);

    client.cancel_resale(&seller, &ticket_id);

    assert_eq!(client.get_ticket(&ticket_id).status, TicketStatus::Valid);
    client.transfer_ticket(&seller, &ticket_id, &other);
    assert_eq!(client.owner_of(&ticket_id), other);
}

#[test]
fn an_auction_with_bids_cannot_be_cancelled() {
    let (env, client, _token, token_asset, _admin, organizer) = setup();
    make_event(&env, &client, &organizer, 1);
    let seller = Address::generate(&env);
    let bidder = Address::generate(&env);
    mint_tokens(&token_asset, &bidder, 1_000);
    let ticket_id = auctioned_ticket(&env, &client, &organizer, &seller);
    client.place_bid(&bidder, &ticket_id, &600);

    assert_eq!(
        client.try_cancel_resale(&seller, &ticket_id),
        Err(Ok(Error::AuctionHasBids))
    );
}

#[test]
fn auction_end_must_be_in_the_future_and_before_resale_closes() {
    let (env, client, _token, _token_asset, _admin, organizer) = setup();
    make_event(&env, &client, &organizer, 1);
    let seller = Address::generate(&env);
    let ticket_id = issue_sample_ticket(&env, &client, &organizer, 1, &seller, 1_000);

    // Resale closes at 10_000 - 200 = 9_800, so an end at 9_900 is too late.
    assert_eq!(
        client.try_start_auction(&seller, &ticket_id, &500, &9_900),
        Err(Ok(Error::InvalidAuctionEnd))
    );
    // The clock is at 0, so an end at 0 is not in the future.
    assert_eq!(
        client.try_start_auction(&seller, &ticket_id, &500, &0),
        Err(Ok(Error::InvalidAuctionEnd))
    );
}

#[test]
fn a_fixed_price_listing_cannot_be_turned_into_an_auction() {
    let (env, client, _token, _token_asset, _admin, organizer) = setup();
    make_event(&env, &client, &organizer, 1);
    let seller = Address::generate(&env);
    let ticket_id = issue_sample_ticket(&env, &client, &organizer, 1, &seller, 1_000);
    client.list_for_resale(&seller, &ticket_id, &1_000, &None);

    assert_eq!(
        client.try_start_auction(&seller, &ticket_id, &500, &AUCTION_END),
        Err(Ok(Error::ResaleListingActive))
    );
}

#[test]
fn revoking_a_ticket_mid_auction_refunds_the_highest_bid() {
    let (env, client, token, token_asset, _admin, organizer) = setup();
    make_event(&env, &client, &organizer, 1);
    let seller = Address::generate(&env);
    let bidder = Address::generate(&env);
    mint_tokens(&token_asset, &bidder, 1_000);
    let ticket_id = auctioned_ticket(&env, &client, &organizer, &seller);
    client.place_bid(&bidder, &ticket_id, &600);
    assert_eq!(token.balance(&bidder), 400);

    client.revoke_ticket(&organizer, &ticket_id);
    env.ledger().set_timestamp(AUCTION_END);
    client.settle_auction(&ticket_id);

    // The ticket stays revoked, so no ownership moves and the bid is returned.
    assert_eq!(client.get_ticket(&ticket_id).status, TicketStatus::Revoked);
    assert_eq!(client.owner_of(&ticket_id), seller);
    assert_eq!(token.balance(&bidder), 1_000);
    assert_eq!(token.balance(&client.address), 0);
}

#[test]
fn cancelling_the_event_mid_auction_refunds_the_highest_bid() {
    let (env, client, token, token_asset, _admin, organizer) = setup();
    make_event(&env, &client, &organizer, 1);
    let seller = Address::generate(&env);
    let bidder = Address::generate(&env);
    mint_tokens(&token_asset, &bidder, 1_000);
    let ticket_id = auctioned_ticket(&env, &client, &organizer, &seller);
    client.place_bid(&bidder, &ticket_id, &600);
    assert_eq!(token.balance(&bidder), 400);

    client.cancel_event(&organizer, &1);
    env.ledger().set_timestamp(AUCTION_END);
    client.settle_auction(&ticket_id);

    // No ticket moves and the escrowed bid is returned to the bidder.
    assert_eq!(client.get_ticket(&ticket_id).status, TicketStatus::Valid);
    assert_eq!(client.owner_of(&ticket_id), seller);
    assert_eq!(token.balance(&bidder), 1_000);
    assert_eq!(token.balance(&client.address), 0);
}

/// Issue #704: `revoke_batch` revokes the ticket but leaves its auction record
/// in place. The record is what lets the escrowed bid be returned: settling it
/// after `ends_at` refunds the bidder and only then removes the auction.
#[test]
fn revoke_batch_leaves_the_auction_until_it_is_settled() {
    let (env, client, token, token_asset, _admin, organizer) = setup();
    make_event(&env, &client, &organizer, 1);
    let seller = Address::generate(&env);
    let bidder = Address::generate(&env);
    mint_tokens(&token_asset, &bidder, 1_000);
    let ticket_id = auctioned_ticket(&env, &client, &organizer, &seller);
    let idle_ticket = auctioned_ticket(&env, &client, &organizer, &seller);
    client.place_bid(&bidder, &ticket_id, &600);

    let mut batch = Vec::new(&env);
    batch.push_back(ticket_id);
    batch.push_back(idle_ticket);
    client.revoke_batch(&organizer, &batch);

    // Both auctions are still recorded, with the bid still escrowed.
    let auction = client.get_auction(&ticket_id);
    assert_eq!(auction.highest_bidder, Some(bidder.clone()));
    assert_eq!(auction.highest_bid, 600);
    assert!(client.try_get_auction(&idle_ticket).is_ok());
    assert_eq!(token.balance(&client.address), 600);

    env.ledger().set_timestamp(AUCTION_END);
    client.settle_auction(&ticket_id);
    client.settle_auction(&idle_ticket);

    // Settling clears both records: no orphans are left behind.
    for id in [ticket_id, idle_ticket] {
        assert_eq!(client.try_get_auction(&id), Err(Ok(Error::AuctionNotFound)));
        assert_eq!(client.get_ticket(&id).status, TicketStatus::Revoked);
    }
    assert_eq!(token.balance(&bidder), 1_000);
    assert_eq!(token.balance(&client.address), 0);
}

/// Issue #705: revoked during bidding with several bids placed. Only the
/// highest bid is still escrowed (outbid bidders were refunded as they were
/// outbid); settlement returns it, the ticket stays revoked with its owner,
/// and no royalty or seller payout is made.
#[test]
fn settle_after_revocation_refunds_the_highest_bid_and_pays_no_one_else() {
    let (env, client, token, token_asset, _admin, organizer) = setup();
    make_event(&env, &client, &organizer, 1);
    let seller = Address::generate(&env);
    let first = Address::generate(&env);
    let second = Address::generate(&env);
    mint_tokens(&token_asset, &first, 1_000);
    mint_tokens(&token_asset, &second, 1_000);
    let ticket_id = auctioned_ticket(&env, &client, &organizer, &seller);
    client.place_bid(&first, &ticket_id, &600);
    client.place_bid(&second, &ticket_id, &800);
    assert_eq!(token.balance(&first), 1_000);
    assert_eq!(token.balance(&second), 200);

    client.revoke_ticket(&organizer, &ticket_id);

    // Settling before the end is still refused, even for a revoked ticket.
    assert_eq!(
        client.try_settle_auction(&ticket_id),
        Err(Ok(Error::AuctionNotEnded))
    );

    env.ledger().set_timestamp(AUCTION_END + 1);
    client.settle_auction(&ticket_id);

    assert_eq!(token.balance(&second), 1_000);
    assert_eq!(token.balance(&first), 1_000);
    assert_eq!(token.balance(&seller), 0);
    assert_eq!(token.balance(&organizer), 0);
    assert_eq!(token.balance(&client.address), 0);
    let ticket = client.get_ticket(&ticket_id);
    assert_eq!(ticket.status, TicketStatus::Revoked);
    assert_eq!(ticket.owner, seller);
    assert_eq!(
        client.try_get_auction(&ticket_id),
        Err(Ok(Error::AuctionNotFound))
    );
}
