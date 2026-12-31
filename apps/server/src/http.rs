//! The program's one outbound client (SA-HTTP-02), with the connect timeout and the redirect rule
//! OrganisationProfile.md step 2.3 puts on the client passed in `ProfileMode::Read.http`: at most 3
//! redirects, and only to `https` addresses.

use std::time::Duration;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const MAX_REDIRECTS: usize = 3;

fn redirect_allowed(next: &reqwest::Url, followed: usize) -> bool {
    next.scheme() == "https" && followed < MAX_REDIRECTS
}

pub fn outbound_client() -> reqwest::Result<reqwest::Client> {
    reqwest::Client::builder()
        .user_agent(concat!("ordin/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(CONNECT_TIMEOUT)
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            if redirect_allowed(attempt.url(), attempt.previous().len().saturating_sub(1)) {
                attempt.follow()
            } else {
                attempt.error("redirect refused: not https, or more than 3")
            }
        }))
        .build()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_https_hops_and_at_most_three() {
        let https = reqwest::Url::parse("https://profiles.example/a.json").unwrap();
        let http = reqwest::Url::parse("http://profiles.example/a.json").unwrap();
        assert!(redirect_allowed(&https, 2));
        assert!(!redirect_allowed(&https, 3));
        assert!(!redirect_allowed(&http, 0));
        outbound_client().unwrap();
    }
}
