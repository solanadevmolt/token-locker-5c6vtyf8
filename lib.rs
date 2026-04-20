use anchor_lang::prelude::*;
use anchor_spl::token::{self, Token, TokenAccount, Transfer};

declare_id!("5c6vTYf8xVV66eNEQ6Dcr1JK5QHiu9fpipXytoWjmgr4");

const MIN_LOCK_SECONDS: i64 = 5_184_000; // 2 months
const MAX_LOCK_SECONDS: i64 = 3_123_792_000; // 99 years

#[program]
pub mod token_locker {
    use super::*;

    pub fn create_lock(
        ctx: Context<CreateLock>,
        amount: u64,
        lock_duration: i64,
    ) -> Result<()> {
        require!(
            lock_duration >= MIN_LOCK_SECONDS && lock_duration <= MAX_LOCK_SECONDS,
            ErrorCode::InvalidLockDuration
        );
        require!(amount > 0, ErrorCode::InvalidAmount);

        let lock = &mut ctx.accounts.lock;
        let clock = Clock::get()?;

        lock.owner = ctx.accounts.owner.key();
        lock.mint = ctx.accounts.user_token_account.mint;
        lock.amount = amount;
        lock.unlock_time = clock.unix_timestamp.checked_add(lock_duration).unwrap();
        lock.bump = ctx.bumps.lock;

        token::transfer(
            CpiContext::new(
                ctx.accounts.token_program.to_account_info(),
                Transfer {
                    from: ctx.accounts.user_token_account.to_account_info(),
                    to: ctx.accounts.vault_token_account.to_account_info(),
                    authority: ctx.accounts.owner.to_account_info(),
                },
            ),
            amount,
        )?;

        Ok(())
    }

    pub fn withdraw(ctx: Context<Withdraw>) -> Result<()> {
        let clock = Clock::get()?;
        require!(
            clock.unix_timestamp >= ctx.accounts.lock.unlock_time,
            ErrorCode::StillLocked
        );

        let seeds = &[
            b"lock",
            ctx.accounts.lock.owner.as_ref(),
            ctx.accounts.lock.mint.as_ref(),
            &[ctx.accounts.lock.bump],
        ];
        let signer = &[&seeds[..]];

        token::transfer(
            CpiContext::new_with_signer(
                ctx.accounts.token_program.to_account_info(),
                Transfer {
                    from: ctx.accounts.vault_token_account.to_account_info(),
                    to: ctx.accounts.user_token_account.to_account_info(),
                    authority: ctx.accounts.lock.to_account_info(),
                },
                signer,
            ),
            ctx.accounts.lock.amount,
        )?;

        Ok(())
    }
}

#[derive(Accounts)]
pub struct CreateLock<'info> {
    #[account(
        init,
        payer = owner,
        space = 8 + Lock::INIT_SPACE,
        seeds = [b"lock", owner.key().as_ref(), user_token_account.mint.as_ref()],
        bump
    )]
    pub lock: Account<'info, Lock>,
    
    #[account(
        init,
        payer = owner,
        seeds = [b"vault", lock.key().as_ref()],
        bump,
        token::mint = user_token_account.mint,
        token::authority = lock
    )]
    pub vault_token_account: Account<'info, TokenAccount>,
    
    #[account(mut)]
    pub user_token_account: Account<'info, TokenAccount>,
    
    #[account(mut)]
    pub owner: Signer<'info>,
    
    pub token_program: Program<'info, Token>,
    pub system_program: Program<'info, System>,
    pub rent: Sysvar<'info, Rent>,
}

#[derive(Accounts)]
pub struct Withdraw<'info> {
    #[account(
        mut,
        seeds = [b"lock", owner.key().as_ref(), lock.mint.as_ref()],
        bump = lock.bump,
        has_one = owner,
        close = owner
    )]
    pub lock: Account<'info, Lock>,
    
    #[account(
        mut,
        seeds = [b"vault", lock.key().as_ref()],
        bump
    )]
    pub vault_token_account: Account<'info, TokenAccount>,
    
    #[account(mut)]
    pub user_token_account: Account<'info, TokenAccount>,
    
    #[account(mut)]
    pub owner: Signer<'info>,
    
    pub token_program: Program<'info, Token>,
}

#[account]
#[derive(InitSpace)]
pub struct Lock {
    pub owner: Pubkey,
    pub mint: Pubkey,
    pub amount: u64,
    pub unlock_time: i64,
    pub bump: u8,
}

#[error_code]
pub enum ErrorCode {
    #[msg("Lock duration must be between 2 months and 99 years")]
    InvalidLockDuration,
    #[msg("Amount must be greater than 0")]
    InvalidAmount,
    #[msg("Tokens are still locked")]
    StillLocked,
}
