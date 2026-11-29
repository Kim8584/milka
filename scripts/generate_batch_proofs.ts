import * as snarkjs from "snarkjs";
import * as fs from "node:fs";
import * as path from "node:path";
import { formatProofForSolana, formatPublicSignalsForSolana } from "../src/groth16.js";

/**
 * Script to generate 5 valid Groth16 proofs using SnarkJS
 * and package them into a Milka batch verification payload for Solana CPI.
 */
async function main() {
  const circuitsDir = path.resolve("circuits");
  const wasmPath = path.join(circuitsDir, "multiplier_js", "multiplier.wasm");
  const zkeyPath = path.join(circuitsDir, "multiplier_final.zkey");

  if (!fs.existsSync(wasmPath) || !fs.existsSync(zkeyPath)) {
    console.log("Please build circuit first using scripts/setup_circuit.sh");
    return;
  }

  // 5 different input sets to produce 5 distinct valid proofs
  const inputSets = [
    { a: 3, b: 11 },   // c = 33
    { a: 7, b: 13 },   // c = 91
    { a: 5, b: 19 },   // c = 95
    { a: 2, b: 47 },   // c = 94
    { a: 17, b: 23 },  // c = 391
  ];

  const proofs = [];
  const signals = [];

  console.log("Generating 5 Groth16 proofs with SnarkJS...");
  for (let i = 0; i < inputSets.length; i++) {
    const { proof, publicSignals } = await snarkjs.groth16.fullProve(
      inputSets[i],
      wasmPath,
      zkeyPath
    );
    proofs.push(formatProofForSolana(proof));
    signals.push(formatPublicSignalsForSolana(publicSignals));
    console.log(`Proof ${i + 1} generated! Output signal: ${publicSignals[0]}`);
  }

  // Pack the 5 proofs into Milka Batch payload:
  // [num_proofs: 1B] [signals_per_proof: 1B] [5 * (64 + 128 + 64)] [5 * (32)]
  const numProofs = proofs.length;
  const numSignals = signals[0].length;
  const payloadSize = 2 + (numProofs * 256) + (numProofs * numSignals * 32);
  const payload = new Uint8Array(1 + payloadSize);

  payload[0] = 0; // Instruction 0: verify_batch
  payload[1] = numProofs;
  payload[2] = numSignals;

  let offset = 3;
  for (let i = 0; i < numProofs; i++) {
    payload.set(proofs[i].a, offset);
    offset += 64;
    payload.set(proofs[i].b, offset);
    offset += 128;
    payload.set(proofs[i].c, offset);
    offset += 64;
  }

  for (let i = 0; i < numProofs; i++) {
    for (let s = 0; s < numSignals; s++) {
      payload.set(signals[i][s], offset);
      offset += 32;
    }
  }

  const outPath = path.resolve("tests/batch_5_proofs_payload.bin");
  fs.writeFileSync(outPath, Buffer.from(payload));
  console.log(`\nSuccessfully packed 5 Groth16 proofs into ${payload.length} bytes!`);
  console.log(`Saved to: ${outPath}`);
  console.log(`Fits inside Solana 1232-byte MTU: ${payload.length <= 1232 ? "YES ✅" : "NO ❌"}`);
}

main().catch(console.error);
