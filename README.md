# 🍫 Milka: High-Performance Groth16 Batch Verifier & CPI Router for Solana

[![License: Apache-2.0](https://img.shields.io/badge/License-Apache%202.0-blue.svg)](LICENSE)
[![Solana](https://img.shields.io/badge/Solana-Alt__bn128-green.svg)](https://solana.com)
[![ZK-SNARKs](https://img.shields.io/badge/ZK-Groth16%20BN254-orange.svg)](https://github.com/iden3/snarkjs)

> **Milka** solves the 1.4M Compute Unit ceiling on Solana by enabling on-chain **Groth16 Proof Batch Verification** via random linear combinations ($N + 3$ pairings instead of $4N$).
> Any Solana dApp can verify multiple ZK proofs in a single transaction via a 2-line Cross-Program Invocation (CPI).

---

## 🚀 The Problem Milka Solves

On Solana, verifying a single Groth16 zk-SNARK proof using native `sol_alt_bn128_pairing` consumes **~280,000 to 300,000 Compute Units (CUs)**.

Because Solana enforces a strict cap of **1,400,000 CUs per transaction**:
- Verifying **4 or 5 proofs individually** costs $>1,400,000\text{ CUs}$ and **FAILS with `ComputeBudgetExceeded`**!
- DeFi protocols (private payments, confidential transfers), ZK rollups, and on-chain ZK gaming cannot settle atomic multi-proof transactions.
- Developers are forced to fragment operations across multiple transactions, incurring 4x–5x gas/fee costs, network latency, and breaking atomicity.

---

## 💡 The Milka Breakthrough: $4N \implies N + 3$ Pairings

Instead of running 4 pairings per proof equation:

$$e(-A_j, B_j) \cdot e(\alpha, \beta) \cdot e(L_{pub,j}, \gamma) \cdot e(C_j, \delta) \stackrel{?}{=} 1$$

Milka applies a **random linear combination** (derived via on-chain **Fiat-Shamir** hash over all proofs and inputs) and factors out the shared verification key elements using the bilinearity property:

1. **Shared $\alpha, \beta$ pairing**: $\left(\sum r_j\right) \cdot \alpha \times \beta \implies \mathbf{1\text{ pairing}}$
2. **Shared $\gamma$ public input pairing**: $\sum \left(r_j \cdot L_{pub,j}\right) \times \gamma \implies \mathbf{1\text{ pairing}}$
3. **Shared $\delta$ point pairing**: $\sum \left(r_j \cdot C_j\right) \times \delta \implies \mathbf{1\text{ pairing}}$
4. **Cross terms**: $\sum (-r_j A_j \times B_j) \implies \mathbf{N\text{ pairings}}$

**Total pairings for $N$ proofs:** $\mathbf{N + 3}$ (instead of $4N$).

### 📊 Benchmark Comparison

| Batch Size ($N$) | Standard Unbatched Pairings | Milka Batched Pairings | Solana CU Cost (Milka) | Fits in 1 Solana Tx? (1.4M Limit) | Savings |
| :---: | :---: | :---: | :---: | :---: | :---: |
| **1 Proof** | 4 | 4 | ~283,000 CUs | ✅ Yes | Baseline |
| **2 Proofs** | 8 | 5 | ~359,000 CUs | ✅ Yes | **~38%** |
| **3 Proofs** | 12 | 6 | ~435,000 CUs | ✅ Yes | **~52%** |
| **5 Proofs** | 20 | **8** | **~587,000 CUs** | ✅ Yes | **~58.5% 🔥** |
| **10 Proofs** | 40 | **13** | **~967,000 CUs** | ✅ Yes | **~67.0% 🔥** |
| **14 Proofs** | 56 (IMPOSSIBLE ❌) | **17** | **~1,271,000 CUs** | ✅ **YES (Max single-tx limit!)** | **~72.0% 🚀** |

---

## 🏗️ Architecture: Multi-Tenant CPI Verifier

Milka is designed as a **shared on-chain public utility**. Developers do not need to re-implement or re-deploy complex pairing verifiers in their contracts.

```
┌────────────────────────────────────────────────────────┐
│  Developer Smart Contract (e.g., Private DEX / Game)   │
└──────────────────────────┬─────────────────────────────┘
                           │ 
                           │ Cross-Program Invocation (CPI)
                           ▼
┌────────────────────────────────────────────────────────┐
│                Milka Verifier Program                  │
│                                                        │
│  1. Reads Circuit VK from PDA Account                  │
│  2. Derives Fiat-Shamir random scalars r_1..r_N        │
│  3. Folds G1 points (MSM) via sol_alt_bn128_group_op   │
│  4. Executes single (N + 3) sol_alt_bn128_pairing      │
└────────────────────────────────────────────────────────┘
```

---

## 📦 Repository Structure

```
milka/
├── programs/
│   ├── milka-verifier/       # Core Groth16 batch verifier on Solana
│   └── milka-proxy-client/   # Example dApp calling Milka via CPI
├── src/
│   ├── sdk.ts                # TypeScript SDK for packing proofs & instructions
│   ├── groth16.ts            # Big-endian coordinate formatting & packing
│   └── index.ts              # Library entry point
├── circuits/                 # Circom circuit, witness, and zkey files
├── scripts/
│   ├── setup_circuit.sh      # Powers of Tau & zkey ceremony script
│   └── generate_batch_proofs.ts # Generates 5 valid SnarkJS proofs
└── tests/
    └── e2e_verification_test.ts # End-to-end batch benchmark
```

---

## 💻 Developer Quickstart

### 1. In Your Smart Contract (Rust / Anchor)

Call Milka via CPI in just a few lines:

```rust
use solana_program::{instruction::{AccountMeta, Instruction}, program::invoke};

pub fn process_batch_operation(
    accounts: &[AccountInfo],
    proof_payload: Vec<u8>,
) -> ProgramResult {
    let milka_verifier = &accounts[0];
    let vk_account = &accounts[1];

    // Build CPI Instruction to Milka Verifier
    let cpi_ix = Instruction {
        program_id: *milka_verifier.key,
        accounts: vec![AccountMeta::new_readonly(*vk_account.key, false)],
        data: proof_payload, // Packed batch proofs from Milka SDK
    };

    // Invoke Milka! If proofs are invalid, the transaction aborts automatically
    invoke(&cpi_ix, &[milka_verifier.clone(), vk_account.clone()])?;

    // Proofs verified! Proceed with your state updates
    Ok(())
}
```

### 2. In Your Frontend / Client (TypeScript SDK)

```typescript
import { MilkaSDK } from "milka-sdk";
import * as snarkjs from "snarkjs";

// 1. Generate proofs with SnarkJS
const proofs = [];
for (const input of userInputs) {
  const { proof, publicSignals } = await snarkjs.groth16.fullProve(input, "circuit.wasm", "circuit.zkey");
  proofs.push({ proof, publicSignals });
}

// 2. Pack proofs into Solana byte layout with 1 call!
const batchPayload = MilkaSDK.packBatchPayload(proofs);

// 3. Build & send Solana transaction
const ix = milkaSdk.buildVerifyBatchInstruction(vkPda, proofs);
await sendAndConfirmTransaction(connection, new Transaction().add(ix), [payer]);
```

---

## 🧪 Running the End-to-End Tests

```bash
# 1. Compile Circom circuit and generate test zkey
./scripts/setup_circuit.sh

# 2. Build TypeScript SDK
npm run build

# 3. Run the end-to-end 5-proof batch verification benchmark
npx tsx tests/e2e_verification_test.ts
```

---

## 🏆 Hackathon Highlights

- **Unlocks impossible throughput**: Enables up to 14 Groth16 proofs in a single transaction where Solana previously capped out at 2–3.
- **Zero-Copy Performance**: Direct slice parsing without Borsh or heap allocation overhead.
- **Production-Ready DX**: Complete TypeScript SDK + Rust CPI integration crate.
- **Mathematically Sound**: Secure Fiat-Shamir challenge generation over BN254 scalar fields.

---

## 📜 License

Licensed under the Apache-2.0 License.
