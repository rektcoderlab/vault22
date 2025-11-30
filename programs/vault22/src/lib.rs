#![allow(unexpected_cfgs)]
use anchor_lang::prelude::*;
use anchor_spl::associated_token::AssociatedToken;
use anchor_spl::token_interface::{Mint, TokenAccount, TokenInterface, TransferChecked, transfer_checked, CloseAccount, close_account};

declare_id!("Fg6PaFpoGXkYsidMpWTK6W2BeZ7FEfcYkg476zPFsLnS");

#[program]
pub mod vault22 {
    use super::*;

    /// Initialize a new subscription vault
    pub fn initialize_subscription(
        ctx: Context<InitializeSubscription>,
        amount_per_cycle: u64,
        interval_seconds: u64,
    ) -> Result<()> {
        // Validate parameters
        require!(amount_per_cycle > 0, ErrorCode::InvalidAmount);
        require!(interval_seconds >= 300, ErrorCode::InvalidInterval); // Minimum 1 day

        let vault = &mut ctx.accounts.vault;
        let clock = Clock::get()?;

        // Initialize vault state
        vault.merchant = ctx.accounts.merchant.key();
        vault.user = ctx.accounts.user.key();
        vault.token_account = ctx.accounts.vault_token_account.key();
        vault.amount_per_cycle = amount_per_cycle;
        vault.interval_seconds = interval_seconds;
        vault.last_payment_at = clock.unix_timestamp;
        vault.created_at = clock.unix_timestamp;
        vault.status = SubscriptionStatus::Active;
        vault.bump = ctx.bumps.vault;

        emit!(VaultInitialized {
            vault: vault.key(),
            user: vault.user,
            merchant: vault.merchant,
            amount_per_cycle,
            interval_seconds,
            timestamp: clock.unix_timestamp,
        });

        Ok(())
    }

    /// Deposit USDC into subscription vault
    pub fn deposit_funds(
        ctx: Context<DepositFunds>,
        amount: u64,
    ) -> Result<()> {
        require!(amount > 0, ErrorCode::InvalidAmount);
        let decimals = ctx.accounts.usdc_mint.decimals;

        // Transfer USDC from user to vault
        transfer_checked(
            CpiContext::new(
                ctx.accounts.token_program.to_account_info(),
                TransferChecked {
                    from: ctx.accounts.user_token_account.to_account_info(),
                    mint: ctx.accounts.usdc_mint.to_account_info(),
                    to: ctx.accounts.vault_token_account.to_account_info(),
                    authority: ctx.accounts.user.to_account_info(),
                },
            ),
            amount,
            decimals,
        )?;

        ctx.accounts.vault_token_account.reload()?;
        let new_balance = ctx.accounts.vault_token_account.amount;

        emit!(FundsDeposited {
            vault: ctx.accounts.vault.key(),
            user: ctx.accounts.user.key(),
            amount,
            new_balance,
            timestamp: Clock::get()?.unix_timestamp,
        });

        Ok(())
    }

    /// Process subscription payment (merchant or authorized processor can call)
    pub fn charge_subscription(
        ctx: Context<ChargeSubscription>,
    ) -> Result<()> {
        let vault = &mut ctx.accounts.vault;
        let clock = Clock::get()?;

        // Check if payment is due
        let time_since_last_payment = clock.unix_timestamp - vault.last_payment_at;
        require!(
            time_since_last_payment >= vault.interval_seconds as i64,
            ErrorCode::PaymentNotDue
        );

        // Check sufficient balance
        require!(
            ctx.accounts.vault_token_account.amount >= vault.amount_per_cycle,
            ErrorCode::InsufficientBalance
        );

        let decimals = ctx.accounts.usdc_mint.decimals;

        // Create PDA signer seeds
        let bump = vault.bump;
        let seeds = &[
            b"subscription_vault",
            vault.user.as_ref(),
            vault.merchant.as_ref(),
            &[bump],
        ];
        let signer_seeds = &[&seeds[..]];

        // Transfer exact amount_per_cycle from vault to merchant
        transfer_checked(
            CpiContext::new_with_signer(
                ctx.accounts.token_program.to_account_info(),
                TransferChecked {
                    from: ctx.accounts.vault_token_account.to_account_info(),
                    mint: ctx.accounts.usdc_mint.to_account_info(),
                    to: ctx.accounts.merchant_token_account.to_account_info(),
                    authority: vault.to_account_info(),
                },
                signer_seeds,
            ),
            vault.amount_per_cycle,
            decimals,
        )?;

        // Update last payment timestamp
        vault.last_payment_at = clock.unix_timestamp;

        ctx.accounts.vault_token_account.reload()?;
        let remaining_balance = ctx.accounts.vault_token_account.amount;

        emit!(PaymentProcessed {
            vault: vault.key(),
            merchant: vault.merchant,
            amount: vault.amount_per_cycle,
            remaining_balance,
            timestamp: clock.unix_timestamp,
        });

        Ok(())
    }

    /// Pause subscription (no automatic payments)
    pub fn pause_subscription(
        ctx: Context<PauseSubscription>,
    ) -> Result<()> {
        let vault = &mut ctx.accounts.vault;

        vault.status = SubscriptionStatus::Paused;

        emit!(SubscriptionPaused {
            vault: vault.key(),
            user: vault.user,
            timestamp: Clock::get()?.unix_timestamp,
        });

        Ok(())
    }

    /// Resume paused subscription
    pub fn resume_subscription(
        ctx: Context<ResumeSubscription>,
    ) -> Result<()> {
        let vault = &mut ctx.accounts.vault;

        vault.status = SubscriptionStatus::Active;

        emit!(SubscriptionResumed {
            vault: vault.key(),
            user: vault.user,
            timestamp: Clock::get()?.unix_timestamp,
        });

        Ok(())
    }

    /// Cancel subscription and return all remaining funds to user
    pub fn cancel_subscription(
        ctx: Context<CancelSubscription>,
    ) -> Result<()> {
        let vault = &mut ctx.accounts.vault;

        let remaining_balance = ctx.accounts.vault_token_account.amount;
        let decimals = ctx.accounts.usdc_mint.decimals;

        let bump = vault.bump;
        let seeds = &[
            b"subscription_vault",
            vault.user.as_ref(),
            vault.merchant.as_ref(),
            &[bump],
        ];
        let signer_seeds = &[&seeds[..]];

        // Transfer remaining balance if any
        if remaining_balance > 0 {
            transfer_checked(
                CpiContext::new_with_signer(
                    ctx.accounts.token_program.to_account_info(),
                    TransferChecked {
                        from: ctx.accounts.vault_token_account.to_account_info(),
                        mint: ctx.accounts.usdc_mint.to_account_info(),
                        to: ctx.accounts.user_token_account.to_account_info(),
                        authority: vault.to_account_info(),
                    },
                    signer_seeds,
                ),
                remaining_balance,
                decimals,
            )?;
        }

        // Close vault token account
        close_account(
            CpiContext::new_with_signer(
                ctx.accounts.token_program.to_account_info(),
                CloseAccount {
                    account: ctx.accounts.vault_token_account.to_account_info(),
                    destination: ctx.accounts.user.to_account_info(), // Rent returned to user
                    authority: vault.to_account_info(),
                },
                signer_seeds,
            ),
        )?;

        vault.status = SubscriptionStatus::Cancelled;

        emit!(SubscriptionCancelled {
            vault: vault.key(),
            user: vault.user,
            refunded_amount: remaining_balance,
            timestamp: Clock::get()?.unix_timestamp,
        });

        Ok(())
    }

    /// Withdraw remaining funds without cancelling subscription
    pub fn withdraw_remaining(
        ctx: Context<WithdrawRemaining>,
        amount: Option<u64>,
    ) -> Result<()> {
        let vault = &ctx.accounts.vault; // vault is now #[account(mut)]

        let vault_balance = ctx.accounts.vault_token_account.amount;
        let withdraw_amount = amount.unwrap_or(vault_balance);

        require!(withdraw_amount > 0, ErrorCode::InvalidAmount);
        require!(
            withdraw_amount <= vault_balance,
            ErrorCode::InsufficientBalance
        );

        let decimals = ctx.accounts.usdc_mint.decimals;

        let bump = vault.bump;
        let seeds = &[
            b"subscription_vault",
            vault.user.as_ref(),
            vault.merchant.as_ref(),
            &[bump],
        ];
        let signer_seeds = &[&seeds[..]];

        transfer_checked(
            CpiContext::new_with_signer(
                ctx.accounts.token_program.to_account_info(),
                TransferChecked {
                    from: ctx.accounts.vault_token_account.to_account_info(),
                    mint: ctx.accounts.usdc_mint.to_account_info(),
                    to: ctx.accounts.user_token_account.to_account_info(),
                    authority: vault.to_account_info(),
                },
                signer_seeds,
            ),
            withdraw_amount,
            decimals,
        )?;

        ctx.accounts.vault_token_account.reload()?;
        let remaining_balance = ctx.accounts.vault_token_account.amount;

        emit!(FundsWithdrawn {
            vault: vault.key(),
            user: vault.user,
            amount: withdraw_amount,
            remaining_balance,
            timestamp: Clock::get()?.unix_timestamp,
        });

        Ok(())
    }

    /// Close vault account and reclaim rent
    pub fn close_vault(
        ctx: Context<CloseVault>,
    ) -> Result<()> {
        // Rent is automatically reclaimed to `user` due to `close = user` on the vault account.

        emit!(VaultClosed {
            vault: ctx.accounts.vault.key(),
            user: ctx.accounts.user.key(),
            timestamp: Clock::get()?.unix_timestamp,
        });

        Ok(())
    }
}

// Account Contexts

#[derive(Accounts)]
#[instruction(amount_per_cycle: u64, interval_seconds: u64)]
pub struct InitializeSubscription<'info> {
    #[account(
        init,
        payer = user,
        space = 8 + SubscriptionVault::INIT_SPACE,
        seeds = [
            b"subscription_vault",
            user.key().as_ref(),
            merchant.key().as_ref()
        ],
        bump
    )]
    pub vault: Account<'info, SubscriptionVault>,

    #[account(mut)]
    pub user: Signer<'info>,

    /// CHECK: Merchant address. Must not be the same as user.
    #[account(
        constraint = merchant.key() != user.key() @ ErrorCode::InvalidMerchant, // Added validation
    )]
    pub merchant: AccountInfo<'info>,

    pub usdc_mint: InterfaceAccount<'info, Mint>,

    #[account(
        init,
        payer = user,
        associated_token::mint = usdc_mint,
        associated_token::authority = vault,
        associated_token::token_program = token_program,
    )]
    pub vault_token_account: InterfaceAccount<'info, TokenAccount>,

    pub token_program: Interface<'info, TokenInterface>,
    pub associated_token_program: Program<'info, AssociatedToken>,
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct DepositFunds<'info> {
    #[account(
        mut,
        seeds = [
            b"subscription_vault",
            vault.user.as_ref(),
            vault.merchant.as_ref()
        ],
        bump = vault.bump,
        constraint = vault.status != SubscriptionStatus::Cancelled @ ErrorCode::VaultCancelled,
    )]
    pub vault: Account<'info, SubscriptionVault>,

    #[account(
        mut,
        constraint = user.key() == vault.user @ ErrorCode::UnauthorizedUser,
    )]
    pub user: Signer<'info>,

    #[account(
        mut,
        associated_token::mint = usdc_mint,
        associated_token::authority = user,
        associated_token::token_program = token_program,
    )]
    pub user_token_account: InterfaceAccount<'info, TokenAccount>,

    #[account(
        mut,
        address = vault.token_account,
    )]
    pub vault_token_account: InterfaceAccount<'info, TokenAccount>,

    pub usdc_mint: InterfaceAccount<'info, Mint>,
    pub token_program: Interface<'info, TokenInterface>,
}

#[derive(Accounts)]
pub struct ChargeSubscription<'info> {
    #[account(
        mut,
        seeds = [
            b"subscription_vault",
            vault.user.as_ref(),
            vault.merchant.as_ref()
        ],
        bump = vault.bump,
        constraint = vault.status == SubscriptionStatus::Active @ ErrorCode::VaultNotActive,
    )]
    pub vault: Account<'info, SubscriptionVault>,

    #[account(
        mut,
        address = vault.token_account,
    )]
    pub vault_token_account: InterfaceAccount<'info, TokenAccount>,

    #[account(
        mut,
        associated_token::mint = usdc_mint,
        associated_token::authority = merchant,
        associated_token::token_program = token_program,
    )]
    pub merchant_token_account: InterfaceAccount<'info, TokenAccount>,

    #[account(
        address = vault.merchant,
        constraint = merchant.key() == vault.merchant @ ErrorCode::UnauthorizedMerchant
    )]
    pub merchant: Signer<'info>,

    pub usdc_mint: InterfaceAccount<'info, Mint>,
    pub token_program: Interface<'info, TokenInterface>,
}

#[derive(Accounts)]
pub struct PauseSubscription<'info> {
    #[account(
        mut,
        seeds = [
            b"subscription_vault",
            vault.user.as_ref(),
            vault.merchant.as_ref()
        ],
        bump = vault.bump,
        constraint = vault.status == SubscriptionStatus::Active @ ErrorCode::VaultNotActive,
    )]
    pub vault: Account<'info, SubscriptionVault>,

    #[account(
        constraint = user.key() == vault.user @ ErrorCode::UnauthorizedUser,
    )]
    pub user: Signer<'info>,
}

#[derive(Accounts)]
pub struct ResumeSubscription<'info> {
    #[account(
        mut,
        seeds = [
            b"subscription_vault",
            vault.user.as_ref(),
            vault.merchant.as_ref()
        ],
        bump = vault.bump,
        constraint = vault.status == SubscriptionStatus::Paused @ ErrorCode::VaultNotPaused,
    )]
    pub vault: Account<'info, SubscriptionVault>,

    #[account(
        constraint = user.key() == vault.user @ ErrorCode::UnauthorizedUser,
    )]
    pub user: Signer<'info>,
}

#[derive(Accounts)]
pub struct CancelSubscription<'info> {
    #[account(
        mut,
        seeds = [
            b"subscription_vault",
            vault.user.as_ref(),
            vault.merchant.as_ref()
        ],
        bump = vault.bump,
        constraint = vault.status != SubscriptionStatus::Cancelled @ ErrorCode::AlreadyCancelled,
    )]
    pub vault: Account<'info, SubscriptionVault>,

    #[account(
        mut,
        constraint = user.key() == vault.user @ ErrorCode::UnauthorizedUser,
    )]
    pub user: Signer<'info>,

    #[account(
        mut,
        address = vault.token_account,
    )]
    pub vault_token_account: InterfaceAccount<'info, TokenAccount>,

    #[account(
        mut,
        associated_token::mint = usdc_mint,
        associated_token::authority = user,
        associated_token::token_program = token_program,
    )]
    pub user_token_account: InterfaceAccount<'info, TokenAccount>,

    pub usdc_mint: InterfaceAccount<'info, Mint>,
    pub token_program: Interface<'info, TokenInterface>,
}

#[derive(Accounts)]
pub struct WithdrawRemaining<'info> {
    #[account(
        mut, // Added mut here for consistency with PDA signer seed derivation
        seeds = [
            b"subscription_vault",
            vault.user.as_ref(),
            vault.merchant.as_ref()
        ],
        bump = vault.bump,
        constraint = vault.status != SubscriptionStatus::Cancelled @ ErrorCode::VaultCancelled,
    )]
    pub vault: Account<'info, SubscriptionVault>,

    #[account(
        mut,
        constraint = user.key() == vault.user @ ErrorCode::UnauthorizedUser,
    )]
    pub user: Signer<'info>,

    #[account(
        mut,
        address = vault.token_account,
    )]
    pub vault_token_account: InterfaceAccount<'info, TokenAccount>,

    #[account(
        mut,
        associated_token::mint = usdc_mint,
        associated_token::authority = user,
        associated_token::token_program = token_program,
    )]
    pub user_token_account: InterfaceAccount<'info, TokenAccount>,

    pub usdc_mint: InterfaceAccount<'info, Mint>,
    pub token_program: Interface<'info, TokenInterface>,
}

#[derive(Accounts)]
pub struct CloseVault<'info> {
    #[account(
        mut,
        seeds = [
            b"subscription_vault",
            vault.user.as_ref(),
            vault.merchant.as_ref()
        ],
        bump = vault.bump,
        constraint = vault.status == SubscriptionStatus::Cancelled @ ErrorCode::VaultNotCancelled, // This constraint ensures it's only closed if cancelled.
        close = user, // Rent goes to the user.
    )]
    pub vault: Account<'info, SubscriptionVault>,

    #[account(
        mut,
        constraint = user.key() == vault.user @ ErrorCode::UnauthorizedUser,
    )]
    pub user: Signer<'info>,
}

// State

#[account]
#[derive(InitSpace)]
pub struct SubscriptionVault {
    /// Merchant's wallet address (payment recipient)
    pub merchant: Pubkey,
    
    /// User's wallet address (subscription owner)
    pub user: Pubkey,
    
    /// Token-2022 account holding USDC
    pub token_account: Pubkey,
    
    /// Amount to charge per payment cycle
    pub amount_per_cycle: u64,
    
    /// Payment interval in seconds
    pub interval_seconds: u64,
    
    /// Unix timestamp of last successful payment
    pub last_payment_at: i64,
    
    /// Unix timestamp when vault was created
    pub created_at: i64,
    
    /// Current subscription status
    pub status: SubscriptionStatus,
    
    /// PDA bump seed
    pub bump: u8,
}

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, PartialEq, Eq, InitSpace)]
pub enum SubscriptionStatus {
    Active,
    Paused,
    Cancelled,
}

// ============================================================================
// Events
// ============================================================================

#[event]
pub struct VaultInitialized {
    pub vault: Pubkey,
    pub user: Pubkey,
    pub merchant: Pubkey,
    pub amount_per_cycle: u64,
    pub interval_seconds: u64,
    pub timestamp: i64,
}

#[event]
pub struct FundsDeposited {
    pub vault: Pubkey,
    pub user: Pubkey,
    pub amount: u64,
    pub new_balance: u64,
    pub timestamp: i64,
}

#[event]
pub struct PaymentProcessed {
    pub vault: Pubkey,
    pub merchant: Pubkey,
    pub amount: u64,
    pub remaining_balance: u64,
    pub timestamp: i64,
}

#[event]
pub struct SubscriptionPaused {
    pub vault: Pubkey,
    pub user: Pubkey,
    pub timestamp: i64,
}

#[event]
pub struct SubscriptionResumed {
    pub vault: Pubkey,
    pub user: Pubkey,
    pub timestamp: i64,
}

#[event]
pub struct SubscriptionCancelled {
    pub vault: Pubkey,
    pub user: Pubkey,
    pub refunded_amount: u64,
    pub timestamp: i64,
}

#[event]
pub struct FundsWithdrawn {
    pub vault: Pubkey,
    pub user: Pubkey,
    pub amount: u64,
    pub remaining_balance: u64,
    pub timestamp: i64,
}

#[event]
pub struct VaultClosed {
    pub vault: Pubkey,
    pub user: Pubkey,
    pub timestamp: i64,
}

// Error Codes

#[error_code]
pub enum ErrorCode {
    #[msg("Vault is already cancelled")]
    AlreadyCancelled,
    
    #[msg("Vault is not active")]
    VaultNotActive,
    
    #[msg("Vault is not paused")]
    VaultNotPaused,
    
    #[msg("Vault is not cancelled")]
    VaultNotCancelled,
    
    #[msg("Vault is cancelled")]
    VaultCancelled,
    
    #[msg("Unauthorized user")]
    UnauthorizedUser,
    
    #[msg("Unauthorized merchant")]
    UnauthorizedMerchant,
    
    #[msg("Payment not yet due")]
    PaymentNotDue,
    
    #[msg("Insufficient vault balance")]
    InsufficientBalance,
    
    #[msg("Invalid amount (must be > 0)")]
    InvalidAmount,
    
    #[msg("Invalid interval (minimum 5 minutes / 300 seconds)")]
    InvalidInterval,
    
    #[msg("Invalid merchant. Merchant cannot be the user.")]
    InvalidMerchant,
}
