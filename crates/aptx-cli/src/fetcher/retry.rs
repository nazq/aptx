use std::time::Duration;

use tokio::time::sleep;

/// Calculate exponential backoff delay with jitter.
pub fn backoff_delay(attempt: u32, base_ms: u64) -> Duration {
    let exp_ms = base_ms * 2u64.saturating_pow(attempt);
    // Add jitter: random factor between 0.5x and 1.5x
    let jitter = fastrand_jitter(exp_ms);
    Duration::from_millis(jitter)
}

/// Simple jitter using timestamp-based pseudo-randomness.
/// We avoid pulling in a full RNG crate for this.
fn fastrand_jitter(base_ms: u64) -> u64 {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .subsec_nanos() as u64;

    // Scale to 0.5x - 1.5x range
    let factor = 50 + (nanos % 100); // 50..150
    base_ms * factor / 100
}

/// Execute an async operation with retries and exponential backoff.
pub async fn with_retry<F, Fut, T, E>(
    max_retries: u32,
    base_delay_ms: u64,
    mut op: F,
) -> Result<T, E>
where
    F: FnMut() -> Fut,
    Fut: std::future::Future<Output = Result<T, E>>,
    E: std::fmt::Display,
{
    let mut last_err = None;

    for attempt in 0..=max_retries {
        match op().await {
            Ok(val) => return Ok(val),
            Err(e) => {
                if attempt < max_retries {
                    let delay = backoff_delay(attempt, base_delay_ms);
                    tracing::warn!(
                        attempt = attempt + 1,
                        max_retries,
                        delay_ms = delay.as_millis() as u64,
                        error = %e,
                        "retrying after failure"
                    );
                    sleep(delay).await;
                }
                last_err = Some(e);
            }
        }
    }

    Err(last_err.unwrap())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_backoff_delay_increases() {
        let d0 = backoff_delay(0, 100);
        let d1 = backoff_delay(1, 100);
        let d2 = backoff_delay(2, 100);

        // Base delays without jitter: 100, 200, 400
        // With jitter (0.5x-1.5x): 50-150, 100-300, 200-600
        assert!(d0.as_millis() >= 50 && d0.as_millis() <= 150);
        assert!(d1.as_millis() >= 100 && d1.as_millis() <= 300);
        assert!(d2.as_millis() >= 200 && d2.as_millis() <= 600);
    }

    #[tokio::test]
    async fn test_with_retry_succeeds_first_try() {
        let result: Result<i32, String> = with_retry(3, 10, || async { Ok(42) }).await;
        assert_eq!(result.unwrap(), 42);
    }

    #[tokio::test]
    async fn test_with_retry_succeeds_after_failures() {
        let counter = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0));
        let c = counter.clone();

        let result: Result<i32, String> = with_retry(3, 10, || {
            let c = c.clone();
            async move {
                let attempt = c.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                if attempt < 2 {
                    Err("not yet".to_string())
                } else {
                    Ok(42)
                }
            }
        })
        .await;

        assert_eq!(result.unwrap(), 42);
        assert_eq!(counter.load(std::sync::atomic::Ordering::SeqCst), 3);
    }

    #[tokio::test]
    async fn test_with_retry_exhausted() {
        let result: Result<i32, String> =
            with_retry(2, 10, || async { Err("fail".to_string()) }).await;
        assert!(result.is_err());
        assert_eq!(result.unwrap_err(), "fail");
    }
}
