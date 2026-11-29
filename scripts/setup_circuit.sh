#!/usr/bin/env bash
set -e

DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
CIRCUITS_DIR="$DIR/circuits"
cd "$CIRCUITS_DIR"

echo "=== 1. Compiling Circom circuit ==="
/home/kimani/.cargo/bin/circom multiplier.circom --r1cs --wasm --sym

echo "=== 2. Setting up Powers of Tau (local development ceremony) ==="
npx snarkjs powersoftau new bn128 10 pot10_0000.ptau -v
npx snarkjs powersoftau contribute pot10_0000.ptau pot10_final.ptau --name="Milka Setup" -v -e="milka-random-entropy"
npx snarkjs powersoftau prepare phase2 pot10_final.ptau pot10_final_prepared.ptau -v

echo "=== 3. Groth16 circuit setup and zkey generation ==="
npx snarkjs groth16 setup multiplier.r1cs pot10_final_prepared.ptau multiplier_0000.zkey
npx snarkjs zkey contribute multiplier_0000.zkey multiplier_final.zkey --name="Milka Contributor" -v -e="milka-more-entropy"
npx snarkjs zkey export verification_key multiplier_final.zkey verification_key.json

echo "=== Setup complete! ==="
