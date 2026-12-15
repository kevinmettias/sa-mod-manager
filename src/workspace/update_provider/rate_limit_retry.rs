//! Retrying a rate-limited (HTTP 429) request with Retry-After / X-RL-Reset backoff.

pub(super) const NEXUS_MAX_ATTEMPTS: u32 = 3;

/// A rate-limited call backs off by `1 << shift`, capped at this shift.
pub(super) const BACKOFF_MAX_SHIFT: u32 = 4;

pub(super) const HTTP_TOO_MANY_REQUESTS: u16 = 429;

pub(super) const NEXUS_MAX_BACKOFF_SECS: u64 = 30;

/// Run an HTTP call, retrying a 429 up to `NEXUS_MAX_ATTEMPTS` with the
/// rate-limit backoff. Other errors are returned unchanged.
pub(super) fn retry_rate_limited<Response>(
    mut call: impl FnMut() -> Result<Response, Box<ureq::Error>>,
) -> Result<Response, Box<ureq::Error>>
{
    let mut attempt = 0u32;
    return loop
    {
        match call()
        {
            Ok(value) => break Ok(value),
            Err(err) =>
            {
                match *err
                {
                    ureq::Error::Status(HTTP_TOO_MANY_REQUESTS, limited)
                        if attempt.saturating_add(1) < NEXUS_MAX_ATTEMPTS =>
                    {
                        let delay = throttle_backoff_seconds(
                            limited.header("Retry-After"),
                            limited.header("X-RL-Reset"),
                            attempt,
                        );
                        std::thread::sleep(std::time::Duration::from_secs(delay));
                        attempt = attempt.saturating_add(1);
                    }
                    other => return Err(Box::new(other)),
                }
            }
        }
    };
}

/// The wait before retrying a rate-limited request: `Retry-After` wins, then
/// `X-RL-Reset` (seconds), then exponential 1/2/4s, capped.
pub(super) fn throttle_backoff_seconds(
    retry_after: Option<&str>,
    rate_limit_reset: Option<&str>,
    attempt: u32,
) -> u64
{
    let parse = |value: Option<&str>| {
        value
            .map(str::trim)
            .and_then(|value| value.parse::<u64>().ok())
    };
    return parse(retry_after)
        .or_else(|| parse(rate_limit_reset))
        .unwrap_or(1u64 << attempt.min(BACKOFF_MAX_SHIFT))
        .min(NEXUS_MAX_BACKOFF_SECS); // literal: allow backoff cap is a local tuning constant
}
