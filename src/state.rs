use serde::{Deserialize, Serialize};

/// Machine meters that must survive a power cycle.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MachineState {
    pub credit: i64,
    /// Money available for prizes.
    pub pool: i64,
    pub total_in: i64,
    pub total_out: i64,
    pub games_played: u64,
    /// Winnings awarded but not yet dispensed by the payout hardware.
    pub pending_payout: i64,
}

impl MachineState {
    pub fn load(path: &str, float: i64) -> Self {
        let fresh = MachineState {
            credit: 0,
            pool: float,
            total_in: 0,
            total_out: 0,
            games_played: 0,
            pending_payout: 0,
        };
        match std::fs::read_to_string(path) {
            Ok(text) => toml::from_str(&text).unwrap_or_else(|e| {
                eprintln!("State file {path} is invalid ({e}); starting fresh");
                fresh
            }),
            Err(_) => fresh,
        }
    }

    pub fn save(&self, path: &str) {
        let tmp = format!("{path}.tmp");
        let result = toml::to_string_pretty(self)
            .map_err(|e| e.to_string())
            .and_then(|s| std::fs::write(&tmp, s).map_err(|e| e.to_string()))
            .and_then(|_| std::fs::rename(&tmp, path).map_err(|e| e.to_string()));
        if let Err(e) = result {
            eprintln!("Could not save state to {path}: {e}");
        }
    }
}
