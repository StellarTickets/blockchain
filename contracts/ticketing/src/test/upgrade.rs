//! Admin-only WASM upgrade (issue #101).

use super::*;
use soroban_sdk::{
    testutils::AuthorizedFunction, Bytes, BytesN, Symbol,
};

/// A minimal second build: a module with no imports or exports that carries
/// only the `contractenvmetav0` section the host requires. Its layout is
/// section id 0, size 30, a 17-byte name, then the XDR
/// `ScEnvMetaKind::InterfaceVersion` entry (kind 0, protocol 28, pre-release
/// 0), which matches the host's interface version. Calling the contract after
/// the upgrade fails because the new build exports no entry points.
const SECOND_WASM: &[u8] = &[
    0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00, // magic and version
    0x00, 0x1e, 0x11, // custom section, 30 bytes, 17-byte name
    b'c', b'o', b'n', b't', b'r', b'a', b'c', b't', b'e', b'n', b'v', b'm', b'e', b't', b'a', b'v',
    b'0', // "contractenvmetav0"
    0x00, 0x00, 0x00, 0x00, // ScEnvMetaKind::InterfaceVersion
    0x00, 0x00, 0x00, 0x1c, // protocol 28
    0x00, 0x00, 0x00, 0x00, // pre-release 0
];

/// Uploads [`SECOND_WASM`] and returns its hash, ready for `upgrade`.
pub fn upload_second_wasm(env: &Env) -> BytesN<32> {
    env.deployer()
        .upload_contract_wasm(Bytes::from_slice(env, SECOND_WASM))
}

#[test]
fn admin_upgrades_to_a_second_wasm() {
    let (env, client, _token, _token_asset, admin, _organizer) = setup();
    let new_hash = upload_second_wasm(&env);

    client.upgrade(&admin, &new_hash);

    // The first build serves `version`. The second build exports nothing, so
    // the same call now fails, which shows the contract code was replaced.
    assert!(client.try_version().is_err());
}

#[test]
fn non_admin_cannot_upgrade() {
    let (env, client, _token, _token_asset, _admin, _organizer) = setup();
    let intruder = Address::generate(&env);
    let new_hash = upload_second_wasm(&env);

    assert_eq!(
        client.try_upgrade(&intruder, &new_hash),
        Err(Ok(Error::NotAdmin))
    );
    // The rejected call left the first build in place.
    assert!(client.try_version().is_ok());
}

/// Helper to assert that an address is the signer for a specific function.
fn assert_signed_by(env: &Env, contract: &Address, signer: &Address, fn_name: &str) {
    let expected_fn = Symbol::new(env, fn_name);
    let signed = env.auths().iter().any(|(address, invocation)| {
        address == signer
            && matches!(
                &invocation.function,
                AuthorizedFunction::Contract((called, name, _))
                    if called == contract && *name == expected_fn
            )
    });
    assert!(
        signed,
        "`{fn_name}` must record an authorization from the expected signer"
    );
}

/// Upgrade fails with a host auth error when called without authentication.
#[test]
fn upgrade_fails_without_auth() {
    let (env, client, _token, _token_asset, admin, _organizer) = setup();
    let new_hash = upload_second_wasm(&env);

    // Clear all mock auths to simulate no authentication.
    env.mock_auths(&[]);
    let denied = client.try_upgrade(&admin, &new_hash);

    // Must fail with a host auth error (Err(Err(_))), not a contract Error.
    assert!(
        matches!(denied, Err(Err(_))),
        "upgrade must fail with a host auth error when unsigned, got {:?}",
        denied
    );
}

/// Upgrade succeeds when properly authenticated and records admin authorization.
#[test]
fn upgrade_succeeds_with_proper_auth_and_records_signer() {
    let (env, client, _token, _token_asset, admin, _organizer) = setup();
    let new_hash = upload_second_wasm(&env);

    // With proper auth, the upgrade should succeed.
    env.mock_all_auths();
    let result = client.try_upgrade(&admin, &new_hash);
    assert!(
        result.is_ok(),
        "upgrade must succeed when properly authenticated, got {:?}",
        result
    );

    // Verify the authorization was recorded for the admin.
    assert_signed_by(&env, &client.address, &admin, "upgrade");
}

/// Non-admin cannot upgrade even with their own authentication.
#[test]
fn non_admin_upgrade_fails_with_not_admin_error() {
    let (env, client, _token, _token_asset, _admin, _organizer) = setup();
    let intruder = Address::generate(&env);
    let new_hash = upload_second_wasm(&env);

    // Even with authentication, non-admin should fail with NotAdmin error.
    env.mock_all_auths();
    let result = client.try_upgrade(&intruder, &new_hash);
    assert_eq!(result, Err(Ok(Error::NotAdmin)));

    // The contract should still be on the original version.
    assert!(client.try_version().is_ok());
}

/// Upgrade without auth leaves the contract unchanged.
#[test]
fn upgrade_without_auth_leaves_contract_unchanged() {
    let (env, client, _token, _token_asset, admin, _organizer) = setup();
    let new_hash = upload_second_wasm(&env);

    // Attempt upgrade without auth.
    env.mock_auths(&[]);
    let _ = client.try_upgrade(&admin, &new_hash);

    // The contract should still be on the original version (version() still works).
    assert!(client.try_version().is_ok());
}

/// Admin auth is required - organizer cannot upgrade.
#[test]
fn organizer_cannot_upgrade() {
    let (env, client, _token, _token_asset, _admin, organizer) = setup();
    let new_hash = upload_second_wasm(&env);

    env.mock_all_auths();
    let result = client.try_upgrade(&organizer, &new_hash);
    assert_eq!(result, Err(Ok(Error::NotAdmin)));

    // The contract should still be on the original version.
    assert!(client.try_version().is_ok());
}
