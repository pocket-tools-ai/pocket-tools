//! Who gets the microphone. The webview only says which of the app's windows
//! a request comes from, not whether the app or the tool in it made it, so
//! each is refused unless the interface has just said to expect it.

use std::{
    collections::HashMap,
    sync::Mutex,
    time::{Duration, Instant},
};

use tauri::{Manager, Webview, Wry, webview::PermissionResponse};

/// The request follows at once. A permission nobody used must not wait for
/// whoever asks next.
const REQUEST_COMES_WITHIN: Duration = Duration::from_secs(5);

#[derive(Default)]
pub struct ExpectedMicrophoneRequests(Mutex<HashMap<String, Instant>>);

impl ExpectedMicrophoneRequests {
    pub fn expect_one(&self, window: &str) {
        let mut expected = self.0.lock().unwrap();
        expected.insert(window.to_string(), Instant::now());
    }

    fn take(&self, window: &str) -> bool {
        let expected = self.0.lock().unwrap().remove(window);
        expected.is_some_and(|since| since.elapsed() < REQUEST_COMES_WITHIN)
    }
}

pub fn answer_request(webview: &Webview<Wry>) -> PermissionResponse {
    let expected = webview.state::<ExpectedMicrophoneRequests>();
    if expected.take(webview.label()) {
        PermissionResponse::Allow
    } else {
        PermissionResponse::Deny
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_request_is_let_through_for_each_expected_and_only_in_its_window() {
        let requests = ExpectedMicrophoneRequests::default();
        assert!(!requests.take("main"));
        requests.expect_one("main");
        assert!(!requests.take("tool-a"));
        assert!(requests.take("main"));
        assert!(!requests.take("main"));
    }

    #[test]
    fn a_request_that_comes_late_is_refused() {
        let requests = ExpectedMicrophoneRequests::default();
        let long_ago = Instant::now() - REQUEST_COMES_WITHIN;
        requests
            .0
            .lock()
            .unwrap()
            .insert("main".to_string(), long_ago);
        assert!(!requests.take("main"));
    }
}
