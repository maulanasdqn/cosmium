use std::path::PathBuf;
use std::sync::Arc;

use anyhow::{Result, anyhow};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};

use super::ToolContext;
use crate::application::use_cases::open_session::{OpenSession, OpenSessionInput};
use crate::domain::scraping::ProxyGuard;
use crate::domain::scraping::request::ProxyConfig;

const DEFAULT_WAIT_MS: u64 = 1000;
const DEFAULT_MAX_CHARS: u64 = 20_000;

pub(super) async fn call_tool(ctx: &ToolContext, params: &Value) -> Value {
    let name = params
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let args = params
        .get("arguments")
        .cloned()
        .unwrap_or_else(|| json!({}));
    match run_tool(ctx, name, &args).await {
        Ok(content) => json!({ "content": content, "isError": false }),
        Err(e) => {
            let mut message = e.to_string();
            for cause in e.chain().skip(1) {
                message.push_str(": ");
                message.push_str(&cause.to_string());
            }
            json!({ "content": [text(message)], "isError": true })
        }
    }
}

fn text(s: impl Into<String>) -> Value {
    json!({ "type": "text", "text": s.into() })
}

fn get_str<'a>(args: &'a Value, key: &str) -> Result<&'a str> {
    args.get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| anyhow!("the argument {key} is missing or is not a string"))
}

fn get_flag(args: &Value, key: &str) -> bool {
    args.get(key).and_then(Value::as_bool).unwrap_or(false)
}

async fn run_tool(ctx: &ToolContext, name: &str, args: &Value) -> Result<Vec<Value>> {
    let control = &ctx.control;
    match name {
        "list_profiles" => {
            let mut names = ctx.profile_repo.list().await?;
            names.sort();
            Ok(vec![text(names.join("\n"))])
        }
        "open_browser" => {
            let uc = OpenSession::new(Arc::clone(&ctx.profile_repo), Arc::clone(control.store()));
            let info = uc
                .execute(OpenSessionInput {
                    profile: PathBuf::from(get_str(args, "profile")?),
                    binary: ctx.binary.clone(),
                    proxy: args
                        .get("proxy")
                        .and_then(Value::as_str)
                        .map(|url| ProxyConfig {
                            url: url.to_owned(),
                        }),
                    headful: get_flag(args, "headful"),
                    geo_sync: get_flag(args, "geo_sync"),
                    proxy_guard: ProxyGuard::default(),
                })
                .await?;
            Ok(vec![text(serde_json::to_string_pretty(&info)?)])
        }
        "list_browsers" => {
            let sessions = control.store().list().await;
            Ok(vec![text(serde_json::to_string_pretty(&sessions)?)])
        }
        "close_browser" => {
            let id = get_str(args, "session_id")?;
            if control.close(id).await {
                Ok(vec![text(format!("closed browser session {id}"))])
            } else {
                Err(anyhow!("browser session {id} is not open"))
            }
        }
        _ => run_page_tool(ctx, name, args).await,
    }
}

async fn run_page_tool(ctx: &ToolContext, name: &str, args: &Value) -> Result<Vec<Value>> {
    let control = &ctx.control;
    let id = get_str(args, "session_id")?;
    match name {
        "navigate" => {
            let wait = args
                .get("wait_ms")
                .and_then(Value::as_u64)
                .unwrap_or(DEFAULT_WAIT_MS);
            let nav = control.navigate(id, get_str(args, "url")?, wait).await?;
            Ok(vec![text(serde_json::to_string_pretty(&nav)?)])
        }
        "get_text" => {
            let max = args
                .get("max_chars")
                .and_then(Value::as_u64)
                .unwrap_or(DEFAULT_MAX_CHARS);
            let max = usize::try_from(max).unwrap_or(usize::MAX);
            Ok(vec![text(control.text(id, max).await?)])
        }
        "screenshot" => {
            let bytes = control.screenshot(id).await?;
            Ok(vec![
                json!({ "type": "image", "data": STANDARD.encode(bytes), "mimeType": "image/jpeg" }),
            ])
        }
        "click" => {
            let selector = get_str(args, "selector")?;
            control
                .click(get_str(args, "session_id")?, selector)
                .await?;
            Ok(vec![text(format!("clicked {selector}"))])
        }
        "type_text" => {
            let selector = get_str(args, "selector")?;
            control
                .type_text(
                    get_str(args, "session_id")?,
                    selector,
                    get_str(args, "text")?,
                )
                .await?;
            Ok(vec![text(format!("typed into {selector}"))])
        }
        "evaluate" => {
            let value = control.evaluate(id, get_str(args, "expression")?).await?;
            Ok(vec![text(value.to_string())])
        }
        other => Err(anyhow!("the tool {other} does not exist; call tools/list")),
    }
}
