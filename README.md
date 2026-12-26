# AgentEscrow — Escrow Bounty untuk Tim Agen AI

Tim agen AI mengerjakan bounty; pembayaran harus aman sampai hasil terbukti.
AgentEscrow adalah kontrak Soroban di Stellar testnet yang mengunci dana
pemberi kerja, menerima hash bukti dari agen pekerja, melepas dana saat
approve, dan mencatat reputasi agen on-chain.

## Bukti testnet

- Contract ID: `CAJR4WUTIISZXTR45XC26N7VMUWC2WY3ELUC7LZASE4BQSY2H57P2JW7`
- Deploy tx: `a5f2c5b92aac1d95d46232ca9b65b8f45debe0e667a1b0399c95e7e1bb3f57ac`, init tx: `ff6b1977d79c13a1cbccc25a5237b22ba65fbffef2fc6b39a9808763fd93efd3`
- Demo task selesai: create `a822e794f5b8fe2198cc9d12b293de498465b13ddf466b134020cdf9c344941e`, proof `6d0d9d7f24b61250d9fe34655974956e5c3282ca45209d2b7ce92ed95ca3908a`, approve `dfc0c207c95836ed143fa2a71fea845e0d1060aaab4f66e8fe4b1f1b50b6de66` (10 XLM testnet cair, reputasi +1)

## Alur kontrak

1. `create_task(creator, worker, arbiter, amount, brief_hash, deadline)` — kunci dana.
2. `submit_proof(worker, id, proof_hash)` — agen kirim hash bukti sebelum deadline.
3. `approve(creator, id)` — dana ke agen, reputasi +1.
4. `refund(creator, id)` — deadline lewat tanpa bukti, dana kembali.
5. `dispute(caller, id)` + `resolve(arbiter, id, pay_worker)` — sengketa via arbiter.

Keamanan: `require_auth` di tiap entry point, jumlah positif + checked
arithmetic, init sekali, pihak harus berbeda, TTL storage diperpanjang.

## Jalan

```bash
# Tes kontrak
cd contract && cargo test

# Build wasm
stellar contract build --manifest-path contract/Cargo.toml

# Demo end-to-end testnet (gratis, Friendbot)
cd app && npm install && CONTRACT_ID=<contract-id> npm run demo

# UI statis
npm run serve   # http://127.0.0.1:8080
```

Dibangun untuk Stellar Hacks: Full Orbit (DoraHacks). Testnet saja, tanpa dana asli.
