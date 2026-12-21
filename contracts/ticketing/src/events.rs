

use soroban_sdk::{contractevent, Address, BytesN, String, Symbol, Vec};

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]

pub struct TicketIssued {
    #[topic]
    pub ticket_id: u64,
    pub event_id: u64,
    pub owner: Address,
    pub tier: String,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]

pub struct ContractInitialized {
    #[topic]
    pub admin: Address,
    pub admin: Address
    pub payment_token: Address,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
/// Emitted when the admin changes the purchase throttle.
pub struct PurchaseThrottleUpdated {
    #[topic]
    pub admin: Address,
    pub min_ledger_spacing: u32,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
/// Emitted when the admin proposes a payment token change.
pub struct PaymentTokenProposed {
    #[topic]
    pub admin: Address,
    pub new_token: Address,
    pub apply_after_ledger: u32,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
/// Emitted when a proposed payment token change is applied.
pub struct PaymentTokenChanged {
    #[topic]
    pub admin: Address,
    pub old_token: Address,
    pub new_token: Address,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
/// Emitted when a ticket is checked in at the point of entry.
pub struct TicketCheckedIn {
    #[topic]
    pub ticket_id: u64,
    pub organizer: Address,
    /// Zone or gate the ticket entered, or `None` for a zone-less check-in.
    pub zone: Option<String>,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
/// Emitted when an owner approves an operator to move a ticket (issue #741).
/// SEP-50 specifies this event for standard compliance.
pub struct Approval {
    /// Ticket owner who granted the approval (topic).
    #[topic]
    pub owner: Address,
    /// Operator approved to move the ticket.
    pub operator: Address,
    /// Ticket the approval applies to.
    pub ticket_id: u64,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
/// Emitted when the organizer revokes a ticket (issue #738).
/// Published by `revoke_ticket` and `revoke_batch` after the ticket is voided.
pub struct TicketRevoked {
    #[topic]
    pub ticket_id: u64,
    pub organizer: Address,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
/// Emitted when the admin adds an organizer to the event-creation allowlist.
pub struct OrganizerApproved {
    #[topic]
    pub admin: Address,
    pub organizer: Address,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
/// Emitted when the admin removes an organizer from the event-creation allowlist.
pub struct OrganizerRevoked {
    #[topic]
    pub admin: Address,
    pub organizer: Address,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
/// Emitted when the organizer cancels an event (issue #91).
pub struct EventCancelled {
    #[topic]
    pub event_id: u64,
    pub organizer: Address,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
/// Emitted when a ticket changes owner through `transfer_ticket` (issue #115).
pub struct TicketTransferred {
    #[topic]
    pub ticket_id: u64,
    pub from: Address,
    pub to: Address,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
/// Emitted when the admin replaces the contract WASM with `upgrade` (issue #101).
pub struct ContractUpgraded {
    #[topic]
    pub admin: Address,
    pub new_wasm_hash: BytesN<32>,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
/// Emitted when the admin nominates a new admin with `propose_admin` (issue #100).
pub struct AdminProposed {
    #[topic]
    pub admin: Address,
    pub new_admin: Address,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
/// Emitted when the pending admin accepts with `accept_admin` (issue #100).
pub struct AdminTransferred {
    #[topic]
    pub old_admin: Address,
    pub new_admin: Address,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
/// Emitted when the admin sets the platform fee on resales (issue #103).
pub struct PlatformFeeUpdated {
    #[topic]
    pub admin: Address,
    pub fee_bps: u32,
    pub recipient: Address,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
/// Emitted by `create_event` and `create_event_with_options` after the event
/// is saved (issue #119).
pub struct EventCreated {
    #[topic]
    pub organizer: Address,
    #[topic]
    pub event_id: u64,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
/// Emitted by `purchase_primary` after the ticket is minted (issue #118).
pub struct PrimarySale {
    #[topic]
    pub ticket_id: u64,
    pub buyer: Address,
    pub price: i128,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
/// Emitted by `list_for_resale` after the listing is saved (issue #116).
pub struct TicketListed {
    #[topic]
    pub ticket_id: u64,
    pub owner: Address,
    pub price: i128,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
/// Emitted by `cancel_resale` after the listing is removed (issue #116).
pub struct ListingCancelled {
    #[topic]
    pub ticket_id: u64,
    pub owner: Address,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
/// Emitted by `buy_resale` after ownership and the royalty split are settled
/// (issue #117). `platform_fee` is the resale platform fee paid to the admin
/// (issue #503), so the seller's net proceeds are `price - royalty - platform_fee`.
pub struct TicketResold {
    #[topic]
    pub ticket_id: u64,
    pub seller: Address,
    pub buyer: Address,
    pub price: i128,
    pub royalty: i128,
    pub platform_fee: i128,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
/// Emitted when an auction starts on a ticket (issue #105).
/// Emitted by `start_auction` after the auction is saved (issue #105).
pub struct AuctionStarted {
    #[topic]
    pub ticket_id: u64,
    pub seller: Address,
    pub reserve_price: i128,
    pub ends_at: u64,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
/// Emitted when a bid is placed on an auctioned ticket (issue #105).
/// Emitted by `place_bid` after the bid is recorded (issue #105).
pub struct BidPlaced {
    #[topic]
    pub ticket_id: u64,
    pub bidder: Address,
    pub amount: i128,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
/// Emitted when an auction settles and ownership transfers to the winner (issue #105).
/// Emitted by `settle_auction` after ownership and payment are finalized (issue #105).
pub struct AuctionSettled {
    #[topic]
    pub ticket_id: u64,
    pub seller: Address,
    pub winner: Address,
    pub final_price: i128,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
/// Emitted when a buyer makes an offer on a listed ticket (issue #106).
/// Emitted by `make_offer` after the offer is saved (issue #106).
pub struct OfferMade {
    #[topic]
    pub ticket_id: u64,
    pub buyer: Address,
    pub amount: i128,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
/// Emitted when a seller accepts an offer (issue #106).
/// Emitted by `accept_offer` after ownership and payment are finalized (issue #106).
pub struct OfferAccepted {
    #[topic]
    pub ticket_id: u64,
    pub seller: Address,
    pub buyer: Address,
    pub price: i128,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
/// Emitted when a buyer cancels their offer (issue #106).
/// Emitted by `cancel_offer` after the offer is removed (issue #106).
pub struct OfferCancelled {
    #[topic]
    pub ticket_id: u64,
    pub buyer: Address,
    pub amount: i128,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
/// Emitted when a ticket is refunded to its owner (issue #493).
/// Emitted by `refund_primary` and `revoke_with_refund` after the refund transfer.
pub struct TicketRefunded {
    #[topic]
    pub ticket_id: u64,
    pub to: Address,
    pub amount: i128,
    pub source: String,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
/// Emitted by `set_tier_price` after the tier price is saved (issue #514).
/// Lets buyers and the backend audit what was charged and when.
pub struct TierPriceSet {
    /// Event whose tier was priced (topic).
    #[topic]
    pub event_id: u64,
    /// Tier label that was priced.
    pub tier: String,
    /// New price, in the event's payment token.
    pub price: i128,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
/// Emitted when an organizer changes one event setting (issue #516). `field`
/// names the setting that changed, e.g. `capacity` or `royalty_splits`, so
/// indexers can mirror the event config without re-reading the event.
pub struct EventConfigChanged {
    #[topic]
    pub event_id: u64,
    pub field: Symbol,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
/// Emitted when an organizer changes one tier setting (issue #740). `field`
/// names the setting that changed, e.g. `price` or `capacity`, so indexers
/// can track tier changes without re-reading the tier config.
pub struct TierConfigChanged {
    /// Event whose tier setting changed (topic).
    #[topic]
    pub event_id: u64,
    /// Tier label whose setting changed.
    pub tier: String,
    /// Setting that changed, e.g. `price` or `metadata_uri`.
    pub field: Symbol,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
/// Emitted when a gift claim is created for a ticket (issue #325).
/// Emitted by `create_gift_claim` after the claim is saved (issue #325).
pub struct GiftClaimCreated {
    #[topic]
    pub ticket_id: u64,
    pub from: Address,
    pub expires_at: u64,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
/// Emitted by `set_tier_capacity` after the cap is saved or removed (issue #515).
/// `cap` is `None` when the cap was removed.
pub struct TierCapacitySet {
    /// Event whose tier cap changed (topic).
    #[topic]
    pub event_id: u64,
    /// Tier label whose cap changed.
    pub tier: String,
    /// New cap, or `None` when the cap was removed.
    pub cap: Option<u64>,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
/// Emitted by `set_tier_zones` after the zone list is saved or cleared (issue #515).
/// `zones` is empty when the restriction was removed.
pub struct TierZonesSet {
    /// Event whose tier zones changed (topic).
    #[topic]
    pub event_id: u64,
    /// Tier label whose zones changed.
    pub tier: String,
    /// New zone list, empty when the restriction was removed.
    pub zones: Vec<String>,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
/// Emitted by `set_tier_perks` after the perk list is saved or cleared (issue #515).
/// `perks` is empty when the perks were removed.
pub struct TierPerksSet {
    /// Event whose tier perks changed (topic).
    #[topic]
    pub event_id: u64,
    /// Tier label whose perks changed.
    pub tier: String,
    /// New perk list, empty when the perks were removed.
    pub perks: Vec<String>,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
/// Emitted when an organizer delists a ticket without revoking it (issue
/// #518). The ticket returns to `Valid` under its current owner.
pub struct ListingDelisted {
    #[topic]
    pub ticket_id: u64,
    pub organizer: Address,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
/// Emitted when a gift claim is successfully claimed (issue #325).
/// Emitted by `claim_gift` after ownership transfers (issue #325).
pub struct GiftClaimed {
    #[topic]
    pub ticket_id: u64,
    pub from: Address,
    pub recipient: Address,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
/// Emitted when an organizer adds a delegated check-in signer (issue #517).
/// Published only when the signer was not already on the list, so a repeated
/// add emits nothing.
pub struct CheckInSignerAdded {
    #[topic]
    pub event_id: u64,
    pub signer: Address,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
/// Emitted when an organizer removes a delegated check-in signer (issue #517).
/// Published only when the signer was on the list, so removing an unknown
/// signer emits nothing.
pub struct CheckInSignerRemoved {
    #[topic]
    pub event_id: u64,
    pub signer: Address,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
/// Emitted when the admin pauses the contract (issue #492).
/// While paused, all state-changing operations fail with `ContractPaused`.
pub struct ContractPaused {
    #[topic]
    pub admin: Address,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
/// Emitted when members are added to the presale allowlist (issue #495).
/// Published after all members are successfully added to storage.
pub struct AllowlistMembersAdded {
    #[topic]
    pub event_id: u64,
    pub organizer: Address,
    /// Number of members added in this call.
    pub count: u32,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
/// Emitted when the admin unpauses the contract (issue #492).
/// Re-enables all state-changing operations.
pub struct ContractUnpaused {
    #[topic]
    pub admin: Address,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
/// Emitted when members are removed from the presale allowlist (issue #495).
/// Published after all members are successfully removed from storage.
pub struct AllowlistMembersRemoved {
    #[topic]
    pub event_id: u64,
    pub organizer: Address,
    /// Number of members removed in this call.
    pub count: u32,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
/// Emitted when a ticket's max uses are updated (issue #494).
/// Published after the max_uses value is successfully updated.
pub struct TicketUsesChanged {
    #[topic]
    pub ticket_id: u64,
    pub organizer: Address,
    /// Previous max uses value.
    pub old_max_uses: u32,
    /// New max uses value.
    pub new_max_uses: u32,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
/// Emitted when a ticket's validity window is updated (issue #494).
/// Published after the validity window is successfully set or removed.
pub struct TicketValidityChanged {
    #[topic]
    pub ticket_id: u64,
    pub organizer: Address,
    /// New valid_from timestamp (None if open-ended or removed).
    pub valid_from: Option<u64>,
    /// New valid_until timestamp (None if open-ended or removed).
    pub valid_until: Option<u64>,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
/// Emitted when a ticket is passed out for re-entry (issue #491).
/// Published after the used count is decremented and status set to Valid.
pub struct TicketPassedOut {
    #[topic]
    pub ticket_id: u64,
    pub organizer: Address,
    /// Current re-entry count after this pass-out.
    pub reentry_count: u32,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
/// Emitted when a used ticket's record is permanently deleted (issue #739).
/// Published by `burn_used_ticket` so indexers can drop local state.
pub struct TicketBurned {
    #[topic]
    pub ticket_id: u64,
    pub organizer: Address,
}
