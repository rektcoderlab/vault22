# Subflow - Solana Subscription Manager

A decentralized subscription payment system built on Solana using Token Extensions (Token-2022) with Transfer Hooks support.

## Features

- **Token-2022 USDC Integration**: Native support for Token-2022 with Transfer Hooks
- **PDA-Controlled Vaults**: Secure subscription vaults managed by Program Derived Addresses
- **Flexible Subscriptions**: Configurable payment amounts and intervals (minimum 5 minutes)
- **Automatic Payments**: Merchant or system can trigger payments after interval
- **Real-time Balance Tracking**: Query vault balances directly from token accounts
- **User Control**: Pause, resume, or cancel subscriptions at any time
- **Partial Withdrawals**: Withdraw funds without cancelling subscription
- **Security First**: Multiple validation layers and access controls

## Subscription Lifecycle

1. **Create Subscription**: Initialize vault with merchant and payment details
2. **Deposit Funds**: User deposits USDC (e.g., 6 months prepayment)
3. **Automatic Payments**: System charges specified amount every interval (e.g., 30 days)
4. **Cancel & Withdraw**: User cancels and receives remaining balance

## Architecture

### Smart Contract (Solana Program)

Built with Anchor Framework

#### Instructions

1. **initialize_subscription**: Create new subscription vault
   - Creates PDA vault account
   - Initializes Token-2022 token account
   - Sets subscription parameters (amount, interval)

2. **deposit_funds**: Add USDC to vault
   - Validates user ownership
   - Transfers USDC to vault token account
   - Emits deposit event

3. **charge_subscription**: Process periodic payment
   - Enforces time-based payment intervals
   - Validates sufficient balance
   - Transfers exact amount to merchant
   - Updates last payment timestamp

4. **pause_subscription**: Temporarily stop payments
   - User-controlled pause
   - Can still deposit during pause
   - Resume anytime

5. **resume_subscription**: Reactivate paused subscription

6. **cancel_subscription**: Close vault and refund
   - Returns all remaining USDC to user
   - Closes vault and token accounts
   - Returns rent to user

7. **withdraw_remaining**: Partial withdrawal
   - Withdraw specific amount or full balance
   - Subscription remains active

### State Structure

```rust
pub struct SubscriptionVault {
    pub merchant: Pubkey,           // Payment recipient
    pub user: Pubkey,               // Subscription owner
    pub token_account: Pubkey,      // Token-2022 USDC account
    pub amount_per_cycle: u64,      // Payment amount (smallest units)
    pub interval_seconds: u64,      // Payment interval (min 1 day)
    pub last_payment_at: i64,       // Last payment timestamp
    pub created_at: i64,            // Vault creation timestamp
    pub status: SubscriptionStatus, // Active/Paused/Cancelled
    pub bump: u8,                   // PDA bump seed
}

pub enum SubscriptionStatus {
    Active,
    Paused,
    Cancelled,
}
```

## Security Features

### Access Control
- **PDA Seeds**: Vault derived from user + merchant pubkeys
- **Owner Validation**: All user operations verify ownership
- **Signature Requirements**: Enforced signer validation

### Amount Protection
- **Exact Transfer**: Only transfers `amount_per_cycle`, no more
- **Balance Checks**: Validates sufficient funds before transfer
- **Transfer Hooks**: Token-2022 hooks for additional validation

### Time Constraints
- **Interval Enforcement**: Payments only after interval elapses
- **Minimum Interval**: 5 minutes minimum (300 seconds)
- **Timestamp Tracking**: Last payment timestamp prevents double-charging

### State Protection
- **Status Validation**: Operations check appropriate vault status
- **Cancellation Protection**: Prevents operations on cancelled vaults
- **Account Closing**: Proper account cleanup with rent returns

## Quick Start

### Prerequisites

```bash
# Install Rust
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh

# Install Solana CLI
sh -c "$(curl -sSfL https://release.solana.com/stable/install)"

# Install Anchor
cargo install --git https://github.com/coral-xyz/anchor avm --locked --force
avm install 0.32.1
avm use 0.32.1

# Install Node.js dependencies
yarn install
```

### Build & Test

Using the Makefile (recommended):

```bash
make install
make build
make test
```

### Deploy

TBD

## Events

TBD

## Development

TBD

## Contributing

TBD

## Roadmap

TBC

## License

MIT

## Contact

- https://rektcoderlab.com
- https://x.com/rektcoderlab