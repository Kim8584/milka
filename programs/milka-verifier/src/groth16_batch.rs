use solana_program::{
    alt_bn128::prelude::{
        alt_bn128_addition, alt_bn128_multiplication, alt_bn128_pairing,
        ALT_BN128_ADDITION_OUTPUT_LEN, ALT_BN128_MULTIPLICATION_OUTPUT_LEN,
    },
    program_error::ProgramError,
};
use sha3::{Digest, Keccak256};

pub const G1_LEN: usize = 64;
pub const G2_LEN: usize = 128;
pub const SCALAR_LEN: usize = 32;

// BN254 Fr scalar field order r = 21888242871839275222246405745257275088548364400416034343698204186575808495617
pub const FR_ORDER: [u8; 32] = [
    0x30, 0x64, 0x4e, 0x72, 0xe1, 0x31, 0xa0, 0x29,
    0xb8, 0x50, 0x45, 0xb6, 0x81, 0x81, 0x58, 0x5d,
    0x28, 0x33, 0xe8, 0x48, 0x79, 0xb9, 0x70, 0x91,
    0x43, 0xe1, 0xf5, 0x93, 0xf0, 0x00, 0x00, 0x01,
];

// BN254 base field prime q = 21888242871839275222246405745257275088696311157297823662689037894645226208583
pub const FQ_PRIME: [u8; 32] = [
    0x30, 0x64, 0x4e, 0x72, 0xe1, 0x31, 0xa0, 0x29,
    0xb8, 0x50, 0x45, 0xb6, 0x81, 0x81, 0x58, 0x5d,
    0x97, 0x81, 0x6a, 0x91, 0x68, 0x71, 0xca, 0x8d,
    0x3c, 0x20, 0x8c, 0x16, 0xd8, 0x7c, 0xfd, 0x47,
];

#[derive(Clone, Debug, PartialEq)]
pub struct Proof {
    pub a: [u8; 64],
    pub b: [u8; 128],
    pub c: [u8; 64],
}

#[derive(Clone, Debug)]
pub struct VerificationKey {
    pub alpha_g1: [u8; 64],
    pub beta_g2: [u8; 128],
    pub gamma_g2: [u8; 128],
    pub delta_g2: [u8; 128],
    pub ic: Vec<[u8; 64]>,
}

/// Computes -P for a G1 point (x, y) as (x, q - y)
pub fn negate_g1(point: &[u8; 64]) -> [u8; 64] {
    let mut neg = [0u8; 64];
    neg[0..32].copy_from_slice(&point[0..32]);

    // Check if point is infinity/zero
    if point[0..32] == [0u8; 32] && point[32..64] == [0u8; 32] {
        return neg;
    }

    // y_neg = q - y (big-endian 256-bit subtraction)
    let mut borrow: u16 = 0;
    for i in (0..32).rev() {
        let q_byte = FQ_PRIME[i] as u16;
        let y_byte = point[32 + i] as u16 + borrow;
        if q_byte >= y_byte {
            neg[32 + i] = (q_byte - y_byte) as u8;
            borrow = 0;
        } else {
            neg[32 + i] = (q_byte + 256 - y_byte) as u8;
            borrow = 1;
        }
    }
    neg
}

/// G1 point addition using Solana syscall
pub fn g1_add(p1: &[u8; 64], p2: &[u8; 64]) -> Result<[u8; 64], ProgramError> {
    let mut input = [0u8; 128];
    input[0..64].copy_from_slice(p1);
    input[64..128].copy_from_slice(p2);

    let output = alt_bn128_addition(&input).map_err(|_| ProgramError::Custom(1001))?;
    let mut result = [0u8; 64];
    result.copy_from_slice(&output);
    Ok(result)
}

/// G1 point scalar multiplication using Solana syscall
pub fn g1_scalar_mul(p: &[u8; 64], scalar: &[u8; 32]) -> Result<[u8; 64], ProgramError> {
    let mut input = [0u8; 96];
    input[0..64].copy_from_slice(p);
    input[64..96].copy_from_slice(scalar);

    let output = alt_bn128_multiplication(&input).map_err(|_| ProgramError::Custom(1002))?;
    let mut result = [0u8; 64];
    result.copy_from_slice(&output);
    Ok(result)
}

/// Evaluates L_pub = IC[0] + Σ (w_i * IC[i+1])
pub fn compute_l_pub(
    ic: &[[u8; 64]],
    public_signals: &[[u8; 32]],
) -> Result<[u8; 64], ProgramError> {
    if ic.len() != public_signals.len() + 1 {
        return Err(ProgramError::InvalidArgument);
    }

    let mut acc = ic[0];
    for (i, signal) in public_signals.iter().enumerate() {
        let term = g1_scalar_mul(&ic[i + 1], signal)?;
        acc = g1_add(&acc, &term)?;
    }
    Ok(acc)
}

/// Generates pseudorandom challenge scalars r_1 ... r_N via Fiat-Shamir
pub fn derive_random_scalars(
    proofs: &[Proof],
    signals: &[Vec<[u8; 32]>],
) -> Vec<[u8; 32]> {
    let mut hasher = Keccak256::new();
    for (i, proof) in proofs.iter().enumerate() {
        hasher.update(&proof.a);
        hasher.update(&proof.b);
        hasher.update(&proof.c);
        if let Some(sigs) = signals.get(i) {
            for sig in sigs {
                hasher.update(sig);
            }
        }
    }
    let seed = hasher.finalize();

    let mut scalars = Vec::with_capacity(proofs.len());
    // r_0 is conventionally 1
    let mut r0 = [0u8; 32];
    r0[31] = 1;
    scalars.push(r0);

    for j in 1..proofs.len() {
        let mut r_hasher = Keccak256::new();
        r_hasher.update(&seed);
        r_hasher.update(&(j as u32).to_be_bytes());
        let hash_res = r_hasher.finalize();
        
        let mut r = [0u8; 32];
        r.copy_from_slice(&hash_res);
        // Reduce r modulo Fr scalar field
        // Since Keccak is 256 bits and Fr is ~254 bits, mask top 2 bits or reduce
        r[0] &= 0x1f; // Quick reduction within field bound
        scalars.push(r);
    }
    scalars
}

/// Batch-verifies N Groth16 proofs using the random linear combination technique:
/// Requires only (N + 3) pairings instead of 4N pairings!
/// For 5 proofs: 8 pairings instead of 20 pairings!
pub fn verify_groth16_batch(
    vk: &VerificationKey,
    proofs: &[Proof],
    public_signals: &[Vec<[u8; 32]>],
) -> Result<bool, ProgramError> {
    let n = proofs.len();
    if n == 0 {
        return Ok(true);
    }
    if proofs.len() != public_signals.len() {
        return Err(ProgramError::InvalidArgument);
    }

    // 1. Derive random linear combination scalars r_1 ... r_N
    let r_scalars = derive_random_scalars(proofs, public_signals);

    // 2. Aggregate fixed verification components:
    // Agg_Alpha = (Σ r_j) * alpha_g1
    let mut sum_r = [0u8; 32];
    // Big-endian accumulator for scalars
    for r in &r_scalars {
        let mut carry: u16 = 0;
        for k in (0..32).rev() {
            let res = sum_r[k] as u16 + r[k] as u16 + carry;
            sum_r[k] = (res & 0xff) as u8;
            carry = res >> 8;
        }
    }
    sum_r[0] &= 0x1f; // Keep within BN254 scalar range
    let agg_alpha = g1_scalar_mul(&vk.alpha_g1, &sum_r)?;

    // Agg_L = Σ (r_j * L_pub,j)
    // Agg_C = Σ (r_j * C_j)
    let mut agg_l = [0u8; 64];
    let mut agg_c = [0u8; 64];

    for j in 0..n {
        let l_pub_j = compute_l_pub(&vk.ic, &public_signals[j])?;
        let scaled_l = g1_scalar_mul(&l_pub_j, &r_scalars[j])?;
        let scaled_c = g1_scalar_mul(&proofs[j].c, &r_scalars[j])?;

        if j == 0 {
            agg_l = scaled_l;
            agg_c = scaled_c;
        } else {
            agg_l = g1_add(&agg_l, &scaled_l)?;
            agg_c = g1_add(&agg_c, &scaled_c)?;
        }
    }

    // 3. Assemble pairing input vector:
    // Pairs:
    // ( -r_1 * A_1, B_1 )
    // ...
    // ( -r_N * A_N, B_N )
    // ( Agg_Alpha, Beta )
    // ( Agg_L, Gamma )
    // ( Agg_C, Delta )
    // Total pairs = N + 3
    let num_pairs = n + 3;
    let mut pairing_input = Vec::with_capacity(num_pairs * 192);

    // First N pairs: ( -(r_j * A_j), B_j )
    for j in 0..n {
        let scaled_a = g1_scalar_mul(&proofs[j].a, &r_scalars[j])?;
        let neg_scaled_a = negate_g1(&scaled_a);

        pairing_input.extend_from_slice(&neg_scaled_a);
        pairing_input.extend_from_slice(&proofs[j].b);
    }

    // Fixed pairs
    pairing_input.extend_from_slice(&agg_alpha);
    pairing_input.extend_from_slice(&vk.beta_g2);

    pairing_input.extend_from_slice(&agg_l);
    pairing_input.extend_from_slice(&vk.gamma_g2);

    pairing_input.extend_from_slice(&agg_c);
    pairing_input.extend_from_slice(&vk.delta_g2);

    // 4. Execute single multi-pairing syscall
    let pairing_res = alt_bn128_pairing(&pairing_input)
        .map_err(|_| ProgramError::Custom(1003))?;

    if pairing_res.len() >= 32 && pairing_res[31] == 1 {
        Ok(true)
    } else {
        Ok(false)
    }
}
