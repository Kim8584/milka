import { Buffer } from "node:buffer";
import {
  Connection,
  Keypair,
  PublicKey,
  SystemProgram,
  TransactionInstruction,
} from "@solana/web3.js";

export const DEFAULT_MILKA_PROGRAM_ID = new PublicKey(
  "11111111111111111111111111111111"
);

export const INSTRUCTION_VERIFY_BATCH = 0;
export const INSTRUCTION_REGISTER_VK = 1;

export interface SnarkJSProof {
  pi_a: string[];
  pi_b: string[][];
  pi_c: string[];
  protocol: string;
  curve: string;
}

export interface SnarkJSVerificationKey {
  vk_alpha_1: string[];
  vk_beta_2: string[][];
  vk_gamma_2: string[][];
  vk_delta_2: string[][];
  IC: string[][];
}

export interface SolanaGroth16ProofBytes {
  a: Uint8Array;
  b: Uint8Array;
  c: Uint8Array;
}

export interface ProofWithSignals {
  proof: SnarkJSProof;
  publicSignals: (string | bigint | number)[];
}

/**
 * Parses BigInt, hex string, or decimal string to 32-byte big-endian Uint8Array.
 */
export function toBytes32BE(value: string | bigint | number): Uint8Array {
  const hex = BigInt(value).toString(16).padStart(64, "0");
  return Uint8Array.from(Buffer.from(hex, "hex"));
}

/**
 * Converts SnarkJS G1 point [x, y] to 64 bytes.
 */
export function formatG1Point(point: string[]): Uint8Array {
  const out = new Uint8Array(64);
  out.set(toBytes32BE(point[0]), 0);
  out.set(toBytes32BE(point[1]), 32);
  return out;
}

/**
 * Converts SnarkJS G2 point [[x1, x2], [y1, y2]] to 128 bytes with inverted coordinates
 * matching Solana alt_bn128 pairing endianness.
 */
export function formatG2Point(point: string[][]): Uint8Array {
  const out = new Uint8Array(128);
  out.set(toBytes32BE(point[0][1]), 0);
  out.set(toBytes32BE(point[0][0]), 32);
  out.set(toBytes32BE(point[1][1]), 64);
  out.set(toBytes32BE(point[1][0]), 96);
  return out;
}

/**
 * Formats SnarkJS proof into Solana Groth16 byte representations.
 */
export function formatProofForSolana(proof: SnarkJSProof): SolanaGroth16ProofBytes {
  return {
    a: formatG1Point(proof.pi_a),
    b: formatG2Point(proof.pi_b),
    c: formatG1Point(proof.pi_c),
  };
}

/**
 * Formats array of public signals into 32-byte big-endian buffers.
 */
export function formatPublicSignalsForSolana(
  signals: (string | bigint | number)[]
): Uint8Array[] {
  return signals.map((s) => toBytes32BE(s));
}

/**
 * Serializes a Verification Key into the byte layout expected by the Milka Solana program.
 */
export function serializeVerificationKey(vk: SnarkJSVerificationKey): Uint8Array {
  const alpha = formatG1Point(vk.vk_alpha_1);
  const beta = formatG2Point(vk.vk_beta_2);
  const gamma = formatG2Point(vk.vk_gamma_2);
  const delta = formatG2Point(vk.vk_delta_2);

  const icCount = vk.IC.length;
  const icBytes = new Uint8Array(icCount * 64);
  for (let i = 0; i < icCount; i++) {
    icBytes.set(formatG1Point(vk.IC[i]), i * 64);
  }

  const totalLen = 64 + 128 + 128 + 128 + 4 + icBytes.length;
  const buffer = new Uint8Array(totalLen);

  let offset = 0;
  buffer.set(alpha, offset);
  offset += 64;
  buffer.set(beta, offset);
  offset += 128;
  buffer.set(gamma, offset);
  offset += 128;
  buffer.set(delta, offset);
  offset += 128;

  // 4-byte little endian IC length
  const lenView = new DataView(buffer.buffer, buffer.byteOffset + offset, 4);
  lenView.setUint32(0, icCount, true);
  offset += 4;

  buffer.set(icBytes, offset);
  return buffer;
}

/**
 * Milka SDK for interacting with Milka ZK Verifier on Solana.
 */
export class MilkaSDK {
  public connection: Connection;
  public payer: Keypair;
  public programId: PublicKey;

  constructor(
    connection: Connection,
    payer: Keypair,
    programId: PublicKey = DEFAULT_MILKA_PROGRAM_ID
  ) {
    this.connection = connection;
    this.payer = payer;
    this.programId = programId;
  }

  /**
   * Derives the PDA address for a circuit's Verification Key account.
   */
  public async deriveVkPda(circuitName: string): Promise<[PublicKey, number]> {
    const seed = Buffer.from(circuitName, "utf8");
    return PublicKey.findProgramAddress(
      [Buffer.from("milka_vk"), seed],
      this.programId
    );
  }

  /**
   * Packs an array of SnarkJS proofs and public signals into Milka batch verification payload.
   */
  public static packBatchPayload(proofsWithSignals: ProofWithSignals[]): Uint8Array {
    const numProofs = proofsWithSignals.length;
    if (numProofs === 0) {
      throw new Error("No proofs provided for batching");
    }

    const numSignals = proofsWithSignals[0].publicSignals.length;
    for (const item of proofsWithSignals) {
      if (item.publicSignals.length !== numSignals) {
        throw new Error("All batched proofs must have the same number of public signals");
      }
    }

    // Format: [discriminator: 1B] [num_proofs: 1B] [signals_per_proof: 1B]
    // [N * 256 bytes proof points] [N * M * 32 bytes public signals]
    const payloadSize = 3 + numProofs * 256 + numProofs * numSignals * 32;
    const payload = new Uint8Array(payloadSize);

    payload[0] = INSTRUCTION_VERIFY_BATCH;
    payload[1] = numProofs;
    payload[2] = numSignals;

    let offset = 3;
    const formattedList = proofsWithSignals.map((p) => ({
      bytes: formatProofForSolana(p.proof),
      sigs: formatPublicSignalsForSolana(p.publicSignals),
    }));

    // Pack proof points (A: 64B, B: 128B, C: 64B = 256B)
    for (const item of formattedList) {
      payload.set(item.bytes.a, offset);
      offset += 64;
      payload.set(item.bytes.b, offset);
      offset += 128;
      payload.set(item.bytes.c, offset);
      offset += 64;
    }

    // Pack public signals
    for (const item of formattedList) {
      for (const sig of item.sigs) {
        payload.set(sig, offset);
        offset += 32;
      }
    }

    return payload;
  }

  /**
   * Builds the Solana TransactionInstruction to verify a batch of proofs directly with Milka.
   */
  public buildVerifyBatchInstruction(
    vkAccount: PublicKey,
    proofsWithSignals: ProofWithSignals[]
  ): TransactionInstruction {
    const payload = MilkaSDK.packBatchPayload(proofsWithSignals);

    return new TransactionInstruction({
      programId: this.programId,
      keys: [
        { pubkey: vkAccount, isSigner: false, isWritable: false },
      ],
      data: Buffer.from(payload),
    });
  }
}
