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
    // Too early: refund is rejected.
    assert!(s.client.try_refund(&s.creator, &id).is_err());
    s.env.ledger().set_timestamp(2_001);
    // Late proof is rejected.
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
    // Approve is frozen while disputed.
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
    // Zero / negative amount.
    assert!(s
        .client
        .try_create_task(&s.creator, &s.worker, &s.arbiter, &0, &hash(&s.env, 1), &2_000)
        .is_err());
    assert!(s
        .client
        .try_create_task(&s.creator, &s.worker, &s.arbiter, &-5, &hash(&s.env, 1), &2_000)
        .is_err());
    // Deadline already passed.
    assert!(s
        .client
        .try_create_task(&s.creator, &s.worker, &s.arbiter, &10, &hash(&s.env, 1), &999)
        .is_err());
    // Same party twice.
    assert!(s
        .client
        .try_create_task(&s.creator, &s.creator, &s.arbiter, &10, &hash(&s.env, 1), &2_000)
        .is_err());
    // Unknown task.
    assert!(s.client.try_get_task(&99).is_err());
    // Second init is rejected.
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

#[test]
fn terminal_states_cannot_move_funds_twice() {
    let s = setup();
    let id = s.client.create_task(
        &s.creator,
        &s.worker,
        &s.arbiter,
        &400,
        &hash(&s.env, 1),
        &2_000,
    );
    s.client.submit_proof(&s.worker, &id, &hash(&s.env, 2));
    s.client.approve(&s.creator, &id);
    // Paid is terminal: no second payout, refund, dispute, or proof.
    assert!(s.client.try_approve(&s.creator, &id).is_err());
    assert!(s.client.try_refund(&s.creator, &id).is_err());
    assert!(s.client.try_dispute(&s.creator, &id).is_err());
    assert!(s
        .client
        .try_submit_proof(&s.worker, &id, &hash(&s.env, 3))
        .is_err());
    assert_eq!(s.token_client.balance(&s.worker), 400);
    assert_eq!(s.client.reputation(&s.worker), 1);
}

#[test]
fn state_machine_rejects_out_of_order_calls() {
    let s = setup();
    let id = s.client.create_task(
        &s.creator,
        &s.worker,
        &s.arbiter,
        &250,
        &hash(&s.env, 1),
        &2_000,
    );
    // No approve/dispute/resolve before proof exists.
    assert!(s.client.try_approve(&s.creator, &id).is_err());
    assert!(s.client.try_dispute(&s.worker, &id).is_err());
    assert!(s.client.try_resolve(&s.arbiter, &id, &true).is_err());
    s.client.submit_proof(&s.worker, &id, &hash(&s.env, 2));
    // Proof is committed: no second proof, no refund escape for the creator.
    assert!(s
        .client
        .try_submit_proof(&s.worker, &id, &hash(&s.env, 3))
        .is_err());
    s.env.ledger().set_timestamp(2_001);
    assert!(s.client.try_refund(&s.creator, &id).is_err());
    // The worker is never stuck: dispute still settles after the deadline.
    s.client.dispute(&s.worker, &id);
    s.client.resolve(&s.arbiter, &id, &true);
    assert_eq!(s.token_client.balance(&s.worker), 250);
}

#[test]
fn reputation_accumulates_and_tasks_are_isolated() {
    let s = setup();
    assert_eq!(s.client.task_count(), 0);
    assert_eq!(s.client.reputation(&s.worker), 0);
    for (i, amount) in [(1u8, 100i128), (2, 200), (3, 300)] {
        let id = s.client.create_task(
            &s.creator,
            &s.worker,
            &s.arbiter,
            &amount,
            &hash(&s.env, i),
            &2_000,
        );
        // Brief hash is stored verbatim; proof starts empty.
        let task = s.client.get_task(&id);
        assert_eq!(task.brief_hash, hash(&s.env, i));
        assert!(task.proof_hash.is_none());
        s.client.submit_proof(&s.worker, &id, &hash(&s.env, i + 10));
        assert_eq!(s.client.get_task(&id).proof_hash, Some(hash(&s.env, i + 10)));
        s.client.approve(&s.creator, &id);
    }
    assert_eq!(s.client.task_count(), 3);
    assert_eq!(s.client.reputation(&s.worker), 3);
    assert_eq!(s.token_client.balance(&s.worker), 600);
    assert_eq!(s.token_client.balance(&s.creator), 9_400);
}
