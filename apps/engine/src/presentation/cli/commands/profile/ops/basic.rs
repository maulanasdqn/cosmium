use std::path::PathBuf;
use std::sync::Arc;

use anyhow::{Context, Result, bail};

use super::io::{count, print_diagnostics};
use crate::application::use_cases::check_proxy::{fetch_proxy_check, get_proxy_label};
use crate::application::use_cases::list_profiles::ListProfiles;
use crate::application::use_cases::validate_profile::ValidateProfile;
use crate::domain::runtime::profile_to_flags;
use crate::presentation::cli::state::CliState;

pub(crate) async fn validate(
    target: PathBuf,
    strict: bool,
    proxy: Option<&str>,
    state: &CliState,
) -> Result<()> {
    let uc = ValidateProfile::new(Arc::clone(&state.profile_repo));
    let out = uc
        .execute(&target)
        .await
        .with_context(|| format!("validating {}", target.display()))?;

    println!("profile: {}", out.profile.name);
    print_diagnostics(&out.diagnostics);

    let (mut errors, mut warnings) = count(&out.diagnostics);
    if let Some(url) = proxy {
        let label = get_proxy_label(url);
        let Some(check) = fetch_proxy_check(url, &out.profile.locale).await else {
            bail!("proxy {label} did not answer the exit IP lookup; check that the proxy works");
        };
        let exit = &check.exit;
        println!(
            "proxy {label}: exit {} {} {} in {} ms",
            exit.ip, exit.country_code, exit.timezone, exit.latency_ms
        );
        for mismatch in &check.mismatches {
            if mismatch.is_blocking() {
                errors += 1;
                println!("  [ERROR] {:<40} {mismatch}", "proxy");
            } else {
                warnings += 1;
                println!("  [WARN ] {:<40} {mismatch}", "proxy");
            }
        }
    }
    if errors > 0 || (strict && warnings > 0) {
        bail!("profile has unresolved diagnostics");
    }
    Ok(())
}

pub(crate) async fn show(target: PathBuf, state: &CliState) -> Result<()> {
    let profile = state
        .profile_repo
        .load(&target)
        .await
        .with_context(|| format!("loading {}", target.display()))?;
    println!("{}", serde_json::to_string_pretty(&profile)?);
    Ok(())
}

pub(crate) async fn show_flags(target: PathBuf, state: &CliState) -> Result<()> {
    let profile = state
        .profile_repo
        .load(&target)
        .await
        .with_context(|| format!("loading {}", target.display()))?;
    for flag in profile_to_flags(&profile) {
        println!("{flag}");
    }
    Ok(())
}

pub(crate) async fn list(state: &CliState) -> Result<()> {
    let uc = ListProfiles::new(Arc::clone(&state.profile_repo));
    let names = uc.execute().await?;
    if names.is_empty() {
        println!("(no profiles found)");
    } else {
        for n in names {
            println!("{n}");
        }
    }
    Ok(())
}
