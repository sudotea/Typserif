use std::collections::HashMap;
use std::sync::{LazyLock, Mutex, PoisonError};
use std::time::{Duration, Instant};

use axum::http::StatusCode;

use crate::accounts::login_guard::address_group;

const POSTS_PER_HOUR: u32 = 120;
const WINDOW: Duration = Duration::from_secs(60 * 60);

#[derive(Default)]
struct GuestPosts(HashMap<String, (u32, Instant)>);

impl GuestPosts {
    fn allow(&mut self, address: &str, now: Instant) -> bool {
        self.0.retain(|_, (_, started)| now.duration_since(*started) < WINDOW);
        let (count, _) = self.0.entry(address.to_string()).or_insert((0, now));
        *count = count.saturating_add(1);
        *count <= POSTS_PER_HOUR
    }
}

static GUEST_POSTS: LazyLock<Mutex<GuestPosts>> = LazyLock::new(Mutex::default);

pub fn check(ip_address: &str) -> Result<(), (StatusCode, String)> {
    if GUEST_POSTS.lock().unwrap_or_else(PoisonError::into_inner).allow(&address_group(ip_address), Instant::now()) {
        Ok(())
    } else {
        Err((StatusCode::TOO_MANY_REQUESTS, "Too many comments and suggestions in a short time. Sign in or try again in an hour".to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guests_are_limited_for_each_address() {
        let mut posts = GuestPosts::default();
        let start = Instant::now();
        assert!((0..POSTS_PER_HOUR).all(|_| posts.allow("192.0.2.7", start)));
        assert!(!posts.allow("192.0.2.7", start));
        assert!(posts.allow("192.0.2.8", start));
        assert!(posts.allow("192.0.2.7", start + WINDOW));
    }
}
