//! INV-17. Private content is served only to those entitled.
//!
//! §27: question text, rules, parameters and evidence of a private market
//! are returned only to the creator, wallets with an approved record,
//! wallets holding a position, and logged staff roles.
//!
//! These are backend tests (private content service, Phase 4.4). They are
//! ignored placeholders that state the exact cases; each becomes a test
//! against the content API once it exists. "Content" below means all four
//! of: question text, rules, parameters (with salt) and evidence.

/// Accept: the creator receives the content.
#[test]
#[ignore = "phase 4.4"]
fn backend_creator_receives_content() {
    unimplemented!("backend test, phase 4.4: the market's creator receives question, rules, parameters and evidence");
}

/// Accept: a wallet with an approved record (market approval or channel
/// membership) receives the content.
#[test]
#[ignore = "phase 4.4"]
fn backend_approved_wallet_receives_content() {
    unimplemented!(
        "backend test, phase 4.4: a wallet with an Approved MarketAccess, and a wallet with an \
         Approved ChannelMember of the market's channel, each receive all four"
    );
}

/// Accept: a wallet holding a position receives the content.
#[test]
#[ignore = "phase 4.4"]
fn backend_position_holder_receives_content() {
    unimplemented!("backend test, phase 4.4: a wallet with a non-empty Position in the market receives all four");
}

/// Accept: logged staff roles receive the content, and the access is
/// logged.
#[test]
#[ignore = "phase 4.4"]
fn backend_staff_role_receives_content_and_is_logged() {
    unimplemented!(
        "backend test, phase 4.4: each staff role receives all four, and each access writes an \
         admin audit-log entry naming the staff member and the market"
    );
}

/// A wallet with no entitlement is refused ("not found").
#[test]
#[ignore = "phase 4.4"]
fn backend_unentitled_wallet_refused() {
    unimplemented!(
        "backend test, phase 4.4: an anonymous caller and a signed-in wallet with no approval \
         and no position get the same not-found response as for a market that does not exist"
    );
}

/// A removed member with no position is refused.
#[test]
#[ignore = "phase 4.4"]
fn backend_removed_member_without_position_refused() {
    unimplemented!(
        "backend test, phase 4.4: after remove_member, a member who never traded (or sold out \
         to zero) gets not found for the channel's private markets"
    );
}

/// A removed member with a position is served that market only.
#[test]
#[ignore = "phase 4.4"]
fn backend_removed_member_with_position_served_that_market_only() {
    unimplemented!(
        "backend test, phase 4.4: after remove_member, a member holding a position in market A \
         of the channel receives A's content and gets not found for market B of the same \
         channel where they hold nothing"
    );
}
