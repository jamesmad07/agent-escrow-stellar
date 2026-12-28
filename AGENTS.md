# AgentEscrow — judge / agent quick run

Escrow + reputation for AI agent bounty teams: a Soroban contract on Stellar
testnet. Creator locks funds with a brief hash + deadline, worker agent submits
a proof hash, approval pays and bumps on-chain reputation, a missed deadline
refunds, disputes are settled by a named arbiter.

- **Live demo:** https://jamesmad07.github.io/agent-escrow-stellar/
- **Demo video (50s):** https://youtu.be/9aXOg4oCh2Y
- **Contract (testnet):** `CAJR4WUTIISZXTR45XC26N7VMUWC2WY3ELUC7LZASE4BQSY2H57P2JW7`

## One command each

```bash
# Contract unit tests (8/8, no network)
cd contract && cargo test

# Happy path end-to-end on testnet (Friendbot-funded throwaway accounts, free)
cd app && npm install
CONTRACT_ID=CAJR4WUTIISZXTR45XC26N7VMUWC2WY3ELUC7LZASE4BQSY2H57P2JW7 npm run demo

# Refund + both dispute outcomes on testnet; writes app/scenarios.json
CONTRACT_ID=CAJR4WUTIISZXTR45XC26N7VMUWC2WY3ELUC7LZASE4BQSY2H57P2JW7 npm run scenarios

# Static UI + local simulator
cd app && npm run serve   # http://127.0.0.1:8080
```

Prerequisites: Node.js + npm (app/demo), Rust stable (contract tests),
`stellar` CLI only to rebuild/redeploy the wasm. No secrets or environment
variables beyond the public `CONTRACT_ID` above; demo accounts are generated
fresh and funded by Friendbot on testnet. Testnet only — no mainnet keys or
real funds anywhere in this repo.

Proof of the four executed testnet scenarios (happy path, refund, dispute
paid, dispute refunded) is in `README.md` and machine-readable in
`app/scenarios.json` / `app/deployment.json`.
