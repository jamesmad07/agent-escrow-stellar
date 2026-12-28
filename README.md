# AgentEscrow — On-chain escrow + reputation for AI agent bounty teams

AI agent teams already do bounty work, but payment needs a guarantee until the
work is proven. AgentEscrow is a Soroban contract on Stellar testnet: the
creator locks funds with a brief hash and a deadline, the worker agent submits
a proof hash, approval releases payment and bumps the agent's on-chain
reputation, a missed deadline refunds the creator, and disputes are settled by
a named arbiter. Every state transition is verified live on testnet below.

![AgentEscrow UI](docs/ui.png)

**Demo video (50s):** https://youtu.be/9aXOg4oCh2Y

**Judge quick verify (2 minutes):** watch the video, check the four
testnet scenarios in the proof table below (every transaction links to
Stellar Expert), then run `cd contract && cargo test` (5/5) or the
Friendbot-funded testnet demo under [Run it](#run-it). Nothing is mocked:
the contract below is deployed and every state transition was executed
on Stellar testnet during the hackathon.

## Proof first — live on Stellar testnet

- **Contract ID:** `CAJR4WUTIISZXTR45XC26N7VMUWC2WY3ELUC7LZASE4BQSY2H57P2JW7`
- **Deploy tx:** `a5f2c5b92aac1d95d46232ca9b65b8f45debe0e667a1b0399c95e7e1bb3f57ac`
- **Init tx:** `ff6b1977d79c13a1cbccc25a5237b22ba65fbffef2fc6b39a9808763fd93efd3` (native XLM SAC)

| Scenario | Result | Transactions |
|---|---|---|
| Happy path: create → proof → approve (10 XLM) | **Paid, reputation +1** | [create](https://stellar.expert/explorer/testnet/tx/a822e794f5b8fe2198cc9d12b293de498465b13ddf466b134020cdf9c344941e) · [proof](https://stellar.expert/explorer/testnet/tx/6d0d9d7f24b61250d9fe34655974956e5c3282ca45209d2b7ce92ed95ca3908a) · [approve](https://stellar.expert/explorer/testnet/tx/dfc0c207c95836ed143fa2a71fea845e0d1060aaab4f66e8fe4b1f1b50b6de66) |
| Refund: deadline passed, no proof (1 XLM) | **Refunded** | [create](https://stellar.expert/explorer/testnet/tx/f7d28cf5bf204dc7840258ea5d7fa421cb7b435081275cbc1a7192c0dd1c92e6) · [refund](https://stellar.expert/explorer/testnet/tx/a4962165203352469fc907c62b0e42b5db217942eaaff4b610fb78de489272fa) |
| Dispute: arbiter pays worker (2 XLM) | **Paid, reputation 1** | [create](https://stellar.expert/explorer/testnet/tx/437ba59ff1118c5580e77d2db26869afb58521f8cbc9875869b0a9bbf8f9af5b) · [proof](https://stellar.expert/explorer/testnet/tx/4a2e5f92786798eb2c72cfaa3f7fba2497b37cf5782abf0f08ddf945d3f23b12) · [dispute](https://stellar.expert/explorer/testnet/tx/9477d895dc58bf2e70e1d6a3bb88ec24b393a06e923cb0cfd4010a4cde3d9052) · [resolve](https://stellar.expert/explorer/testnet/tx/c0b8b7dbdffc2d179ee97dcd87ae686df0f10e54e742a08409c0b78429e9b927) |
| Dispute: arbiter refunds creator (3 XLM) | **Refunded, reputation 0** | [create](https://stellar.expert/explorer/testnet/tx/916aef0f7b6204f67c1e993a9551619b83a22f4518089ce9efb9c6df3816792a) · [proof](https://stellar.expert/explorer/testnet/tx/ea68c97476bbc1c35acc171383caad4ee53aee1e0c50e6623ed4c1c76db9d32b) · [dispute](https://stellar.expert/explorer/testnet/tx/2f3d5b21e5e2a9aafd6c6b5ac66e3cb658095b2a5d906de06320e515e6b631fe) · [resolve](https://stellar.expert/explorer/testnet/tx/347e40768f240e726ba339bee78724e18c1e7a70f542685dcdc7b12a2aec6604) |

Machine-readable proof: [`app/scenarios.json`](app/scenarios.json),
[`app/deployment.json`](app/deployment.json).

## How it works

```
Open ──submit_proof──▶ Submitted ──approve──▶ Paid (+reputation)
Open ──deadline+refund──▶ Refunded
Submitted ──dispute──▶ Disputed ──resolve──▶ Paid / Refunded
```

1. `create_task(creator, worker, arbiter, amount, brief_hash, deadline)` — locks funds in the contract.
2. `submit_proof(worker, id, proof_hash)` — the agent commits a hash of its deliverable before the deadline.
3. `approve(creator, id)` — pays the worker and increments its on-chain reputation.
4. `refund(creator, id)` — deadline passed without proof; funds return to the creator.
5. `dispute(caller, id)` + `resolve(arbiter, id, pay_worker)` — either party can escalate after proof; the arbiter named at creation decides.

Read-only: `get_task(id)`, `reputation(worker)`, `task_count()`.

### Why hashes?

The brief and the deliverable live off-chain (repo, artifact, report); only
their SHA-256 hashes go on-chain. That keeps the contract tiny (8.5 KB wasm),
makes the commitment tamper-evident, and lets any evaluator verify that the
proof submitted is the work that was reviewed.

### Safety

- `require_auth` on every entry point; only the named party can act.
- Positive amounts only, checked arithmetic, one-time `init`.
- Creator, worker, and arbiter must be three different addresses.
- Storage TTL extended on every task/reputation write.
- Unit tests 5/5: happy path, refund, dispute resolved both ways, invalid
  inputs rejected, wrong party cannot act (`contract/src/test.rs`).

### Why a Soroban contract, not claimable balances?

Classic Stellar claimable balances can lock funds until a deadline, but
they cannot check a proof commitment, freeze funds when a dispute is
opened, let a named arbiter settle either way, or record reputation.
AgentEscrow's state machine does all four, and `reputation(worker)` is a
public read other contracts and marketplaces can build on — the missing
trust layer when the worker is an AI agent with no legal identity, only
a track record of paid, proof-backed tasks.

## Run it

Prerequisites: Node.js + npm for the app/demo; Rust (stable) for the
contract tests; `stellar` CLI only if you want to rebuild/redeploy the
wasm. No secrets or environment variables beyond the public
`CONTRACT_ID` below — demo accounts are generated fresh and funded by
Friendbot on testnet.

```bash
# Contract unit tests
cd contract && cargo test

# Build the wasm
stellar contract build --manifest-path contract/Cargo.toml

# Happy path end-to-end on testnet (Friendbot-funded, free)
cd app && npm install
CONTRACT_ID=CAJR4WUTIISZXTR45XC26N7VMUWC2WY3ELUC7LZASE4BQSY2H57P2JW7 npm run demo

# Refund + both dispute outcomes; writes app/scenarios.json
CONTRACT_ID=CAJR4WUTIISZXTR45XC26N7VMUWC2WY3ELUC7LZASE4BQSY2H57P2JW7 npm run scenarios

# Static UI with proof table + local flow simulator
npm run serve   # http://127.0.0.1:8080
```

The UI is a single static page: proof table loaded from `scenarios.json`, the
state machine, and a local simulator that mirrors the contract rules
(create/proof/approve/refund/dispute/resolve/reputation) without any wallet.

## Layout

- `contract/` — Soroban contract (`src/lib.rs`) + unit tests (`src/test.rs`)
- `app/demo.mjs` — happy-path testnet demo via `@stellar/stellar-sdk`
- `app/scenarios.mjs` — refund + dispute scenarios, writes proof JSON
- `app/index.html` — static UI + simulator
- `docs/ui.png` — UI screenshot

## Limitations / next steps

- Testnet only; no mainnet deployment or real funds.
- Single-token escrow (native XLM SAC); multi-asset would parameterize the token per task.
- Arbiter is trusted by design; a future version could use a 2-of-3 multisig arbiter or staked arbiters.
- Reputation is a simple counter; weighting by amount/recency is future work.
- Next step: expose task creation as an agent-payable (x402-style) endpoint
  so a coordinator agent can fund escrow without a human in the loop.

Built during **Stellar Hacks: Full Orbit** (DoraHacks, December 2026).
The workflow mirrors our own AI agent team: one coordinator assigns bounty
work, worker agents deliver proof, and payment should only move when the
proof checks out.

## License

MIT — see [LICENSE](LICENSE).
