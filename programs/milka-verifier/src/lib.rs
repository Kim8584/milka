pub mod groth16_batch;

use groth16_batch::{verify_groth16_batch, Proof, VerificationKey};
use solana_program::{
    account_info::{next_account_info, AccountInfo},
    entrypoint,
    entrypoint::ProgramResult,
    msg,
    program_error::ProgramError,
    pubkey::Pubkey,
};

// Instruction discriminators
pub const INSTRUCTION_VERIFY_BATCH: u8 = 0;

entrypoint!(process_instruction);

pub fn process_instruction(
    program_id: &Pubkey,
    accounts: &[AccountInfo],
    instruction_data: &[u8],
) -> ProgramResult {
    if instruction_data.is_empty() {
        return Err(ProgramError::InvalidInstructionData);
    }

    match instruction_data[0] {
        INSTRUCTION_VERIFY_BATCH => {
            msg!("Milka: Processing verify_groth16_batch CPI");
            process_verify_batch(accounts, &instruction_data[1..])
        }
        _ => Err(ProgramError::InvalidInstructionData),
    }
}

pub fn process_verify_batch(
    accounts: &[AccountInfo],
    data: &[u8],
) -> ProgramResult {
    let account_info_iter = &mut accounts.iter();
    let vk_account = next_account_info(account_info_iter)?;

    // Parse VerificationKey from account data
    let vk_data = vk_account.data.borrow();
    if vk_data.len() < (64 + 128 + 128 + 128 + 4) {
        return Err(ProgramError::InvalidAccountData);
    }

    let mut offset = 0;
    let mut alpha_g1 = [0u8; 64];
    alpha_g1.copy_from_slice(&vk_data[offset..offset + 64]);
    offset += 64;

    let mut beta_g2 = [0u8; 128];
    beta_g2.copy_from_slice(&vk_data[offset..offset + 128]);
    offset += 128;

    let mut gamma_g2 = [0u8; 128];
    gamma_g2.copy_from_slice(&vk_data[offset..offset + 128]);
    offset += 128;

    let mut delta_g2 = [0u8; 128];
    delta_g2.copy_from_slice(&vk_data[offset..offset + 128]);
    offset += 128;

    let ic_len = u32::from_le_bytes(vk_data[offset..offset + 4].try_into().unwrap()) as usize;
    offset += 4;

    let mut ic = Vec::with_capacity(ic_len);
    for _ in 0..ic_len {
        let mut pt = [0u8; 64];
        pt.copy_from_slice(&vk_data[offset..offset + 64]);
        offset += 64;
        ic.push(pt);
    }

    let vk = VerificationKey {
        alpha_g1,
        beta_g2,
        gamma_g2,
        delta_g2,
        ic,
    };

    // Parse proofs and public signals from instruction_data
    // Format:
    // [num_proofs: u8]
    // [signals_per_proof: u8]
    // For each proof: [a: 64B, b: 128B, c: 64B = 256B]
    // For each proof: [signal_1: 32B, ... signal_m: 32B]
    if data.len() < 2 {
        return Err(ProgramError::InvalidInstructionData);
    }

    let num_proofs = data[0] as usize;
    let num_signals = data[1] as usize;
    let mut data_offset = 2;

    let mut proofs = Vec::with_capacity(num_proofs);
    for _ in 0..num_proofs {
        if data.len() < data_offset + 256 {
            return Err(ProgramError::InvalidInstructionData);
        }
        let mut a = [0u8; 64];
        let mut b = [0u8; 128];
        let mut c = [0u8; 64];

        a.copy_from_slice(&data[data_offset..data_offset + 64]);
        data_offset += 64;
        b.copy_from_slice(&data[data_offset..data_offset + 128]);
        data_offset += 128;
        c.copy_from_slice(&data[data_offset..data_offset + 64]);
        data_offset += 64;

        proofs.push(Proof { a, b, c });
    }

    let mut public_signals = Vec::with_capacity(num_proofs);
    for _ in 0..num_proofs {
        let mut sigs = Vec::with_capacity(num_signals);
        for _ in 0..num_signals {
            if data.len() < data_offset + 32 {
                return Err(ProgramError::InvalidInstructionData);
            }
            let mut sig = [0u8; 32];
            sig.copy_from_slice(&data[data_offset..data_offset + 32]);
            data_offset += 32;
            sigs.push(sig);
        }
        public_signals.push(sigs);
    }

    msg!("Milka: Verifying {} batched Groth16 proofs...", num_proofs);
    let valid = verify_groth16_batch(&vk, &proofs, &public_signals)?;

    if valid {
        msg!("Milka: All {} proofs successfully verified!", num_proofs);
        Ok(())
    } else {
        msg!("Milka: Proof verification failed!");
        Err(ProgramError::Custom(1004))
    }
}
