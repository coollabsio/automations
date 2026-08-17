use std::{
    collections::HashSet,
    net::{Ipv4Addr, Ipv6Addr},
    sync::LazyLock,
};

use regex::Regex;

use crate::config::SensitiveDetectionConfig;

static EMAIL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b[a-z0-9.!#$%&'*+/=?^_`{|}~-]+@[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?(?:\.[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?)+\b").expect("valid email regex")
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
    add_matches(
        &mut findings,
        Kind::Email,
        EMAIL.find_iter(text).map(|value| value.as_str()),
        source,
    );
    for candidate in IPV4.find_iter(text).map(|value| value.as_str()) {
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
            .filter(|value| !placeholder(value))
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

fn is_public_v4(ip: Ipv4Addr) -> bool {
    let [a, b, c, _] = ip.octets();
    !(a == 0
        || a == 10
        || a == 127
        || a >= 224
        || (a == 100 && (64..=127).contains(&b))
        || (a == 169 && b == 254)
        || (a == 172 && (16..=31).contains(&b))
        || (a == 192 && b == 168)
        || (a == 192 && b == 0 && c == 0)
        || (a == 192 && b == 0 && c == 2)
        || (a == 192 && b == 88 && c == 99)
        || (a == 198 && (b == 18 || b == 19))
        || (a == 198 && b == 51 && c == 100)
        || (a == 203 && b == 0 && c == 113))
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
