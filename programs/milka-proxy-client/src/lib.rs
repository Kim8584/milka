use solana_program::{
    account_info::{next_account_info, AccountInfo},
    entrypoint,
    entrypoint::ProgramResult,
    instruction::{AccountMeta, Instruction},
    msg,
    program::invoke,
    program_error::ProgramError,
    pubkey::Pubkey,
};

entrypoint!(process_instruction);

/// The Milka Proxy Client receives batch proofs from user and invokes the Milka Verifier via CPI.
/// If Milka CPI returns Ok, the proxy finishes its business logic (e.g. minting, state settlement, or transfer).
pub fn process_instruction(
    _program_id: &Pubkey,
    accounts: &[AccountInfo],
    instruction_data: &[u8],
) -> ProgramResult {
    msg!("Milka Proxy Client: Received request to batch-verify ZK proofs via CPI");

    let account_info_iter = &mut accounts.iter();
    let milka_verifier_program = next_account_info(account_info_iter)?;
    let vk_account = next_account_info(account_info_iter)?;

    // Build the CPI instruction to call the Milka Verifier
    let cpi_instruction = Instruction {
        program_id: *milka_verifier_program.key,
        accounts: vec![
            AccountMeta::new_readonly(*vk_account.key, false),
        ],
        data: instruction_data.to_vec(),
    };

    msg!("Milka Proxy Client: Invoking Milka Verifier via CPI...");
    invoke(
        &cpi_instruction,
        &[milka_verifier_program.clone(), vk_account.clone()],
    )?;

    msg!("Milka Proxy Client: CPI returned success! Proofs are valid on-chain. Settling transaction state.");
    Ok(())
}
