//! Asking the translation service a question and getting text back.

use crate::{job::Job, local::{self, Server}, store::{Provider, Settings}};
use anthropic::{
    types::beta::messages::{BetaFallbacksParam, BetaMessageParam, BetaStopReason, MessageCreateParams, BetaOutputConfig, BetaEffortLevel},
    CallError, Client,
};
use serde_json::{json, Value};
use std::{fmt, path::Path, time::Duration};

/// What went wrong, in words for the person using the app.
#[derive(Debug, Clone)]
pub struct LlmError {
    pub message: String,
    /// Trying again won't help: the key, the balance or the settings need fixing.
    pub fatal: bool,
}

impl fmt::Display for LlmError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}
impl std::error::Error for LlmError {}

fn fatal(message: impl Into<String>) -> LlmError {
    LlmError { message: message.into(), fatal: true }
}
fn retry(message: impl Into<String>) -> LlmError {
    LlmError { message: message.into(), fatal: false }
}

fn from_status(name: &str, status: u16, detail: &str) -> LlmError {
    let detail: String = detail.chars().take(300).collect();
    match status {
        401 | 403 => fatal(format!("{name} did not accept the API key. Check it in Settings.")),
        402 => fatal(format!("The {name} account has run out of credit.")),
        404 => fatal(format!("{name} doesn't have the requested model or address: {detail}")),
        400 | 422 => fatal(format!("{name} refused the request: {detail}")),
        429 if detail.contains("quota") => fatal(format!("The {name} account has run out of credit.")),
        429 => retry(format!("{name} is receiving too many requests.")),
        _ => retry(format!("{name} had a problem ({status}): {detail}")),
    }
}

enum Service {
    OpenAi { http: reqwest::Client, url: String, key: String, extra: Value },
    Anthropic(Client),
    Local { http: reqwest::Client, server: Server, model: local::Model },
}

/// How much of the work can be left to the model.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Skill {
    /// Numbered lines in, numbered lines out. No instructions, no JSON.
    Numbers,
    /// Follows instructions, but rules group the words into lines.
    Lines,
    /// Groups the words into lines as well.
    Words,
}

pub struct Llm {
    name: &'static str,
    model: String,
    service: Service,
}

const TIMEOUT: Duration = Duration::from_secs(300);
const MAX_TOKENS: i64 = 16_000;

impl Llm {
    /// The service chosen in Settings, ready to use. For the local one that means starting it.
    pub async fn open(settings: &Settings, job: &Job, root: &Path) -> anyhow::Result<Self> {
        if settings.provider != Provider::Local {
            return Ok(Self::new(settings)?);
        }
        let server = Server::start(job, root, settings.local).await?;
        // Slow computers need a while, and it is all local, so there is no connection to lose.
        let http = reqwest::Client::builder().no_proxy().timeout(Duration::from_secs(1800)).build()?;
        Ok(Llm { name: "The translation model", model: "local".into(), service: Service::Local { http, server, model: settings.local } })
    }

    pub fn skill(&self) -> Skill {
        match self.service {
            Service::Local { model, .. } => model.skill(),
            _ => Skill::Words,
        }
    }

    /// Any other service than the local one.
    pub fn new(settings: &Settings) -> Result<Self, LlmError> {
        let key = settings.key().trim().to_string();
        let custom = &settings.custom;
        if key.is_empty() && settings.provider != Provider::Custom {
            return Err(fatal("Add an API key in Settings first, so the app can translate."));
        }
        let openai = |url: &str, extra: Value| -> Result<Service, LlmError> {
            let http = reqwest::Client::builder()
                .connect_timeout(Duration::from_secs(20))
                .timeout(TIMEOUT)
                .build()
                .map_err(|e| fatal(e.to_string()))?;
            let url = format!("{}/chat/completions", url.trim().trim_end_matches('/'));
            Ok(Service::OpenAi { http, url, key: key.clone(), extra })
        };
        let anthropic = |url: Option<&str>| -> Result<Service, LlmError> {
            let mut b = Client::builder().api_key(key.clone()).timeout(TIMEOUT).max_retries(0);
            if let Some(url) = url {
                b = b.base_url(url.trim().trim_end_matches('/'));
            }
            b.build().map(Service::Anthropic).map_err(|e| fatal(e.to_string()))
        };
        // Each service's inexpensive model that still translates well.
        let (name, model, service) = match settings.provider {
            // Thinking is on by default at DeepSeek and only slows this job down.
            Provider::DeepSeek => ("DeepSeek", "deepseek-v4-pro", openai("https://api.deepseek.com", json!({"thinking": {"type": "disabled"}}))?),
            Provider::OpenAI => ("OpenAI", "gpt-6.1-terra", openai("https://api.openai.com/v1", json!({}))?),
            Provider::Anthropic => ("Anthropic", "claude-sonnet-5-6", anthropic(None)?),
            Provider::Local => unreachable!("runs through Llm::open"),
            Provider::Custom => {
                if !custom.base_url.trim().starts_with("http") || custom.model.trim().is_empty() {
                    return Err(fatal("Fill in the address and model name of your translation service in Settings."));
                }
                let service = if custom.anthropic { anthropic(Some(&custom.base_url))? } else { openai(&custom.base_url, json!({}))? };
                ("The translation service", custom.model.trim(), service)
            }
        };
        Ok(Llm { name, model: model.to_string(), service })
    }

    /// One question, one answer. No retries: callers decide what is worth repeating.
    pub async fn ask(&self, system: &str, user: &str) -> Result<String, LlmError> {
        match &self.service {
            Service::OpenAi { http, url, key, extra } => self.ask_openai(http, url, key, extra, system, user).await,
            Service::Anthropic(client) => self.ask_anthropic(client, system, user).await,
            Service::Local { http, server, model } => {
                let mut body = model.options();
                body["messages"] = if system.is_empty() { json!([{"role": "user", "content": user}]) } else { json!([{"role": "system", "content": system}, {"role": "user", "content": user}]) };
                body["max_tokens"] = json!(2048);
                self.send_openai(http, &format!("{}/chat/completions", server.url), &server.key, body).await
            }
        }
    }

    async fn ask_openai(&self, http: &reqwest::Client, url: &str, key: &str, extra: &Value, system: &str, user: &str) -> Result<String, LlmError> {
        let mut body = json!({
            "model": self.model,
            "messages": [{"role": "system", "content": system}, {"role": "user", "content": user}],
            "response_format": {"type": "json_object"},
        });
        for (k, v) in extra.as_object().into_iter().flatten() {
            body[k] = v.clone();
        }
        self.send_openai(http, url, key, body).await
    }

    async fn send_openai(&self, http: &reqwest::Client, url: &str, key: &str, mut body: Value) -> Result<String, LlmError> {
        loop {
            let mut request = http.post(url).json(&body);
            if !key.is_empty() {
                request = request.bearer_auth(key);
            }
            let response = request.send().await.map_err(|e| {
                retry(if e.is_timeout() { format!("{} took too long to answer.", self.name) } else if matches!(self.service, Service::Local { .. }) { "The translation model stopped. This computer may not have enough free memory.".into() } else { format!("{} could not be reached. Check your internet connection.", self.name) })
            })?;
            let status = response.status().as_u16();
            let text = response.text().await.map_err(|_| retry(format!("The connection to {} was lost.", self.name)))?;
            if (status == 400 || status == 422) && body.get("response_format").is_some() && text.contains("response_format") {
                // Some compatible services don't know this option. The prompt asks for JSON anyway.
                body.as_object_mut().unwrap().remove("response_format");
                continue;
            }
            let value: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
            if status >= 400 {
                return Err(from_status(self.name, status, value["error"]["message"].as_str().unwrap_or(&text)));
            }
            let choice = &value["choices"][0];
            return match choice["message"]["content"].as_str() {
                Some(_) if choice["finish_reason"] == "length" => Err(retry("The answer was cut off.")),
                Some(content) if !content.trim().is_empty() => Ok(content.to_string()),
                _ => Err(retry(format!("{} sent an empty answer.", self.name))),
            };
        }
    }

    async fn ask_anthropic(&self, client: &Client, system: &str, user: &str) -> Result<String, LlmError> {
        let mut params = MessageCreateParams::new(self.model.as_str(), [BetaMessageParam::user(user)], MAX_TOKENS).system(system);
        if self.name == "Anthropic" {
            // If a safety filter declines a line, let the service's own backup model try.
            params = params
                .output_config(BetaOutputConfig::new().effort(BetaEffortLevel::Low))
                .add_beta("server-side-fallback-2026-07-01")
                .fallbacks(BetaFallbacksParam::Default);
        }
        let message = client.beta().messages().create(params).await.map_err(|e| match e {
            CallError::Api(e) => from_status(self.name, e.status().as_u16(), e.message().unwrap_or("")),
            CallError::Timeout(_) => retry(format!("{} took too long to answer.", self.name)),
            CallError::Connection(_) => retry(format!("{} could not be reached. Check your internet connection.", self.name)),
            e => retry(format!("{} had a problem: {e}", self.name)),
        })?;
        match message.stop_reason {
            Some(BetaStopReason::Refusal) => Err(retry(format!("{} declined to translate this part.", self.name))),
            Some(BetaStopReason::MaxTokens) => Err(retry("The answer was cut off.")),
            _ if message.text().trim().is_empty() => Err(retry(format!("{} sent an empty answer.", self.name))),
            _ => Ok(message.text().to_string()),
        }
    }

    /// Check the key and model with a tiny real request.
    pub async fn test(&self) -> Result<(), LlmError> {
        self.ask("Reply with JSON only.", "Translate はい into Simplified Chinese. Answer as JSON: {\"translation\": \"...\"}").await.map(|_| ())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::CustomService;
    use std::io::{Read, Write};

    /// Answers each request with the next (status, body) and returns what was asked.
    fn service(answers: Vec<(u16, Value)>) -> (String, std::thread::JoinHandle<Vec<String>>) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let handle = std::thread::spawn(move || {
            answers
                .into_iter()
                .map(|(status, body)| {
                    let (mut s, _) = listener.accept().unwrap();
                    let (mut seen, mut buf) = (Vec::new(), [0u8; 4096]);
                    loop {
                        let n = s.read(&mut buf).unwrap();
                        seen.extend(&buf[..n]);
                        let text = String::from_utf8_lossy(&seen).to_lowercase();
                        let Some((head, _)) = text.split_once("\r\n\r\n") else { continue };
                        let length: usize = head.split("content-length: ").nth(1).unwrap().lines().next().unwrap().parse().unwrap();
                        if seen.len() >= head.len() + 4 + length {
                            break;
                        }
                    }
                    let body = body.to_string();
                    write!(s, "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
                    String::from_utf8(seen).unwrap()
                })
                .collect()
        });
        (url, handle)
    }

    fn llm(url: String, anthropic: bool) -> Llm {
        let mut s = Settings { provider: Provider::Custom, ..Settings::default() };
        s.keys.insert(Provider::Custom, "secret".into());
        s.custom = CustomService { base_url: url, model: "m1".into(), anthropic };
        Llm::new(&s).unwrap()
    }

    #[tokio::test]
    async fn openai_format_works_and_survives_a_picky_service() {
        let good = json!({"choices": [{"message": {"content": "{\"a\":1}"}, "finish_reason": "stop"}]});
        let (url, seen) = service(vec![(400, json!({"error": {"message": "unknown field response_format"}})), (200, good)]);
        assert_eq!(llm(url, false).ask("sys", "はい").await.unwrap(), "{\"a\":1}");
        let seen = seen.join().unwrap();
        assert!(seen[0].starts_with("POST /chat/completions") && seen[0].contains("Bearer secret") && seen[0].contains("response_format"));
        assert!(seen[1].contains("はい") && !seen[1].contains("response_format"));
    }

    #[tokio::test]
    async fn anthropic_format_works() {
        let good = json!({"id": "msg_1", "type": "message", "role": "assistant", "model": "m1", "stop_reason": "end_turn", "stop_sequence": null,
            "content": [{"type": "text", "text": "{\"a\":1}"}], "usage": {"input_tokens": 1, "output_tokens": 1}});
        let (url, seen) = service(vec![(200, good)]);
        assert_eq!(llm(url, true).ask("sys", "はい").await.unwrap(), "{\"a\":1}");
        let seen = seen.join().unwrap();
        assert!(seen[0].starts_with("POST /v1/messages") && seen[0].contains("secret") && seen[0].contains("はい"), "{}", seen[0]);
    }

    #[tokio::test]
    async fn bad_keys_and_empty_accounts_are_not_retried() {
        let error = |m: &str| json!({"type": "error", "error": {"type": "authentication_error", "message": m}});
        let (url, _) = service(vec![(401, error("no"))]);
        assert!(llm(url, false).ask("", "").await.unwrap_err().fatal);
        let (url, _) = service(vec![(401, error("no"))]);
        let e = llm(url, true).ask("s", "u").await.unwrap_err();
        assert!(e.fatal && e.message.contains("API key"), "{e}");
        let (url, _) = service(vec![(429, error("You exceeded your current quota"))]);
        assert!(llm(url, false).ask("", "").await.unwrap_err().message.contains("out of credit"));
        assert!(!from_status("x", 529, "").fatal);
    }
}
