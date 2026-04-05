#[derive(Debug, Clone, PartialEq)]
pub struct Balance {
    pub sol: f64,
    pub tokens: Vec<TokenBalance>,
    pub ts: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TokenBalance {
    pub symbol: String,
    pub mint: String,
    pub amount: f64,
}

#[derive(Debug, Clone)]
pub enum WalletCommand {
    RefreshBalance,
    SignRequest { message: Vec<u8> },
}

#[derive(Debug, Clone)]
pub enum WalletEvent {
    BalanceUpdated(Balance),
    SignedResponse { signature: Vec<u8> },
}
