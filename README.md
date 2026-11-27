# Milka 🍫

**Milka** is a toolkit bridging [SnarkJS](https://github.com/iden3/snarkjs) zk-SNARKs and [Solana](https://solana.com/).

It helps developers:
- Generate Groth16 proofs using Circom and SnarkJS.
- Transform SnarkJS proof outputs (`pi_a`, `pi_b`, `pi_c`) and public signals into Solana-compatible byte layouts (Alt_bn128 / BN254).
- Pack proof verification instructions for on-chain Solana programs (e.g. Light Protocol, Anchor programs, or custom Groth16 verifiers).

## Project Structure

```
milka/
├── src/
│   ├── groth16.ts     # Proof & public signal byte formatting for Solana
│   └── index.ts        # Library entry point
├── circuits/           # Circom circuit sources (optional)
├── package.json
├── tsconfig.json
└── README.md
```

## Getting Started

### Build
```bash
npm run build
```

### Usage
```typescript
import { formatProofForSolana, formatPublicSignalsForSolana, packSolanaProofInstruction } from "milka";
import * as snarkjs from "snarkjs";

// Generate proof with snarkjs
const { proof, publicSignals } = await snarkjs.groth16.fullProve(
  input,
  "circuit.wasm",
  "circuit_final.zkey"
);

// Format for Solana
const solanaProof = formatProofForSolana(proof);
const solanaSignals = formatPublicSignalsForSolana(publicSignals);
const instructionData = packSolanaProofInstruction(solanaProof, solanaSignals);
```
