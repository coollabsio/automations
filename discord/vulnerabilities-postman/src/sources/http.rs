use std::time::Duration;

use reqwest::{Client, header::USER_AGENT};
use url::Url;

#[derive(Clone)]
pub struct SourceHttpClient {
    client: Client,
    allowed_hosts: Vec<String>,
    max_body_bytes: usize,
}

impl SourceHttpClient {
    pub fn new(allowed_hosts: Vec<String>) -> anyhow::Result<Self> {
        let client = Client::builder()
            .timeout(Duration::from_secs(15))
            .redirect(reqwest::redirect::Policy::limited(3))
            .build()?;
        Ok(Self {
            client,
            allowed_hosts,
            max_body_bytes: 8 * 1024 * 1024,
        })
    }

    pub async fn get_json(
        &self,
        url: &str,
        bearer: Option<&str>,
    ) -> anyhow::Result<serde_json::Value> {
        let bytes = self.get_bytes(url, bearer).await?;
        parse_json_body(&bytes)
    }

    pub async fn get_text(&self, url: &str, bearer: Option<&str>) -> anyhow::Result<String> {
        let bytes = self.get_bytes(url, bearer).await?;
        Ok(String::from_utf8_lossy(&bytes).to_string())
    }

    async fn get_bytes(&self, url: &str, bearer: Option<&str>) -> anyhow::Result<Vec<u8>> {
        let parsed = Url::parse(url)?;
        anyhow::ensure!(parsed.scheme() == "https", "source URL must use HTTPS");
        let host = parsed.host_str().unwrap_or_default();
        anyhow::ensure!(
            self.allowed_hosts.iter().any(|allowed| allowed == host),
            "source host is not allowlisted"
        );
        let mut request = self
            .client
            .get(url)
            .header(USER_AGENT, "vulnerabilities-postman/0.1");
        if let Some(token) = bearer {
            request = request.bearer_auth(token);
        }
        let response = request.send().await?.error_for_status()?;
        let bytes = response.bytes().await?;
        anyhow::ensure!(
            bytes.len() <= self.max_body_bytes,
            "source response too large"
        );
        Ok(bytes.to_vec())
    }
}

fn parse_json_body(bytes: &[u8]) -> anyhow::Result<serde_json::Value> {
    serde_json::from_slice(bytes).map_err(|err| {
        let preview = String::from_utf8_lossy(bytes)
            .chars()
            .take(240)
            .collect::<String>();
        anyhow::anyhow!("source response was not valid JSON: {err}; body preview: {preview}")
    })
}

#[cfg(test)]
mod tests {
    use super::parse_json_body;

    #[test]
    fn invalid_json_error_includes_response_preview() {
        let err = parse_json_body(b"<html>Service unavailable</html>").unwrap_err();
        let message = err.to_string();

        assert!(message.contains("source response was not valid JSON"));
        assert!(message.contains("<html>Service unavailable</html>"));
    }
}
