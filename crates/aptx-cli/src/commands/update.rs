use clap::Args;

use crate::escalate;

#[derive(Args)]
pub struct UpdateArgs;

pub fn run(_args: UpdateArgs) -> Result<(), Box<dyn std::error::Error>> {
    escalate::ensure_root()?;

    let mut cache = aptx::Cache::new()?;
    let mut progress = aptx::AcquireProgress::styled();

    cache.update(&mut progress)?;

    Ok(())
}
