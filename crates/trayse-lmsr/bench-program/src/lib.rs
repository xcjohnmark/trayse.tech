//! Compute-unit benchmark for `trayse-lmsr` (phase 1.2.9). Test only.
//!
//! Instruction data (little endian):
//! `[op u8][n u8][outcome u8][0u8][b u64][reserve u64][arg u64][q u64; n]`
//! optionally followed by an expected result
//! `[shares u64][amount u64][new_reserve u64][dust u64]`; when present the
//! program fails with `Custom(1000)` unless its own result is identical, which
//! lets the host test prove SBF results equal native results bit for bit.
//!
//! * op 0: `quote_buy(amount = arg)`
//! * op 1: `quote_sell(shares = arg)`
//! * op 2: `quote_buy_shares(shares = arg)`
//! * op 3: `reserve(q)` only (expected value in the `new_reserve` slot)
//! * op 4: parse only (baseline, to subtract entrypoint overhead)
//!
//! Errors map to `ProgramError::Custom(LmsrError::code())`; malformed data to
//! `InvalidInstructionData`. The program holds no accounts and no funds.

use solana_account_info::AccountInfo;
use solana_program_error::{ProgramError, ProgramResult};
use solana_pubkey::Pubkey;
use trayse_lmsr::{
    quote_buy, quote_buy_shares, quote_sell, reserve, LmsrError, PriceBounds, Quote, MAX_OUTCOMES,
};

solana_program_entrypoint::entrypoint!(process_instruction);

const HEADER: usize = 4 + 8 * 3;
const EXPECTED: usize = 8 * 4;
/// Returned when an expected result is supplied and differs.
pub const MISMATCH: u32 = 1000;

fn read_u64(data: &[u8], at: usize) -> Result<u64, ProgramError> {
    data.get(at..at + 8)
        .and_then(|s| s.try_into().ok())
        .map(u64::from_le_bytes)
        .ok_or(ProgramError::InvalidInstructionData)
}

fn lmsr(e: LmsrError) -> ProgramError {
    ProgramError::Custom(e.code())
}

/// Program entry: decode, run one maths operation, optionally compare.
pub fn process_instruction(
    _program_id: &Pubkey,
    _accounts: &[AccountInfo],
    data: &[u8],
) -> ProgramResult {
    if data.len() < HEADER {
        return Err(ProgramError::InvalidInstructionData);
    }
    let op = data[0];
    let n = data[1] as usize;
    let outcome = data[2] as usize;
    if n == 0 || n > MAX_OUTCOMES {
        return Err(ProgramError::InvalidInstructionData);
    }
    let body = HEADER + 8 * n;
    let check = if data.len() == body + EXPECTED {
        true
    } else if data.len() == body {
        false
    } else {
        return Err(ProgramError::InvalidInstructionData);
    };
    let b = read_u64(data, 4)?;
    let stored_reserve = read_u64(data, 12)?;
    let arg = read_u64(data, 20)?;
    let mut q = [0u64; MAX_OUTCOMES];
    for (j, slot) in q.iter_mut().enumerate().take(n) {
        *slot = read_u64(data, HEADER + 8 * j)?;
    }
    let q = &q[..n];
    let bounds = PriceBounds::DEFAULT;
    let result: Quote = match op {
        0 => quote_buy(q, b, stored_reserve, outcome, arg, &bounds).map_err(lmsr)?,
        1 => quote_sell(q, b, stored_reserve, outcome, arg).map_err(lmsr)?,
        2 => quote_buy_shares(q, b, stored_reserve, outcome, arg, &bounds).map_err(lmsr)?,
        3 => Quote {
            shares: 0,
            amount: 0,
            new_reserve: reserve(q, b).map_err(lmsr)?,
            dust: 0,
        },
        4 => Quote {
            shares: q[0],
            amount: 0,
            new_reserve: 0,
            dust: 0,
        },
        _ => return Err(ProgramError::InvalidInstructionData),
    };
    core::hint::black_box(&result);
    if check {
        let got = [
            result.shares,
            result.amount,
            result.new_reserve,
            result.dust,
        ];
        for (k, value) in got.iter().enumerate() {
            if read_u64(data, body + 8 * k)? != *value {
                return Err(ProgramError::Custom(MISMATCH));
            }
        }
    }
    Ok(())
}
