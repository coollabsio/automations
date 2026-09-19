use std::{
    collections::HashSet,
    net::{Ipv4Addr, Ipv6Addr},
    sync::LazyLock,
};

use regex::Regex;

use crate::config::SensitiveDetectionConfig;

static EMAIL: LazyLock<Regex> = LazyLock::new(|| {
    // The final label (TLD) must be alphabetic so package versions such as
    // `react@18.2.0` or `next@14.2.3` are not mistaken for email addresses.
    Regex::new(r"(?i)\b[a-z0-9.!#$%&'*+/=?^_`{|}~-]+@[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?(?:\.[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?)*\.[a-z]{2,}\b").expect("valid email regex")
});
static IPV4: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\b(?:\d{1,3}\.){3}\d{1,3}\b").expect("valid IPv4 regex"));
static CREDENTIAL_URL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(?:postgres(?:ql)?|mysql|mariadb|mongodb(?:\+srv)?|redis|rediss)://[^\s<>()\[\]{}]+") .expect("valid credential URL regex")
});
static PRIVATE_KEY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?is)(?:-{1,}\s*)?BEGIN\s+(?:(?:RSA|EC|DSA|OPENSSH)\s+)?PRIVAT(?:E|F)\s+KEY(?:\s*-{1,})?.{20,}?(?:-{1,}\s*)?END\s+(?:(?:RSA|EC|DSA|OPENSSH)\s+)?PRIVAT(?:E|F)\s+KEY(?:\s*-{1,})?").expect("valid private key regex")
});
static PRIVATE_KEY_FRAGMENT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?im)(?:-{1,}\s*)?BEGIN\s+(?:(?:RSA|EC|DSA|OPENSSH)\s+)?PRIVAT(?:E|F)\s+KEY(?:\s*-{1,})?(?:\r?\n[^\r\n]{20,})?").expect("valid private key fragment regex")
});
static KNOWN_TOKEN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?x)\b(?:gh[pousr]_[A-Za-z0-9]{36,255}|github_pat_[A-Za-z0-9_]{50,255}|AKIA[0-9A-Z]{16}|ASIA[0-9A-Z]{16}|sk_live_[A-Za-z0-9]{16,}|xox[baprs]-[A-Za-z0-9-]{20,}|(?:mfa\.)?[A-Za-z0-9_-]{24}\.[A-Za-z0-9_-]{6}\.[A-Za-z0-9_-]{20,})\b").expect("valid token regex")
});
static ASSIGNED_SECRET: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?im)\b(?:api[_-]?key|secret|password|passwd|token|access[_-]?key|client[_-]?secret)\s*[:=]\s*["']?([^\s"'#,;]{12,})"#).expect("valid assigned secret regex")
});

#[derive(Clone, Copy, Eq, Hash, PartialEq)]
pub enum Kind {
    Email,
    PublicIpv4,
    PublicIpv6,
    CredentialUrl,
    PrivateKey,
    ApiToken,
    AssignedSecret,
}

impl Kind {
    pub fn key(self) -> &'static str {
        match self {
            Self::Email => "email",
            Self::PublicIpv4 => "public_ipv4",
            Self::PublicIpv6 => "public_ipv6",
            Self::CredentialUrl => "credential_url",
            Self::PrivateKey => "private_key",
            Self::ApiToken => "api_token",
            Self::AssignedSecret => "assigned_secret",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Email => "Email address",
            Self::PublicIpv4 => "Public IPv4 address",
            Self::PublicIpv6 => "Public IPv6 address",
            Self::CredentialUrl => "Connection URL containing credentials",
            Self::PrivateKey => "Private key",
            Self::ApiToken => "API key or token",
            Self::AssignedSecret => "Assigned secret",
        }
    }
}

pub struct Finding {
    pub kind: Kind,
    pub value: String,
    pub source: String,
}

pub fn scan(text: &str, source: &str, enabled: &SensitiveDetectionConfig) -> Vec<Finding> {
    let mut findings = Vec::new();
    for candidate in EMAIL.find_iter(text) {
        if git_remote_or_url_host(text, candidate.start(), candidate.end()) {
            continue;
        }
        findings.push(finding(Kind::Email, candidate.as_str(), source));
    }
    for candidate in IPV4.find_iter(text) {
        if extends_dotted_number(text, candidate.start(), candidate.end()) {
            continue;
        }
        let candidate = candidate.as_str();
        if candidate.parse::<Ipv4Addr>().is_ok_and(is_public_v4) {
            findings.push(finding(Kind::PublicIpv4, candidate, source));
        }
    }
    for candidate in ipv6_candidates(text) {
        if candidate.parse::<Ipv6Addr>().is_ok_and(is_public_v6) {
            findings.push(finding(Kind::PublicIpv6, candidate, source));
        }
    }
    for candidate in CREDENTIAL_URL.find_iter(text).map(|value| value.as_str()) {
        let authority = candidate
            .split_once("//")
            .map(|(_, value)| value.split('/').next().unwrap_or(value))
            .unwrap_or_default();
        if authority.split_once('@').is_some_and(|(credentials, _)| {
            credentials
                .split_once(':')
                .is_some_and(|(user, password)| !user.is_empty() && !password.is_empty())
        }) {
            findings.push(finding(
                Kind::CredentialUrl,
                candidate.trim_end_matches(['.', ',', ';']),
                source,
            ));
        }
    }
    let complete_keys = PRIVATE_KEY
        .find_iter(text)
        .map(|value| value.as_str())
        .collect::<Vec<_>>();
    if complete_keys.is_empty() {
        add_matches(
            &mut findings,
            Kind::PrivateKey,
            PRIVATE_KEY_FRAGMENT
                .find_iter(text)
                .map(|value| value.as_str()),
            source,
        );
    } else {
        add_matches(
            &mut findings,
            Kind::PrivateKey,
            complete_keys.into_iter(),
            source,
        );
    }
    add_matches(
        &mut findings,
        Kind::ApiToken,
        KNOWN_TOKEN.find_iter(text).map(|value| value.as_str()),
        source,
    );
    for capture in ASSIGNED_SECRET.captures_iter(text) {
        if let Some(value) = capture
            .get(1)
            .map(|value| value.as_str())
            .filter(|value| !placeholder(value) && !reference(value))
        {
            findings.push(finding(Kind::AssignedSecret, value, source));
        }
    }
    let mut seen = HashSet::new();
    findings.retain(|finding| finding.kind.enabled(enabled));
    findings.retain(|finding| {
        seen.insert((finding.kind, finding.value.clone(), finding.source.clone()))
    });
    findings
}

impl Kind {
    fn enabled(self, config: &SensitiveDetectionConfig) -> bool {
        match self {
            Self::Email => config.email_addresses,
            Self::PublicIpv4 | Self::PublicIpv6 => config.public_ip_addresses,
            Self::CredentialUrl => config.credential_urls,
            Self::PrivateKey => config.private_keys,
            Self::ApiToken => config.api_tokens,
            Self::AssignedSecret => config.assigned_secrets,
        }
    }
}

fn add_matches<'a>(
    findings: &mut Vec<Finding>,
    kind: Kind,
    values: impl Iterator<Item = &'a str>,
    source: &str,
) {
    findings.extend(values.map(|value| finding(kind, value, source)));
}
fn finding(kind: Kind, value: &str, source: &str) -> Finding {
    Finding {
        kind,
        value: value.to_owned(),
        source: source.to_owned(),
    }
}
fn placeholder(value: &str) -> bool {
    let value = value.to_ascii_lowercase();
    [
        "example",
        "changeme",
        "replace",
        "your_",
        "your-",
        "placeholder",
        "xxxxxxxx",
        "dummy",
    ]
    .iter()
    .any(|part| value.contains(part))
        || value.chars().all(|character| character == '*')
}

// Variable references such as `$THIS_ENVIRONMENT`, `${SECRET}` or `<token>` are
// indirections, not literal secrets, so they should never be reported.
fn reference(value: &str) -> bool {
    value.starts_with('$')
        || (value.starts_with('<') && value.ends_with('>'))
        || (value.starts_with('{') && value.ends_with('}'))
}

// A `user@host` inside an SSH/SCP git remote (`git@github.com:org/repo.git`) or a
// URL authority (`ssh://git@github.com/...`) is a host, not an email address.
fn git_remote_or_url_host(text: &str, start: usize, end: usize) -> bool {
    let scp_remote = text[end..].strip_prefix(':').is_some_and(|rest| {
        rest.chars()
            .next()
            .is_some_and(|character| !character.is_whitespace())
    });
    text[..start].ends_with("://") || scp_remote
}

// A dotted number that is part of a longer dotted sequence (for example the
// `1.2.3.4` inside a version such as `9.1.2.3.4`) is not an IPv4 address.
fn extends_dotted_number(text: &str, start: usize, end: usize) -> bool {
    let preceding = &text[..start];
    let leads = preceding.ends_with('.')
        && preceding[..preceding.len() - 1]
            .chars()
            .next_back()
            .is_some_and(|character| character.is_ascii_digit());
    let following = &text[end..];
    let trails = following.starts_with('.')
        && following[1..]
            .chars()
            .next()
            .is_some_and(|character| character.is_ascii_digit());
    leads || trails
}

fn ipv6_candidates(text: &str) -> impl Iterator<Item = &str> {
    text.split(|character: char| {
        character.is_whitespace()
            || matches!(
                character,
                '<' | '>' | '(' | ')' | '[' | ']' | '{' | '}' | ',' | ';' | '"' | '\''
            )
    })
    .map(|value| value.trim_matches(|character: char| matches!(character, '.' | '!' | '?' | '`')))
    .filter(|value| value.contains(':') && value.len() >= 2)
}

// Only globally routable addresses are sensitive. Everything else — private,
// reserved or special-purpose per the IANA registry — is treated as non-public.
// The standard library covers the common RFC ranges; the manual entries below
// are the special ranges it does not expose on stable Rust.
fn is_public_v4(ip: Ipv4Addr) -> bool {
    let [a, b, c, _] = ip.octets();
    let special = a == 0                        // 0.0.0.0/8    "this network"
        || (a == 100 && (64..=127).contains(&b)) // 100.64.0.0/10 shared address space (CGNAT)
        || (a == 192 && b == 0 && c == 0)        // 192.0.0.0/24  IETF protocol assignments
        || (a == 192 && b == 88 && c == 99)      // 192.88.99.0/24 6to4 relay anycast
        || (a == 198 && (b == 18 || b == 19))    // 198.18.0.0/15 benchmarking
        || a >= 240; // 240.0.0.0/4 reserved for future use (includes 255.255.255.255 broadcast)
    !(ip.is_private()        // 10/8, 172.16/12, 192.168/16
        || ip.is_loopback()      // 127/8
        || ip.is_link_local()    // 169.254/16
        || ip.is_documentation() // 192.0.2/24, 198.51.100/24, 203.0.113/24
        || ip.is_multicast()     // 224.0.0.0/4
        || special)
}

fn is_public_v6(ip: Ipv6Addr) -> bool {
    if ip.is_loopback()
        || ip.is_unspecified()
        || ip.to_ipv4_mapped().is_some_and(|ip| !is_public_v4(ip))
    {
        return false;
    }
    let segments = ip.segments();
    !(segments[0] & 0xfe00 == 0xfc00
        || segments[0] & 0xffc0 == 0xfe80
        || segments[0] & 0xff00 == 0xff00
        || (segments[0] == 0x2001 && segments[1] == 0x0db8))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all() -> SensitiveDetectionConfig {
        SensitiveDetectionConfig {
            email_addresses: true,
            public_ip_addresses: true,
            credential_urls: true,
            private_keys: true,
            api_tokens: true,
            assigned_secrets: true,
        }
    }

    fn kinds(text: &str) -> Vec<Kind> {
        scan(text, "message", &all())
            .into_iter()
            .map(|finding| finding.kind)
            .collect()
    }

    #[test]
    fn package_versions_are_not_emails() {
        assert!(!kinds("upgrade react@18.2.0 and next@14.2.3").contains(&Kind::Email));
        assert!(!kinds("install @types/node@20.1.0").contains(&Kind::Email));
    }

    #[test]
    fn real_emails_still_match() {
        assert!(kinds("contact me at jane.doe@example.com please").contains(&Kind::Email));
        assert!(kinds("admin@123.co.uk").contains(&Kind::Email));
    }

    #[test]
    fn git_remotes_are_not_emails() {
        assert!(!kinds("git clone git@github.com:HeapReaper/coolify.git").contains(&Kind::Email));
        assert!(!kinds("git remote add origin git@gitlab.com:group/repo.git").contains(&Kind::Email));
        assert!(!kinds("cloned from ssh://git@github.com/HeapReaper/coolify.git").contains(&Kind::Email));
    }

    #[test]
    fn version_numbers_are_not_public_ips() {
        assert!(!kinds("bumped to 9.1.2.3.4 today").contains(&Kind::PublicIpv4));
        assert!(!kinds("released 1.2.3.4.5").contains(&Kind::PublicIpv4));
    }

    #[test]
    fn real_public_ip_still_matches() {
        assert!(kinds("ping 8.8.8.8 now").contains(&Kind::PublicIpv4));
        assert!(kinds("reach the server at 1.2.3.4.").contains(&Kind::PublicIpv4));
    }

    #[test]
    fn private_ips_are_ignored() {
        assert!(!kinds("gateway is 192.168.1.1").contains(&Kind::PublicIpv4));
        assert!(!kinds("host 10.0.0.5 internal").contains(&Kind::PublicIpv4));
    }

    #[test]
    fn reserved_ranges_are_never_public() {
        // Every reserved / special-purpose range must be treated as private,
        // including the address that used to be flagged in error.
        for ip in [
            "0.0.0.0",
            "10.20.30.40",
            "100.64.0.1",       // shared address space (CGNAT)
            "127.0.0.1",        // loopback
            "169.254.10.10",    // link-local
            "172.16.5.4",       // private
            "172.31.255.255",   // private (upper bound)
            "192.0.0.8",        // IETF protocol assignments
            "192.0.2.123",      // documentation TEST-NET-1
            "192.88.99.1",      // 6to4 relay anycast
            "192.168.1.24",     // private (the reported false positive)
            "192.168.255.255",  // private (upper bound)
            "198.18.0.1",       // benchmarking
            "198.51.100.7",     // documentation TEST-NET-2
            "203.0.113.9",      // documentation TEST-NET-3
            "224.0.0.1",        // multicast
            "240.0.0.1",        // reserved for future use
            "255.255.255.255",  // broadcast
        ] {
            assert!(
                !is_public_v4(ip.parse().unwrap()),
                "{ip} must be treated as private"
            );
        }
    }

    #[test]
    fn routable_ips_are_public() {
        for ip in ["8.8.8.8", "1.1.1.1", "172.15.0.1", "172.32.0.1", "9.1.1.1"] {
            assert!(
                is_public_v4(ip.parse().unwrap()),
                "{ip} must be treated as public"
            );
        }
    }

    #[test]
    fn variable_references_are_not_secrets() {
        assert!(!kinds("secret: $this-environment").contains(&Kind::AssignedSecret));
        assert!(!kinds("password=${DB_PASSWORD}").contains(&Kind::AssignedSecret));
        assert!(!kinds("token: <sometokenvalue>").contains(&Kind::AssignedSecret));
    }

    #[test]
    fn literal_secrets_still_match() {
        assert!(kinds("password: hunter2islongenough").contains(&Kind::AssignedSecret));
    }
}
