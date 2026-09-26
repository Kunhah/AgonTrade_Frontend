//! Disposable / throwaway email blocking.
//!
//! The free trial gives Pro away with no card, so the cheapest abuse is: use the
//! trial, let it lapse, spin up a new inbox at a temp-mail provider, register
//! again, repeat. A confirmation email doesn't stop this on its own — most
//! disposable providers hand you a working inbox, so the click still lands.
//!
//! Blocking the domains those providers use raises the cost from "click a temp
//! address" to "own a real inbox". It runs at registration, so no throwaway
//! account is ever created (and it keeps those addresses off our SES/Resend
//! sending reputation). It is deliberately a curated exact-match set, not a
//! heuristic: a wrong guess here rejects a paying customer's real email, so we
//! only list domains whose entire purpose is disposable addresses.
//!
//! Toggle with `BLOCK_DISPOSABLE_EMAILS` (default on). Extend the set with a
//! comma-separated `DISPOSABLE_EMAIL_EXTRA_DOMAINS` without a redeploy.

use std::env;

/// Curated set of domains whose sole purpose is disposable/temporary inboxes.
/// Lowercase, registrable domain only (no leading dot). Keep sorted.
const DISPOSABLE_DOMAINS: &[&str] = &[
    "0815.ru",
    "10minutemail.com",
    "10minutemail.net",
    "20minutemail.com",
    "33mail.com",
    "airmail.cc",
    "anonbox.net",
    "burnermail.io",
    "cock.li",
    "dispostable.com",
    "email-fake.com",
    "emailondeck.com",
    "fakeinbox.com",
    "fakemail.net",
    "fakemailgenerator.com",
    "getairmail.com",
    "getnada.com",
    "guerrillamail.biz",
    "guerrillamail.com",
    "guerrillamail.de",
    "guerrillamail.info",
    "guerrillamail.net",
    "guerrillamail.org",
    "guerrillamailblock.com",
    "harakirimail.com",
    "inboxbear.com",
    "inboxkitten.com",
    "mail-temp.com",
    "mail7.io",
    "mailcatch.com",
    "maildrop.cc",
    "mailexpire.com",
    "mailinator.com",
    "mailinator.net",
    "mailnesia.com",
    "mailsac.com",
    "mailtemp.info",
    "mintemail.com",
    "moakt.com",
    "mohmal.com",
    "mytemp.email",
    "nada.email",
    "sharklasers.com",
    "spam4.me",
    "temp-mail.io",
    "temp-mail.org",
    "tempail.com",
    "tempinbox.com",
    "tempmail.com",
    "tempmail.dev",
    "tempmail.plus",
    "tempmailo.com",
    "tempr.email",
    "throwawaymail.com",
    "trashmail.com",
    "trashmail.de",
    "trbvm.com",
    "wegwerfmail.de",
    "yopmail.com",
    "yopmail.fr",
    "yopmail.net",
];

/// Whether disposable-email blocking is active. Defaults to ON; set
/// `BLOCK_DISPOSABLE_EMAILS` to a falsey value (`0`/`false`/`no`/`off`) to
/// disable (e.g. if a false positive needs an emergency bypass).
pub fn blocking_enabled() -> bool {
    match env::var("BLOCK_DISPOSABLE_EMAILS") {
        Ok(v) => !matches!(
            v.trim().to_ascii_lowercase().as_str(),
            "0" | "false" | "no" | "off" | ""
        ),
        Err(_) => true,
    }
}

/// Extract the lowercased domain (everything after the last `@`) of an email.
fn domain_of(email: &str) -> Option<String> {
    let email = email.trim().to_ascii_lowercase();
    let at = email.rfind('@')?;
    let domain = &email[at + 1..];
    if domain.is_empty() {
        None
    } else {
        Some(domain.to_string())
    }
}

/// True if `email`'s domain is a known disposable/throwaway provider.
///
/// Matches the exact registrable domain and any subdomain of it (some providers
/// hand out `user@sub.mailinator.com`). Never a substring match — `notmailinator.com`
/// is a real domain and must not be caught. Ignores the env toggle; callers
/// decide whether to enforce (see [`blocking_enabled`]).
pub fn is_disposable_email(email: &str) -> bool {
    let Some(domain) = domain_of(email) else {
        return false;
    };
    if domain_in_set(&domain, DISPOSABLE_DOMAINS) {
        return true;
    }
    // Operator-supplied additions, comma-separated, applied without a redeploy.
    if let Ok(extra) = env::var("DISPOSABLE_EMAIL_EXTRA_DOMAINS") {
        let extras: Vec<String> = extra
            .split(',')
            .map(|d| d.trim().to_ascii_lowercase())
            .filter(|d| !d.is_empty())
            .collect();
        let extra_refs: Vec<&str> = extras.iter().map(String::as_str).collect();
        if domain_in_set(&domain, &extra_refs) {
            return true;
        }
    }
    false
}

/// Exact match on the registrable domain, or a dot-boundary subdomain of it.
fn domain_in_set(domain: &str, set: &[&str]) -> bool {
    set.iter()
        .any(|&blocked| domain == blocked || domain.ends_with(&format!(".{blocked}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flags_known_disposable_providers() {
        for email in [
            "abc@mailinator.com",
            "x@guerrillamail.com",
            "y@temp-mail.org",
            "z@yopmail.com",
            "Person@Mailinator.Com",  // case-insensitive
            "u@relay.mailinator.com", // subdomain
        ] {
            assert!(is_disposable_email(email), "should flag {email}");
        }
    }

    #[test]
    fn allows_real_providers_and_lookalikes() {
        for email in [
            "person@gmail.com",
            "founder@epochalquant.cloud",
            "user@protonmail.com",
            "a@notmailinator.com", // NOT a subdomain — substring must not match
            "b@mailinator.com.evil.com", // different registrable domain
        ] {
            assert!(!is_disposable_email(email), "should allow {email}");
        }
    }

    #[test]
    fn malformed_input_is_not_disposable() {
        for email in ["", "no-at-sign", "trailing@", "@leading.com"] {
            assert!(!is_disposable_email(email));
        }
    }

    #[test]
    fn blocklist_is_sorted_and_lowercase() {
        // Guards the "keep sorted" invariant and catches an accidental uppercase
        // entry that would never match a normalized domain.
        for w in DISPOSABLE_DOMAINS.windows(2) {
            assert!(
                w[0] < w[1],
                "blocklist not sorted / has dup: {} then {}",
                w[0],
                w[1]
            );
        }
        for d in DISPOSABLE_DOMAINS {
            assert_eq!(*d, d.to_ascii_lowercase(), "{d} must be lowercase");
        }
    }
}
