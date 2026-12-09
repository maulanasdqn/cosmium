use std::time::Duration;

use chromiumoxide::Page;
use chromiumoxide::cdp::browser_protocol::input::{DispatchKeyEventParams, DispatchKeyEventType};
use rand::Rng;

const IKI_MIN_MS: u64 = 45;
const IKI_MAX_MS: u64 = 130;
const HOLD_MIN_MS: u64 = 30;
const HOLD_MAX_MS: u64 = 80;
const PAUSE_CHANCE: f64 = 0.08;
const PAUSE_MIN_MS: u64 = 200;
const PAUSE_MAX_MS: u64 = 500;
const FAST_DIGRAPHS: &[&str] = &[
    "th", "he", "in", "er", "an", "re", "on", "at", "en", "nd", "ti", "es", "or", "te", "of", "it",
    "al", "ar", "st", "to", "nt", "is", "ng",
];
const DIGRAPH_SPEEDUP_MS: u64 = 20;

fn char_to_code(ch: char) -> (String, i64) {
    match ch {
        'a'..='z' => (
            format!("Key{}", ch.to_ascii_uppercase()),
            ch.to_ascii_uppercase() as i64,
        ),
        'A'..='Z' => (format!("Key{ch}"), ch as i64),
        '0'..='9' => (format!("Digit{ch}"), ch as i64),
        ' ' => ("Space".into(), 32),
        '.' => ("Period".into(), 190),
        ',' => ("Comma".into(), 188),
        '-' | '_' => ("Minus".into(), 189),
        '=' => ("Equal".into(), 187),
        '/' => ("Slash".into(), 191),
        '@' => ("Digit2".into(), 50),
        ':' | ';' => ("Semicolon".into(), 186),
        '\'' | '"' => ("Quote".into(), 222),
        _ => ("Unidentified".into(), 0),
    }
}

const fn key_evt(
    kind: DispatchKeyEventType,
    key: Option<String>,
    text: Option<String>,
    code: String,
    vk: i64,
    commands: Option<Vec<String>>,
) -> DispatchKeyEventParams {
    DispatchKeyEventParams {
        r#type: kind,
        text,
        unmodified_text: None,
        code: Some(code),
        key,
        windows_virtual_key_code: Some(vk),
        native_virtual_key_code: Some(vk),
        modifiers: None,
        timestamp: None,
        key_identifier: None,
        auto_repeat: None,
        is_keypad: None,
        is_system_key: None,
        location: None,
        commands,
    }
}

async fn type_char(page: &Page, ch: char, hold_ms: u64) {
    let (code, vk) = char_to_code(ch);
    let key_str = ch.to_string();

    let down = key_evt(
        DispatchKeyEventType::KeyDown,
        Some(key_str.clone()),
        Some(key_str.clone()),
        code.clone(),
        vk,
        None,
    );
    let _ = page.execute(down).await;

    let chr = key_evt(
        DispatchKeyEventType::Char,
        Some(key_str.clone()),
        Some(key_str.clone()),
        code.clone(),
        vk,
        None,
    );
    let _ = page.execute(chr).await;

    tokio::time::sleep(Duration::from_millis(hold_ms)).await;

    let up = key_evt(
        DispatchKeyEventType::KeyUp,
        Some(key_str),
        None,
        code,
        vk,
        None,
    );
    let _ = page.execute(up).await;
}

fn is_fast_digraph(a: char, b: char) -> bool {
    let pair = [a.to_ascii_lowercase() as u8, b.to_ascii_lowercase() as u8];
    FAST_DIGRAPHS.iter().any(|d| d.as_bytes() == pair)
}

struct KeyPlan {
    iki: u64,
    hold: u64,
}

fn plan_keystrokes(chars: &[char]) -> Vec<KeyPlan> {
    let mut rng = rand::rng();
    chars
        .iter()
        .enumerate()
        .map(|(i, ch)| {
            let mut iki = rng.random_range(IKI_MIN_MS..=IKI_MAX_MS);
            if i > 0 {
                if let Some(&prev) = chars.get(i - 1) {
                    if is_fast_digraph(prev, *ch) {
                        iki = iki.saturating_sub(DIGRAPH_SPEEDUP_MS);
                    }
                }
            }
            if rng.random_bool(PAUSE_CHANCE) {
                iki += rng.random_range(PAUSE_MIN_MS..=PAUSE_MAX_MS);
            }
            KeyPlan {
                iki,
                hold: rng.random_range(HOLD_MIN_MS..=HOLD_MAX_MS),
            }
        })
        .collect()
}

pub async fn type_text(page: &Page, text: &str) {
    let chars: Vec<char> = text.chars().collect();
    let plans = plan_keystrokes(&chars);
    for (ch, plan) in chars.into_iter().zip(plans) {
        type_char(page, ch, plan.hold).await;
        tokio::time::sleep(Duration::from_millis(plan.iki)).await;
    }
}

pub async fn clear_field(page: &Page, selector: &str) {
    let js = format!(
        "(() => {{ const el = document.querySelector({}); if (el) {{ el.focus(); el.select(); }} }})()",
        serde_json::to_string(selector).unwrap_or_default()
    );
    let _ = page.evaluate(js).await;
    tokio::time::sleep(Duration::from_millis(50)).await;

    let del = key_evt(
        DispatchKeyEventType::KeyDown,
        Some("Backspace".into()),
        None,
        "Backspace".into(),
        8,
        Some(vec!["deleteBackward".into()]),
    );
    let _ = page.execute(del).await;
    tokio::time::sleep(Duration::from_millis(50)).await;

    let del_up = key_evt(
        DispatchKeyEventType::KeyUp,
        Some("Backspace".into()),
        None,
        "Backspace".into(),
        8,
        None,
    );
    let _ = page.execute(del_up).await;
    tokio::time::sleep(Duration::from_millis(30)).await;
}
