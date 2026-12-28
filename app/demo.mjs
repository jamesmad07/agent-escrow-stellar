// Demo end-to-end AgentEscrow di Stellar testnet (gratis, Friendbot).
// Pakai: CONTRACT_ID=C... node demo.mjs
// Membuat 3 akun testnet sekali pakai, lalu create_task -> submit_proof -> approve.
import {
  Keypair, Networks, TransactionBuilder, Operation, Address, nativeToScVal,
  rpc, BASE_FEE, xdr,
} from "@stellar/stellar-sdk";
import { createHash } from "node:crypto";

const CONTRACT_ID = process.env.CONTRACT_ID;
if (!CONTRACT_ID) { console.error("Set CONTRACT_ID dulu."); process.exit(1); }
const server = new rpc.Server("https://soroban-testnet.stellar.org");
const PASSPHRASE = Networks.TESTNET;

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
  return result;
}

const sha = (s) => createHash("sha256").update(s).digest();
const addr = (kp) => new Address(kp.publicKey()).toScVal();

const [creator, worker, arbiter] = await Promise.all([funded(), funded(), funded()]);
console.log("creator", creator.publicKey());
console.log("worker ", worker.publicKey());
console.log("arbiter", arbiter.publicKey());

const deadline = Math.floor(Date.now() / 1000) + 3600;
const created = await invoke(creator, "create_task", [
  addr(creator), addr(worker), addr(arbiter),
  nativeToScVal(100_000_000n, { type: "i128" }), // 10 XLM testnet
  xdr.ScVal.scvBytes(sha("brief: bangun landing page, repo publik")),
  nativeToScVal(BigInt(deadline), { type: "u64" }),
]);
const taskId = created.returnValue;
console.log("task id:", taskId?.toString());

await invoke(worker, "submit_proof", [
  addr(worker), taskId, xdr.ScVal.scvBytes(sha("proof: commit abc123 + artefak")),
]);
await invoke(creator, "approve", [addr(creator), taskId]);
console.log("Done: 10 testnet XLM paid to the worker, reputation +1 on-chain.");
