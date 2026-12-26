//! Process-local guard for resolver operations, not a count of individual HTTP requests.
use crate::{BdlError, BdlResult, public_error::ErrorCode};
use std::{future::Future, time::Duration};
use tokio::{sync::Mutex, time::Instant};

#[derive(Debug, Clone, Copy)]
pub struct ResolvePolicy {
    pub interval: Duration,
    pub max_operations: u32,
}

impl Default for ResolvePolicy {
    fn default() -> Self {
        Self {
            interval: Duration::from_millis(500),
            max_operations: 50,
        }
    }
}

pub(crate) struct ResolveGate {
    policy: ResolvePolicy,
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    operations: u32,
    next: Option<Instant>,
    stopped: bool,
}

impl ResolveGate {
    pub fn new(policy: ResolvePolicy) -> Self {
        Self {
            policy,
            state: Mutex::new(State::default()),
        }
    }

    pub async fn run<T>(&self, operation: impl Future<Output = BdlResult<T>>) -> BdlResult<T> {
        let mut state = self.state.lock().await;
        if state.stopped {
            return Err(error(
                "source restriction: this session is stopped; retry manually later",
            ));
        }
        if state.operations >= self.policy.max_operations {
            return Err(BdlError::classified(
                ErrorCode::ParseBudgetExhausted,
                "resolver operation budget exhausted; progress is retained when --state is set; resume manually later",
            ));
        }
        if let Some(next) = state.next {
            tokio::time::sleep_until(next).await;
        }
        state.operations += 1;
        // Reserve the next slot before polling: cancellation also consumes a slot.
        let wait = self.policy.interval;
        state.next = Some(Instant::now() + wait);
        let result = operation.await;
        state.next = Some(Instant::now() + wait);
        let Err(failure) = result else {
            return result;
        };
        let code = crate::diagnostics::source_restriction(&failure);
        let detail = failure.to_string();
        if code.is_none() && !is_source_restriction(&detail) {
            return Err(failure);
        }
        state.stopped = true;
        let message = format!(
            "source restriction: server rejected or requested verification; stopped without retry; wait before manually resuming (waiting does not guarantee access); original error: {}",
            crate::account::redact_sensitive(&detail)
        );
        // Preserve the specific cause in text diagnostics too. The generic
        // cooldown rule also covers local request budgets, which must not
        // prolong the server cooldown.
        Err(match code {
            Some(code) => {
                let mut detail = message;
                if let Some(rule) = crate::diagnostics::rule_for_code(code) {
                    detail.insert_str(0, &format!("[stage=resolve code={}] ", rule.code));
                }
                BdlError::classified(code, detail)
            }
            None => error(&message),
        })
    }
}

pub fn is_source_restriction(message: &str) -> bool {
    if let Some(rule) = crate::diagnostics::classify_failure(message) {
        return matches!(
            rule.code.as_str(),
            "source_rate_limited" | "source_verification_required" | "remote_forbidden"
        );
    }
    let lower = message.to_ascii_lowercase();
    [
        "source restriction",
        "captcha",
        "验证",
        "风控",
        "too many requests",
    ]
    .iter()
    .any(|text| lower.contains(text))
}

fn error(message: &str) -> BdlError {
    BdlError::Planning {
        message: message.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    #[tokio::test(start_paused = true)]
    async fn shared_budget_and_spacing_are_enforced_before_polling() {
        let gate = ResolveGate::new(ResolvePolicy {
            interval: Duration::from_secs(2),
            max_operations: 2,
        });
        let start = Instant::now();
        gate.run(async { Ok(()) }).await.unwrap();
        gate.run(async { Ok(()) }).await.unwrap();
        assert!(start.elapsed() >= Duration::from_secs(2));
        let called = AtomicUsize::new(0);
        let failure = gate
            .run(async {
                called.fetch_add(1, Ordering::SeqCst);
                Ok(())
            })
            .await
            .unwrap_err();
        assert_eq!(
            failure.public_condition().code,
            ErrorCode::ParseBudgetExhausted
        );
        assert_eq!(called.load(Ordering::SeqCst), 0);
    }
    #[tokio::test(start_paused = true)]
    async fn structured_restrictions_stop_the_session_even_without_a_status_in_the_message() {
        for code in [
            ErrorCode::SourceRateLimited,
            ErrorCode::SourceVerificationRequired,
        ] {
            let gate = ResolveGate::new(ResolvePolicy::default());
            let blocked = BdlError::classified(code, "opaque response").with_context("playback");
            let failure = gate.run(async { Err::<(), _>(blocked) }).await.unwrap_err();
            assert_eq!(failure.public_condition().code, code);
            assert!(is_source_restriction(&failure.to_string()));
            let called = AtomicUsize::new(0);
            assert!(
                gate.run(async {
                    called.fetch_add(1, Ordering::SeqCst);
                    Ok(())
                })
                .await
                .is_err()
            );
            assert_eq!(called.load(Ordering::SeqCst), 0);
        }
        let gate = ResolveGate::new(ResolvePolicy::default());
        let unrelated = BdlError::classified(ErrorCode::AccountLoginRequired, "opaque response");
        assert!(gate.run(async { Err::<(), _>(unrelated) }).await.is_err());
        gate.run(async { Ok(()) }).await.unwrap();
    }

    #[tokio::test(start_paused = true)]
    async fn restriction_stops_following_operations_without_retry() {
        for message in [
            "HTTP 429",
            "code=-352",
            "HTTP 412",
            "captcha required",
            "HTTP 403",
        ] {
            let gate = ResolveGate::new(ResolvePolicy::default());
            let failure = gate
                .run(async { Err::<(), _>(BdlError::Bpi(message.into())) })
                .await
                .unwrap_err();
            assert!(failure.to_string().contains(message));
            let called = AtomicUsize::new(0);
            assert!(
                gate.run(async {
                    called.fetch_add(1, Ordering::SeqCst);
                    Ok(())
                })
                .await
                .is_err()
            );
            assert_eq!(called.load(Ordering::SeqCst), 0);
        }
        assert!(!is_source_restriction("shared HTTP budget exhausted"));
        assert!(!is_source_restriction(
            "HTTP request budget exhausted for this invocation"
        ));
        assert!(!is_source_restriction(
            "source restriction: shared cooldown active"
        ));
        assert!(!is_source_restriction("connection timeout"));
        assert!(!is_source_restriction(
            "[stage=bilibili_api origin=source.rs:429:12] missing response data"
        ));
    }
}
