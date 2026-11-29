# Pairing Economics, Compute Mechanics, and the MTU Solution

This document breaks down the low-level compute dynamics of the BN254 bilinear pairing on Solana, how the runtime handles multi-pairings, how Milka abstracts and extends this efficiency, and how Solana's stateless memory model allows transactions to bypass the 1,232-byte MTU limit.

---

## 1. Anatomy of a Bilinear Pairing: Miller Loops vs. Final Exponentiation

Every pairing evaluation $e(P, Q)$ on the BN254 (alt_bn128) elliptic curve consists of two distinct mathematical phases:

1. **The Miller Loop**: Evaluates line functions along the curve to accumulate points from group $G_1$ and group $G_2$ into the target extension field $\mathbb{F}_{q^{12}}$.
2. **The Final Exponentiation**: Takes the output of the Miller loop and raises it to an astronomically large power:
   $$\lambda = \frac{q^{12} - 1}{r}$$
   This step projects the element into the $r$-th roots of unity, guaranteeing bilinearity.

In terms of computational complexity, **the Final Exponentiation is the heaviest single operation**, consuming roughly 60% to 70% of the entire pairing execution.

### The Solana Runtime Multi-Pairing Optimization

The Solana runtime provides the native syscall `sol_alt_bn128_pairing`. Its compute fee structure reflects this split:

- **Base Cost (One Final Exponentiation)**: 102,000 Compute Units (CUs)
- **Per-Pair Cost (One Miller Loop)**: 34,000 Compute Units (CUs)

$$\text{Pairing CU Cost} = 102{,}000 + (K \times 34{,}000)$$

where $K$ is the number of pairs passed into the syscall.

Solana deserves credit for this architectural design: rather than requiring a separate Final Exponentiation for every pair, the validator evaluates $K$ Miller loops, multiplies their results in $\mathbb{F}_{q^{12}}$, and runs **only a single Final Exponentiation** over the product. 

This abstracts the complex extension-field arithmetic from the developer. Milka mimics and extends this exact philosophy: **we take the underlying cryptographic mechanics and abstract them into a developer-facing interface where the complex math disappears.**

---

## 2. Groth16 Verification Costs: The Multiplicative Bottleneck

A single Groth16 proof requires evaluating 4 pairings:

$$e(-A, B) \cdot e(\alpha, \beta) \cdot e(L_{pub}, \gamma) \cdot e(C, \delta) \stackrel{?}{=} 1$$

Using Solana's cost model:

$$\text{Single Proof Pairing Cost} = 102{,}000 + (4 \times 34{,}000) = 238{,}000\text{ CUs}$$

Adding instruction parsing, coordinate handling, and public input multiscalar multiplication (MSM) brings a realistic single-proof verification to **~280,000 CUs**.

### The Breakdown at 5 Proofs (Without Milka)

When an application verifies 5 independent proofs (e.g., a batch of 5 private transfers or 5 simultaneous game moves), naive verification requires repeating the 4 pairings for each proof:

$$\text{Total Pairs} = 5 \times 4 = 20\text{ pairs}$$

If submitted across separate invocations, the base cost of the Final Exponentiation is repeated:

$$\text{Syscall CUs} = 5 \times 238{,}000 = 1{,}190{,}000\text{ CUs}$$

When combined with the per-proof public input scalar multiplications (~45,000 CUs each):

$$\text{Total Compute Cost} = 1{,}190{,}000 + (5 \times 45{,}000) = \mathbf{1{,}415{,}000\text{ CUs}}$$

Because Solana imposes a hard ceiling of **1,400,000 CUs per transaction**, verifying 5 proofs individually exceeds the maximum transaction budget and fails.

---

## 3. The Milka Linear Model: Scaling at $N + 3$

Milka uses a random linear combination over BN254 scalar fields to aggregate common verification key elements. Instead of $4N$ pairings, Milka requires only **$N + 3$ pairings**:

- $N$ dynamic pairs: $(-r_j A_j, B_j)$ for $j \in \{1 \dots N\}$
- 1 shared fixed pair: $(\sum r_j \alpha, \beta)$
- 1 shared public input pair: $(\sum r_j L_{pub,j}, \gamma)$
- 1 shared proof-C pair: $(\sum r_j C_j, \delta)$

### Compute Math for 5 Proofs with Milka:

For $N = 5$, the number of pairs is $5 + 3 = 8$ pairs.

$$\text{Syscall Cost} = 102{,}000 + (8 \times 34{,}000) = 374{,}000\text{ CUs}$$

Curve operations (scaling $A_j$, $C_j$, and $L_{pub,j}$ via `sol_alt_bn128_group_op`):

$$\text{Curve Math} = 5 \times 42{,}000\text{ CUs} \approx 210{,}000\text{ CUs}$$

$$\text{Total Compute Cost} = 374{,}000 + 210{,}000 = \mathbf{584{,}000\text{ CUs}}$$

A workload that previously crashed the runtime at 1,415,000 CUs is executed atomically within **584,000 CUs** (~58.5% reduction).

---

## 4. The 12-Proof Comparison: The Multi-Transaction Problem

Consider a protocol that needs to verify 12 proofs (such as an aggregated rollup batch or a multi-player settlement).

### Without Milka:
Because a single transaction can fit at most 4 individual proofs before exhausting the 1.4M CU limit, verifying 12 proofs requires **at least 3 to 4 separate transactions**:
- **Transaction 1 (4 proofs):** ~1,130,000 CUs
- **Transaction 2 (4 proofs):** ~1,130,000 CUs
- **Transaction 3 (4 proofs):** ~1,130,000 CUs
- **Total Pairings:** $12 \times 4 = 48\text{ pairings}$
- **Total Compute Expended:** $> 3{,}390{,}000\text{ CUs}$
- **Transaction Fees:** 3x baseline fees, multiple block latencies, and loss of atomic settlement (if transaction 3 fails, the prior state updates are already finalized).

### With Milka:
For $N = 12$, the number of pairings is $12 + 3 = 15$ pairs.

$$\text{Syscall Cost} = 102{,}000 + (15 \times 34{,}000) = 612{,}000\text{ CUs}$$

$$\text{Curve Math} \approx 504{,}000\text{ CUs}$$

$$\text{Total Compute Cost} \approx \mathbf{1{,}116{,}000\text{ CUs}}$$

All 12 proofs are verified **inside a single transaction**, under the 1.4M CU limit, in one atomic block execution.

---

## 5. Comprehensive Compute Comparison Table

| Metric | 1 Proof | 3 Proofs | 5 Proofs | 12 Proofs |
| :--- | :---: | :---: | :---: | :---: |
| **Standard Pairings** | 4 | 12 | 20 | 48 |
| **Milka Batched Pairings** | 4 | 6 | 8 | 15 |
| **Standard CUs** | ~283,000 | ~850,000 | 1,415,000 (FAILS) | > 3,390,000 (Requires 3+ txs) |
| **Milka CUs** | ~283,000 | ~435,000 | ~584,000 | ~1,116,000 |
| **Single Tx Viability (Standard)** | Yes | Yes | No (Exceeds 1.4M CU) | No (Split across 3+ txs) |
| **Single Tx Viability (Milka)** | Yes | Yes | Yes (Atomic) | Yes (Atomic) |
| **Compute Savings** | 0% | 48.8% | 58.7% | 67.1% |

---

## 6. The Argument Cost and the MTU Solution

Even when compute is solved, high-throughput verification on Solana faces a physical network limit: **the 1,232-byte MTU packet limit**.

### The MTU Constraint
On Solana, a transaction payload cannot exceed 1,232 bytes (derived from the IPv6 Maximum Transmission Unit).

Every uncompressed Groth16 proof requires:
- Point $A \in G_1$: 64 bytes
- Point $B \in G_2$: 128 bytes
- Point $C \in G_1$: 64 bytes
- Total per proof: **256 bytes**

Adding 1 public signal (32 bytes) yields 288 bytes per proof.
- 4 proofs: $4 \times 288 = 1{,}152\text{ bytes}$ (fits within packet limit)
- 5 proofs: $5 \times 288 = 1{,}440\text{ bytes}$ (exceeds the 1,232-byte MTU)

### The Stateless Memory Advantage: Streaming Buffer Accounts

On blockchains with stateful contracts like Ethereum, writing arbitrary byte arguments into storage is prohibitively expensive because `SSTORE` operations burn non-refundable gas.

On Solana, programs are stateless, and account storage is separated into dedicated data records. This allows Milka to employ a buffer pattern:

1. **Step 1 (Streaming Chunks):** The client streams proofs in chunks of 4 directly into a temporary scratchpad account buffer.
2. **Step 2 (Zero-Copy Execution):** The verification instruction loads the scratchpad account. Because accounts can hold up to 10 MB of data, the 1,232-byte MTU limit no longer applies to the proofs.
3. **Step 3 (Reclaim Rent):** Once the batch verification is executed, the scratchpad account is closed, and **100% of the rent lamports are refunded** back to the caller.

This decoupling of execution from memory allows Milka to scale verification to 12 or more proofs without being constrained by network packet sizes.
