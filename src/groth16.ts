import { Buffer } from "node:buffer";

/**
 * Convert snarkjs Groth16 proof format into Solana byte layout.
 *
 * Solana verification (e.g. via alt_bn128 syscall / solana-bn254) expects
 * big-endian or specific byte arrangements for G1 and G2 curve points.
 */

export interface SnarkJSProof {
  pi_a: string[];
  pi_b: string[][];
  pi_c: string[];
  protocol: string;
  curve: string;
}

export interface SolanaGroth16ProofBytes {
  a: Uint8Array;
  b: Uint8Array;
  c: Uint8Array;
}

/**
 * Parses BigInt or hex/decimal string to 32-byte big-endian Uint8Array.
 */
export function toBytes32BE(value: string | bigint | number): Uint8Array {
  const hex = BigInt(value).toString(16).padStart(64, "0");
  return Uint8Array.from(Buffer.from(hex, "hex"));
}

/**
 * Formats SnarkJS proof (G1 pi_a, G2 pi_b, G1 pi_c) into byte buffers suitable for Solana programs.
 */
export function formatProofForSolana(proof: SnarkJSProof): SolanaGroth16ProofBytes {
  // G1 point A: [x, y]
  const aX = toBytes32BE(proof.pi_a[0]);
  const aY = toBytes32BE(proof.pi_a[1]);
  const a = new Uint8Array(64);
  a.set(aX, 0);
  a.set(aY, 32);

  // G2 point B: [[x1, x2], [y1, y2]] - note snarkjs coordinates inversion
  const bX1 = toBytes32BE(proof.pi_b[0][1]);
  const bX2 = toBytes32BE(proof.pi_b[0][0]);
  const bY1 = toBytes32BE(proof.pi_b[1][1]);
  const bY2 = toBytes32BE(proof.pi_b[1][0]);

  const b = new Uint8Array(128);
  b.set(bX1, 0);
  b.set(bX2, 32);
  b.set(bY1, 64);
  b.set(bY2, 96);

  // G1 point C: [x, y]
  const cX = toBytes32BE(proof.pi_c[0]);
  const cY = toBytes32BE(proof.pi_c[1]);
  const c = new Uint8Array(64);
  c.set(cX, 0);
  c.set(cY, 32);

  return { a, b, c };
}

/**
 * Formats public signals into an array of 32-byte big-endian buffers.
 */
export function formatPublicSignalsForSolana(signals: (string | bigint | number)[]): Uint8Array[] {
  return signals.map((signal) => toBytes32BE(signal));
}

export function packSolanaProofInstruction(
  proofBytes: SolanaGroth16ProofBytes,
  publicSignals: Uint8Array[]
): Uint8Array {
  const signalLen = publicSignals.length * 32;
  const totalLen = 64 + 128 + 64 + signalLen;
  const out = new Uint8Array(totalLen);

  out.set(proofBytes.a, 0);
  out.set(proofBytes.b, 64);
  out.set(proofBytes.c, 192);

  let offset = 256;
  for (const sig of publicSignals) {
    out.set(sig, offset);
    offset += 32;
  }

  return out;
}
