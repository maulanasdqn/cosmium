use std::path::Path;

use crate::domain::scraping::MemoryUsage;

const CGROUP_ROOT: &str = "/sys/fs/cgroup";
const V1_UNLIMITED: u64 = 1 << 62;

pub async fn load_memory_usage() -> Option<MemoryUsage> {
    let root = Path::new(CGROUP_ROOT);
    if let Some(usage) = load_v2(root).await {
        return Some(usage);
    }
    load_v1(&root.join("memory")).await
}

async fn load_v2(dir: &Path) -> Option<MemoryUsage> {
    let limit = parse_limit(&read(&dir.join("memory.max")).await?)?;
    let current = read(&dir.join("memory.current"))
        .await?
        .trim()
        .parse()
        .ok()?;
    let stat = read(&dir.join("memory.stat")).await.unwrap_or_default();
    Some(MemoryUsage {
        current,
        inactive_file: find_stat(&stat, "inactive_file").unwrap_or(0),
        limit,
    })
}

async fn load_v1(dir: &Path) -> Option<MemoryUsage> {
    let limit = parse_limit(&read(&dir.join("memory.limit_in_bytes")).await?)?;
    let current = read(&dir.join("memory.usage_in_bytes"))
        .await?
        .trim()
        .parse()
        .ok()?;
    let stat = read(&dir.join("memory.stat")).await.unwrap_or_default();
    Some(MemoryUsage {
        current,
        inactive_file: find_stat(&stat, "total_inactive_file").unwrap_or(0),
        limit,
    })
}

async fn read(path: &Path) -> Option<String> {
    tokio::fs::read_to_string(path).await.ok()
}

fn parse_limit(raw: &str) -> Option<u64> {
    let limit: u64 = raw.trim().parse().ok()?;
    (limit > 0 && limit < V1_UNLIMITED).then_some(limit)
}

fn find_stat(stat: &str, key: &str) -> Option<u64> {
    stat.lines().find_map(|line| {
        let (name, value) = line.split_once(' ')?;
        (name == key).then(|| value.trim().parse().ok()).flatten()
    })
}

#[cfg(test)]
mod tests {
    use super::{find_stat, parse_limit};

    #[test]
    fn unlimited_v2_limit_is_none() {
        assert_eq!(parse_limit("max\n"), None);
    }

    #[test]
    fn unlimited_v1_limit_is_none() {
        assert_eq!(parse_limit("9223372036854771712\n"), None);
    }

    #[test]
    fn parses_a_real_limit() {
        assert_eq!(parse_limit("2147483648\n"), Some(2_147_483_648));
    }

    #[test]
    fn finds_the_exact_stat_key() {
        let stat = "active_file 10\ninactive_file 4096\ntotal_inactive_file 99\n";
        assert_eq!(find_stat(stat, "inactive_file"), Some(4096));
        assert_eq!(find_stat(stat, "total_inactive_file"), Some(99));
        assert_eq!(find_stat(stat, "anon"), None);
    }
}
