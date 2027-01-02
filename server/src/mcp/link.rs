//! An open link to one MCP server.

use std::collections::HashMap;
use std::error::Error;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::http::{HeaderName, HeaderValue, StatusCode};
use fennec_core::mcp::{Reach, Tool, Trouble};
use fennec_core::step::Shot;
use fennec_core::text::tail;
use fennec_engine::protocol::Returned;
use reqwest::redirect::{Attempt, Policy};
use rmcp::model::{CallToolRequestParams, CallToolResult, ContentBlock, ResourceContents};
use rmcp::service::{ClientInitializeError, RoleClient, RunningService, ServiceError};
use rmcp::transport::auth::AuthClient;
use rmcp::transport::streamable_http_client::StreamableHttpClientTransportConfig;
use rmcp::transport::{StreamableHttpClientTransport, TokioChildProcess};
use rmcp::{ServiceExt, model};
use serde_json::{Map, Value, json};
use tokio::io::AsyncReadExt;
use tokio::process::{ChildStderr, Command};
use tokio::runtime::Handle;
use tokio::time::{sleep, timeout};

use crate::mcp::login::{Keeper, resume};
use crate::stop::Stop;
use crate::store::lock;

/// Longest wait for a server at an address.
pub const NEAR: Duration = Duration::from_secs(15);
/// Longest wait for a program to start: the first time, it may be downloaded.
const FAR: Duration = Duration::from_secs(90);
/// Longest wait for the last words of a program that left.
const LAST_WORDS: Duration = Duration::from_secs(1);
/// Longest call.
const CALL: Duration = Duration::from_secs(300);
/// How often a call looks whether it has to stop.
const PULSE: Duration = Duration::from_millis(100);
/// Most redirections followed for a request.
const DETOURS: usize = 5;
/// Characters worth keeping of what a program complains about.
const COMPLAINTS: usize = 400;

/// A link that is open. Dropped, it closes, and the program it started ends.
pub struct Link {
    /// Who speaks to the server.
    service: RunningService<RoleClient, ()>,
    /// What runs it.
    runtime: Handle,
}

impl Link {
    /// Opens a link, and reads what the server can do. `keeper` has the login of the user to it, if any.
    pub fn open(
        runtime: &Handle,
        reach: &Reach,
        keeper: Option<Keeper>,
    ) -> Result<(Self, Vec<Tool>), Trouble> {
        let complaints = Complaints::default();
        let opening = async {
            let service = match reach {
                Reach::Http { url, headers } => {
                    let config = StreamableHttpClientTransportConfig::with_uri(url.as_str())
                        .custom_headers(sent(headers.iter())?);
                    let login = match keeper {
                        Some(keeper) => resume(keeper).await.map_err(|error| told(&error))?,
                        None => None,
                    };
                    let service = if let Some(login) = login {
                        let client = AuthClient::new(client()?, login);
                        let transport = StreamableHttpClientTransport::with_client(client, config);
                        ().serve(transport).await
                    } else {
                        ().serve(StreamableHttpClientTransport::from_config(config))
                            .await
                    };
                    service.map_err(|error| shut(&error))?
                }
                Reach::Command { command, args, env } => {
                    let mut program = Command::new(command);
                    program.args(args).envs(env);
                    let started = TokioChildProcess::builder(program)
                        .stderr(std::process::Stdio::piped())
                        .spawn();
                    let (program, errors) =
                        started.map_err(|error| format!("{command} cannot start: {error}"))?;
                    let reading =
                        errors.map(|errors| runtime.spawn(complaints.clone().follow(errors)));
                    match ().serve(program).await {
                        Ok(service) => service,
                        Err(error) => {
                            // It can have left before what it said of it was read.
                            if let Some(reading) = reading {
                                let _ = timeout(LAST_WORDS, reading).await;
                            }
                            return Err(told(&error).into());
                        }
                    }
                }
            };
            let tools = service.list_all_tools().await;
            let tools = tools.map_err(|error| refused(&error))?;
            Ok((service, tools.into_iter().map(tool).collect()))
        };
        let longest = match reach {
            Reach::Http { .. } => NEAR,
            Reach::Command { .. } => FAR,
        };
        let opened = runtime.block_on(async { timeout(longest, opening).await });
        let late = || Err(format!("no answer after {} seconds", longest.as_secs()).into());
        let (service, tools) = opened
            .unwrap_or_else(|_| late())
            .map_err(|trouble: Trouble| Trouble {
                why: complaints.after(trouble.why),
                ..trouble
            })?;
        let runtime = runtime.clone();
        Ok((Self { service, runtime }, tools))
    }

    /// Whether the server left.
    pub fn is_closed(&self) -> bool {
        self.service.is_closed() || self.service.is_transport_closed()
    }

    /// Uses a tool. A refusal of the server is an answer; the error says why there is none, for the user.
    pub fn call(
        &self,
        tool: &str,
        args: Map<String, Value>,
        stop: &Stop,
    ) -> Result<Returned, Trouble> {
        let request = CallToolRequestParams::new(tool.to_owned()).with_arguments(args);
        let stopped = async {
            while !stop.is_set() {
                sleep(PULSE).await;
            }
        };
        self.runtime.block_on(async {
            tokio::select! {
                () = stopped => Ok(failed("Stopped by the user.".into())),
                () = sleep(CALL) => {
                    let longest = CALL.as_secs();
                    Ok(failed(format!("No answer after {longest} seconds. It may still be done.")))
                }
                done = self.service.call_tool(request) => match done {
                    Ok(result) => Ok(returned(result)),
                    Err(ServiceError::McpError(refusal)) => Ok(failed(refusal.message.into())),
                    Err(error) => Err(refused(&error)),
                },
            }
        })
    }
}

/// The end of what a program complains about: it says why it left better than a closed pipe does.
#[derive(Clone, Default)]
struct Complaints(Arc<Mutex<String>>);

impl Complaints {
    /// Reads them to the end: a full pipe would hold the program.
    async fn follow(self, mut errors: ChildStderr) {
        let mut bytes = [0; 4096];
        while let Ok(read @ 1..) = errors.read(&mut bytes).await {
            let mut kept = lock(&self.0);
            kept.push_str(&String::from_utf8_lossy(&bytes[..read]));
            let end = tail(&kept, COMPLAINTS).to_owned();
            *kept = end;
        }
    }

    /// Why there is no link, with the last of them.
    fn after(&self, why: String) -> String {
        match lock(&self.0).trim() {
            "" => why,
            said => format!("{why}\n{said}"),
        }
    }
}

/// What could not be done.
pub fn failed(why: String) -> Returned {
    Returned {
        text: why,
        failed: true,
        ..Returned::default()
    }
}

/// Speaks for a login. As the client rmcp makes by itself, it only follows a server to another of its own addresses.
fn client() -> Result<reqwest::Client, String> {
    let follow = |attempt: Attempt| {
        let kept = [
            StatusCode::TEMPORARY_REDIRECT,
            StatusCode::PERMANENT_REDIRECT,
        ];
        let before = attempt.previous().last().map(reqwest::Url::origin);
        let own = before == Some(attempt.url().origin()) && kept.contains(&attempt.status());
        if own && attempt.previous().len() <= DETOURS {
            attempt.follow()
        } else {
            attempt.stop()
        }
    };
    let client = reqwest::Client::builder()
        // A connection used again waits 40 ms for nothing when the last answer was not read to its end.
        .pool_max_idle_per_host(0)
        .redirect(Policy::custom(follow));
    client.build().map_err(|error| told(&error))
}

/// Why a link does not open.
fn shut(error: &ClientInitializeError) -> Trouble {
    Trouble {
        why: told(error),
        login: error.is_authorization_required() || error.auth_challenge().is_some(),
    }
}

/// Why a request has no answer.
fn refused(error: &ServiceError) -> Trouble {
    Trouble {
        why: told(error),
        login: error.is_authorization_required() || error.auth_challenge().is_some(),
    }
}

/// An error with its causes, each one said once.
pub fn told(error: &dyn Error) -> String {
    let mut said = error.to_string();
    let mut cause = error.source();
    while let Some(error) = cause {
        let more = error.to_string();
        if !said.contains(&more) {
            said = format!("{said}: {more}");
        }
        cause = error.source();
    }
    said
}

/// The headers to send. The ones the protocol sets are left to it.
fn sent<'a>(
    headers: impl Iterator<Item = (&'a String, &'a String)>,
) -> Result<HashMap<HeaderName, HeaderValue>, String> {
    let ours = |name: &str| {
        let name = name.to_ascii_lowercase();
        name == "accept" || name == "content-type" || name.starts_with("mcp-")
    };
    let read = headers
        .filter(|(name, _)| !ours(name))
        .map(|(name, value)| {
            // The value is not said: it is a secret most of the time.
            let bad = || format!("the header {name} cannot be sent");
            let mut value = HeaderValue::from_str(value).map_err(|_| bad())?;
            value.set_sensitive(true);
            Ok((HeaderName::try_from(name).map_err(|_| bad())?, value))
        });
    read.collect()
}

/// A tool, as we keep it.
fn tool(given: model::Tool) -> Tool {
    let reads = given.annotations.and_then(|hints| hints.read_only_hint);
    Tool {
        name: given.name.into(),
        about: given.description.unwrap_or_default().into(),
        takes: json!(given.input_schema),
        reads: reads == Some(true),
    }
}

/// What a tool gave, as the engine takes it: one text, and the first picture.
fn returned(result: CallToolResult) -> Returned {
    let (mut texts, mut picture) = (Vec::new(), None);
    for block in result.content {
        match block {
            ContentBlock::Text(said) => texts.push(said.text),
            ContentBlock::Image(image) if picture.is_none() => {
                picture = Some(Shot {
                    mime: image.mime_type,
                    data: image.data,
                });
            }
            ContentBlock::Resource(held) => match held.resource {
                ResourceContents::TextResourceContents { text, .. } => texts.push(text),
                _ => texts.push("[a file that is not a text]".into()),
            },
            ContentBlock::ResourceLink(link) => texts.push(link.uri),
            _ => texts.push("[something that cannot be read here]".into()),
        }
    }
    if let (true, Some(value)) = (texts.is_empty(), result.structured_content) {
        texts.push(value.to_string());
    }
    Returned {
        text: texts.join("\n"),
        picture,
        exit: None,
        failed: result.is_error == Some(true),
    }
}
