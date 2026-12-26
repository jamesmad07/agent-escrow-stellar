// Deploy AgentEscrow ke Stellar testnet via JS SDK (stellar CLI tidak
// membaca proxy env di VM ini, Node bisa). Gratis: Friendbot testnet.
import {
  Keypair, Networks, TransactionBuilder, Operation, Address, rpc, BASE_FEE, xdr, scValToNative,
} from "@stellar/stellar-sdk";
import { readFile, writeFile, chmod } from "node:fs/promises";
import { homedir } from "node:os";

const server = new rpc.Server("https://soroban-testnet.stellar.org");
const PASSPHRASE = Networks.TESTNET;
const NATIVE_SAC = "CDLZFC3SYJYDZT7K67VZ75HPJVIEUVNIXF47ZG2FB2RMQQVU2HHGCYSC";

const secretPath = `${homedir()}/.config/stellar-escrow-admin.json`;
let admin;
try {
  const saved = JSON.parse(await readFile(secretPath, "utf8"));
  admin = Keypair.fromSecret(saved.secret);
} catch {
  admin = Keypair.random();
  const fb = await fetch(`https://friendbot.stellar.org/?addr=${admin.publicKey()}`);
  if (!fb.ok) throw new Error(`Friendbot gagal: ${fb.status}`);
  await writeFile(secretPath, JSON.stringify({ publicKey: admin.publicKey(), secret: admin.secret() }));
  await chmod(secretPath, 0o600);
}
console.log("admin:", admin.publicKey());

async function submit(op, label) {
  const account = await server.getAccount(admin.publicKey());
  const tx = new TransactionBuilder(account, { fee: BASE_FEE, networkPassphrase: PASSPHRASE })
    .addOperation(op).setTimeout(60).build();
  const sim = await server.simulateTransaction(tx);
  if (rpc.Api.isSimulationError(sim)) throw new Error(`${label} simulasi: ${sim.error}`);
  const prepared = rpc.assembleTransaction(tx, sim).build();
  prepared.sign(admin);
  const sent = await server.sendTransaction(prepared);
  let result = await server.getTransaction(sent.hash);
  while (result.status === "NOT_FOUND") {
    await new Promise((r) => setTimeout(r, 2000));
    result = await server.getTransaction(sent.hash);
  }
  if (result.status !== "SUCCESS") throw new Error(`${label} gagal: ${result.status}`);
  console.log(`${label}: tx ${sent.hash}`);
  return result;
}

const wasm = await readFile(new URL("../contract/target/wasm32v1-none/release/agent_escrow.wasm", import.meta.url));
const uploaded = await submit(Operation.uploadContractWasm({ wasm }), "upload wasm");
const wasmHash = Buffer.from(scValToNative(uploaded.returnValue));

const created = await submit(
  Operation.createCustomContract({ address: new Address(admin.publicKey()), wasmHash }),
  "create contract",
);
const contractId = Address.fromScVal(created.returnValue).toString();
console.log("contract id:", contractId);

await submit(
  Operation.invokeContractFunction({
    contract: contractId, function: "init",
    args: [new Address(admin.publicKey()).toScVal(), new Address(NATIVE_SAC).toScVal()],
  }),
  "init",
);

await writeFile(new URL("deployment.json", import.meta.url),
  JSON.stringify({ network: "testnet", contract_id: contractId, admin: admin.publicKey(), native_sac: NATIVE_SAC }, null, 2));
console.log("deployment.json tertulis");
