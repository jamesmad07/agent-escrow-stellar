// Skenario refund + dispute AgentEscrow di Stellar testnet (gratis, Friendbot).
// Pakai: CONTRACT_ID=C... node scenarios.mjs
// Hasil tx ditulis ke scenarios.json untuk bukti di UI/README.
import {
  Keypair, Networks, TransactionBuilder, Operation, Address, nativeToScVal,
  rpc, BASE_FEE, xdr, scValToNative,
} from "@stellar/stellar-sdk";
import { createHash } from "node:crypto";
import { writeFileSync } from "node:fs";

const CONTRACT_ID = process.env.CONTRACT_ID;
if (!CONTRACT_ID) { console.error("Set CONTRACT_ID dulu."); process.exit(1); }
const server = new rpc.Server("https://soroban-testnet.stellar.org");
const PASSPHRASE = Networks.TESTNET;
const out = { contract_id: CONTRACT_ID, network: "testnet", scenarios: {} };

async function funded() {
  const kp = Keypair.random();
  const res = await fetch(`https://friendbot.stellar.org/?addr=${kp.publicKey()}`);
  if (!res.ok) throw new Error(`Friendbot gagal: ${res.status}`);
  return kp;
}

async function invoke(kp, method, args) {
  const account = await server.getAccount(kp.publicKey());
  const tx = new TransactionBuilder(account, { fee: BASE_FEE, networkPassphrase: PASSPHRASE })
    .addOperation(Operation.invokeContractFunction({
      contract: CONTRACT_ID, function: method, args,
    }))
    .setTimeout(60).build();
  const sim = await server.simulateTransaction(tx);
  if (rpc.Api.isSimulationError(sim)) throw new Error(`${method} simulasi: ${sim.error}`);
  const prepared = rpc.assembleTransaction(tx, sim).build();
  prepared.sign(kp);
  const sent = await server.sendTransaction(prepared);
  let result = await server.getTransaction(sent.hash);
  while (result.status === "NOT_FOUND") {
    await new Promise((r) => setTimeout(r, 2000));
    result = await server.getTransaction(sent.hash);
  }
  if (result.status !== "SUCCESS") throw new Error(`${method} gagal: ${result.status}`);
  console.log(`${method}: tx ${sent.hash}`);
  return { hash: sent.hash, returnValue: result.returnValue };
}

async function read(kp, method, args) {
  const account = await server.getAccount(kp.publicKey());
  const tx = new TransactionBuilder(account, { fee: BASE_FEE, networkPassphrase: PASSPHRASE })
    .addOperation(Operation.invokeContractFunction({
      contract: CONTRACT_ID, function: method, args,
    }))
    .setTimeout(60).build();
  const sim = await server.simulateTransaction(tx);
  if (rpc.Api.isSimulationError(sim)) throw new Error(`${method} simulasi: ${sim.error}`);
  return scValToNative(sim.result.retval);
}

const sha = (s) => createHash("sha256").update(s).digest();
const addr = (kp) => new Address(kp.publicKey()).toScVal();
const XLM = 10_000_000n;

async function createTask(creator, worker, arbiter, amountXlm, brief, deadline) {
  const created = await invoke(creator, "create_task", [
    addr(creator), addr(worker), addr(arbiter),
    nativeToScVal(amountXlm * XLM, { type: "i128" }),
    xdr.ScVal.scvBytes(sha(brief)),
    nativeToScVal(BigInt(deadline), { type: "u64" }),
  ]);
  return { ...created, taskId: created.returnValue };
}

// --- Skenario 1: refund setelah deadline tanpa bukti ---
{
  const [creator, worker, arbiter] = await Promise.all([funded(), funded(), funded()]);
  const deadline = Math.floor(Date.now() / 1000) + 25;
  const created = await createTask(creator, worker, arbiter, 1n,
    "brief: tugas yang tidak dikerjakan agen", deadline);
  console.log("refund task id:", scValToNative(created.taskId).toString(),
    "menunggu deadline lewat...");
  await new Promise((r) => setTimeout(r, 35_000));
  const refunded = await invoke(creator, "refund", [addr(creator), created.taskId]);
  const task = await read(creator, "get_task", [created.taskId]);
  out.scenarios.refund = {
    creator: creator.publicKey(), worker: worker.publicKey(), arbiter: arbiter.publicKey(),
    amount_xlm: 1, create_tx: created.hash, refund_tx: refunded.hash,
    final_state: String(task.state),
  };
  console.log("refund final state:", out.scenarios.refund.final_state);
}

// --- Skenario 2: dispute, arbiter membayar pekerja ---
{
  const [creator, worker, arbiter] = await Promise.all([funded(), funded(), funded()]);
  const deadline = Math.floor(Date.now() / 1000) + 3600;
  const created = await createTask(creator, worker, arbiter, 2n,
    "brief: audit kontrak, laporan hash", deadline);
  const proof = await invoke(worker, "submit_proof", [
    addr(worker), created.taskId, xdr.ScVal.scvBytes(sha("proof: laporan audit v1")),
  ]);
  const disputed = await invoke(creator, "dispute", [addr(creator), created.taskId]);
  const resolved = await invoke(arbiter, "resolve", [
    addr(arbiter), created.taskId, nativeToScVal(true),
  ]);
  const task = await read(creator, "get_task", [created.taskId]);
  const reputation = await read(creator, "reputation", [addr(worker)]);
  out.scenarios.dispute_pay_worker = {
    creator: creator.publicKey(), worker: worker.publicKey(), arbiter: arbiter.publicKey(),
    amount_xlm: 2, create_tx: created.hash, proof_tx: proof.hash,
    dispute_tx: disputed.hash, resolve_tx: resolved.hash,
    final_state: String(task.state), worker_reputation: Number(reputation),
  };
  console.log("dispute-pay final state:", out.scenarios.dispute_pay_worker.final_state,
    "reputasi pekerja:", out.scenarios.dispute_pay_worker.worker_reputation);
}

// --- Skenario 3: dispute, arbiter refund ke pemberi kerja ---
{
  const [creator, worker, arbiter] = await Promise.all([funded(), funded(), funded()]);
  const deadline = Math.floor(Date.now() / 1000) + 3600;
  const created = await createTask(creator, worker, arbiter, 3n,
    "brief: landing page sesuai spec", deadline);
  const proof = await invoke(worker, "submit_proof", [
    addr(worker), created.taskId, xdr.ScVal.scvBytes(sha("proof: halaman kosong")),
  ]);
  const disputed = await invoke(worker, "dispute", [addr(worker), created.taskId]);
  const resolved = await invoke(arbiter, "resolve", [
    addr(arbiter), created.taskId, nativeToScVal(false),
  ]);
  const task = await read(creator, "get_task", [created.taskId]);
  const reputation = await read(creator, "reputation", [addr(worker)]);
  out.scenarios.dispute_refund_creator = {
    creator: creator.publicKey(), worker: worker.publicKey(), arbiter: arbiter.publicKey(),
    amount_xlm: 3, create_tx: created.hash, proof_tx: proof.hash,
    dispute_tx: disputed.hash, resolve_tx: resolved.hash,
    final_state: String(task.state), worker_reputation: Number(reputation),
  };
  console.log("dispute-refund final state:", out.scenarios.dispute_refund_creator.final_state,
    "reputasi pekerja:", out.scenarios.dispute_refund_creator.worker_reputation);
}

writeFileSync(new URL("./scenarios.json", import.meta.url),
  JSON.stringify(out, null, 2) + "\n");
console.log("Ditulis ke app/scenarios.json");
