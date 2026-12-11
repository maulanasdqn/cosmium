use std::fmt::Write;

use serde_json::Value;

use crate::domain::scraping::validation::Verdict;

fn get_names(v: &Value, key: &str) -> Vec<String> {
    v.get(key)
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .map(ToOwned::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

pub(super) fn evaluate_sannysoft(raw: &str) -> (Verdict, String) {
    let Ok(v) = serde_json::from_str::<Value>(raw) else {
        return (Verdict::Warn, "could not parse the result".into());
    };
    let passed = v.get("passed").and_then(Value::as_u64).unwrap_or(0);
    let failed = get_names(&v, "failed");
    let warn = get_names(&v, "warn");
    let mut detail = format!(
        "{passed} passed, {} warn, {} failed",
        warn.len(),
        failed.len()
    );
    if !failed.is_empty() {
        let _ = write!(detail, " ({})", failed.join(", "));
        return (Verdict::Fail, detail);
    }
    if !warn.is_empty() {
        let _ = write!(detail, " (warn: {})", warn.join(", "));
    }
    if passed < 20 {
        return (Verdict::Warn, detail);
    }
    (Verdict::Pass, detail)
}

pub(super) fn evaluate_browserscan(raw: &str) -> (Verdict, String) {
    let Ok(v) = serde_json::from_str::<Value>(raw) else {
        return (Verdict::Warn, "could not parse the result".into());
    };
    let Some(overall) = v.get("overall").and_then(Value::as_str) else {
        return (Verdict::Warn, "the page showed no test result".into());
    };
    let checks = v.get("checks").and_then(Value::as_u64).unwrap_or(0);
    let flagged = get_names(&v, "flagged");
    let detail = if flagged.is_empty() {
        format!("{overall}, {checks} checks normal")
    } else {
        format!("{overall}, flagged: {}", flagged.join(", "))
    };
    if overall == "Normal" && flagged.is_empty() {
        (Verdict::Pass, detail)
    } else {
        (Verdict::Fail, detail)
    }
}

#[cfg(test)]
mod tests {
    use super::{evaluate_browserscan, evaluate_sannysoft};
    use crate::domain::scraping::validation::Verdict;

    #[test]
    fn sannysoft_fails_on_a_failed_row_and_passes_a_clean_table() {
        let (v, d) = evaluate_sannysoft(r#"{"passed":30,"failed":[],"warn":["plugins"]}"#);
        assert_eq!(v, Verdict::Pass);
        assert!(d.contains("warn: plugins"));
        let (v, d) = evaluate_sannysoft(r#"{"passed":29,"failed":["webdriver"],"warn":[]}"#);
        assert_eq!(v, Verdict::Fail);
        assert!(d.contains("webdriver"));
        assert_eq!(
            evaluate_sannysoft(r#"{"passed":3,"failed":[],"warn":[]}"#).0,
            Verdict::Warn
        );
    }

    #[test]
    fn browserscan_needs_normal_and_no_flags() {
        let ok = r#"{"overall":"Normal","checks":20,"flagged":[]}"#;
        assert_eq!(evaluate_browserscan(ok).0, Verdict::Pass);
        let bad = r#"{"overall":"Robot","checks":20,"flagged":["CDP: Robot"]}"#;
        assert_eq!(evaluate_browserscan(bad).0, Verdict::Fail);
        assert_eq!(evaluate_browserscan(r#"{"overall":null}"#).0, Verdict::Warn);
    }
}
