use super::*;
use soroban_sdk::testutils::{Address as _, Ledger as _};
use soroban_sdk::{token, Address, BytesN, Env};

struct Setup {
    env: Env,
    client: AgentEscrowClient<'static>,
    token_client: token::Client<'static>,
    creator: Address,
    worker: Address,
    arbiter: Address,
}

fn setup() -> Setup {
    let env = Env::default();
    env.mock_all_auths();
    env.ledger().set_timestamp(1_000);
    let admin = Address::generate(&env);
    let creator = Address::generate(&env);
    let worker = Address::generate(&env);
    let arbiter = Address::generate(&env);
    let sac = env.register_stellar_asset_contract_v2(admin.clone());
    let token_client = token::Client::new(&env, &sac.address());
    token::StellarAssetClient::new(&env, &sac.address()).mint(&creator, &10_000);
    let contract_id = env.register(AgentEscrow, ());
    let client = AgentEscrowClient::new(&env, &contract_id);
    client.init(&admin, &sac.address());
    Setup {
        env,
        client,
        token_client,
        creator,
        worker,
        arbiter,
    }
}

fn hash(env: &Env, byte: u8) -> BytesN<32> {
    BytesN::from_array(env, &[byte; 32])
}

#[test]
fn happy_path_approve_pays_and_bumps_reputation() {
    let s = setup();
    let id = s.client.create_task(
        &s.creator,
        &s.worker,
        &s.arbiter,
        &1_000,
        &hash(&s.env, 1),
        &2_000,
    );
    assert_eq!(s.token_client.balance(&s.creator), 9_000);
    s.client.submit_proof(&s.worker, &id, &hash(&s.env, 2));
    s.client.approve(&s.creator, &id);
    assert_eq!(s.token_client.balance(&s.worker), 1_000);
    assert_eq!(s.client.reputation(&s.worker), 1);
    assert_eq!(s.client.get_task(&id).state, State::Paid);
}

#[test]
fn refund_after_deadline_without_proof() {
    let s = setup();
    let id = s.client.create_task(
        &s.creator,
        &s.worker,
        &s.arbiter,
        &500,
        &hash(&s.env, 1),
        &2_000,
    );
    // Terlalu dini: refund ditolak.
    assert!(s.client.try_refund(&s.creator, &id).is_err());
    s.env.ledger().set_timestamp(2_001);
    // Bukti terlambat ditolak.
    assert!(s
        .client
        .try_submit_proof(&s.worker, &id, &hash(&s.env, 2))
        .is_err());
    s.client.refund(&s.creator, &id);
    assert_eq!(s.token_client.balance(&s.creator), 10_000);
    assert_eq!(s.client.get_task(&id).state, State::Refunded);
}

#[test]
fn dispute_resolved_by_arbiter_both_ways() {
    let s = setup();
    let id = s.client.create_task(
        &s.creator,
        &s.worker,
        &s.arbiter,
        &700,
        &hash(&s.env, 1),
        &2_000,
    );
    s.client.submit_proof(&s.worker, &id, &hash(&s.env, 2));
    s.client.dispute(&s.creator, &id);
    // Approve tidak bisa saat sengketa.
    assert!(s.client.try_approve(&s.creator, &id).is_err());
    s.client.resolve(&s.arbiter, &id, &true);
    assert_eq!(s.token_client.balance(&s.worker), 700);
    assert_eq!(s.client.reputation(&s.worker), 1);

    let id2 = s.client.create_task(
        &s.creator,
        &s.worker,
        &s.arbiter,
        &300,
        &hash(&s.env, 3),
        &2_000,
    );
    s.client.submit_proof(&s.worker, &id2, &hash(&s.env, 4));
    s.client.dispute(&s.worker, &id2);
    s.client.resolve(&s.arbiter, &id2, &false);
    assert_eq!(s.token_client.balance(&s.creator), 9_300);
    assert_eq!(s.client.get_task(&id2).state, State::Refunded);
}

#[test]
fn invalid_inputs_rejected() {
    let s = setup();
    // Jumlah nol / negatif.
    assert!(s
        .client
        .try_create_task(&s.creator, &s.worker, &s.arbiter, &0, &hash(&s.env, 1), &2_000)
        .is_err());
    assert!(s
        .client
        .try_create_task(&s.creator, &s.worker, &s.arbiter, &-5, &hash(&s.env, 1), &2_000)
        .is_err());
    // Deadline lewat.
    assert!(s
        .client
        .try_create_task(&s.creator, &s.worker, &s.arbiter, &10, &hash(&s.env, 1), &999)
        .is_err());
    // Pihak sama.
    assert!(s
        .client
        .try_create_task(&s.creator, &s.creator, &s.arbiter, &10, &hash(&s.env, 1), &2_000)
        .is_err());
    // Task tidak ada.
    assert!(s.client.try_get_task(&99).is_err());
    // Init kedua ditolak.
    let admin2 = Address::generate(&s.env);
    assert!(s.client.try_init(&admin2, &s.token_client.address).is_err());
}

#[test]
fn wrong_party_cannot_act() {
    let s = setup();
    let stranger = Address::generate(&s.env);
    let id = s.client.create_task(
        &s.creator,
        &s.worker,
        &s.arbiter,
        &100,
        &hash(&s.env, 1),
        &2_000,
    );
    assert!(s
        .client
        .try_submit_proof(&stranger, &id, &hash(&s.env, 2))
        .is_err());
    s.client.submit_proof(&s.worker, &id, &hash(&s.env, 2));
    assert!(s.client.try_approve(&s.worker, &id).is_err());
    assert!(s.client.try_dispute(&stranger, &id).is_err());
    s.client.dispute(&s.creator, &id);
    assert!(s.client.try_resolve(&s.creator, &id, &true).is_err());
}
