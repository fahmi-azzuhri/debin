use super::super::models::AptPlan;
use std::process::Command;

pub fn simulate(package: &str, purge: bool) -> Result<AptPlan, String> {
    if !is_valid_package_name(package) {
        return Err("Invalid Debian package name".to_owned());
    }
    let output = Command::new("apt-get")
        .args(["-s", if purge { "purge" } else { "remove" }, package])
        .env("LC_ALL", "C")
        .env("DEBIAN_FRONTEND", "noninteractive")
        .output()
        .map_err(|e| format!("apt-get unavailable: {e}"))?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_owned());
    }
    let mut plan = parse(&String::from_utf8_lossy(&output.stdout));
    plan.packages_to_autoremove = simulate_autoremove()?;
    Ok(plan)
}

pub fn simulate_autoremove() -> Result<Vec<String>, String> {
    let autoremove = Command::new("apt-get")
        .args(["-s", "autoremove"])
        .env("LC_ALL", "C")
        .env("DEBIAN_FRONTEND", "noninteractive")
        .output()
        .map_err(|e| format!("Unable to simulate autoremove: {e}"))?;
    if !autoremove.status.success() {
        return Err(String::from_utf8_lossy(&autoremove.stderr)
            .trim()
            .to_owned());
    }
    Ok(parse(&String::from_utf8_lossy(&autoremove.stdout)).packages_to_remove)
}

pub fn parse(text: &str) -> AptPlan {
    let mut removed = Vec::new();
    let mut autoremove = Vec::new();
    let mut disk = "Unavailable".to_owned();
    let mut section: Option<&str> = None;
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("The following packages will be REMOVED") {
            section = Some("removed");
            continue;
        } else if trimmed.starts_with("The following packages will be autoremoved") {
            section = Some("autoremoved");
            continue;
        } else if trimmed.starts_with("The following additional packages")
            || trimmed.starts_with("The following NEW packages")
            || trimmed.starts_with("The following upgrades")
        {
            section = None;
            continue;
        } else if trimmed.contains(" disk space freed")
            || trimmed.contains(" disk space will be freed")
        {
            if let Some((_, estimate)) = trimmed.split_once(',') {
                disk = estimate
                    .trim()
                    .trim_end_matches('.')
                    .trim_end_matches(" disk space will be freed")
                    .trim_end_matches(" disk space freed")
                    .to_owned();
            }
        } else if trimmed.starts_with("Need to get ") || trimmed.starts_with("After this operation")
        {
            continue;
        } else if section.is_some()
            && (line.starts_with(' ') || line.starts_with('\t'))
            && !trimmed.is_empty()
        {
            for token in trimmed.split_whitespace() {
                let pkg = token.trim_end_matches(',');
                if !pkg.is_empty() && !pkg.ends_with(':') {
                    match section {
                        Some("removed") => removed.push(pkg.to_owned()),
                        Some("autoremoved") => autoremove.push(pkg.to_owned()),
                        _ => {}
                    }
                }
            }
        } else if section.is_some()
            && (trimmed.is_empty() || !(line.starts_with(' ') || line.starts_with('\t')))
        {
            section = None;
        }
    }
    removed.sort();
    removed.dedup();
    autoremove.sort();
    autoremove.dedup();
    AptPlan {
        packages_to_remove: removed,
        packages_to_autoremove: autoremove,
        disk_space_freed: disk,
    }
}

pub fn is_valid_package_name(package: &str) -> bool {
    let (name, architecture) = match package.split_once(':') {
        Some((name, architecture)) if !architecture.is_empty() => (name, architecture),
        Some(_) => return false,
        None => (package, ""),
    };
    !name.is_empty()
        && name.bytes().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || b"+.-".contains(&byte)
        })
        && (name.as_bytes()[0].is_ascii_lowercase() || name.as_bytes()[0].is_ascii_digit())
        && (architecture.is_empty()
            || architecture.bytes().all(|byte| {
                byte.is_ascii_lowercase() || byte.is_ascii_digit() || b"-".contains(&byte)
            }))
}

pub fn same_removal_lists(reviewed: &AptPlan, current: &AptPlan) -> bool {
    reviewed.packages_to_remove == current.packages_to_remove
        && reviewed.packages_to_autoremove == current.packages_to_autoremove
}

#[cfg(test)]
mod tests {
    use super::{is_valid_package_name, parse, same_removal_lists};

    #[test]
    fn parses_removal_plan() {
        let text = "The following packages will be REMOVED:\n  firefox firefox-l10n-id\n0 upgraded, 0 newly installed, 2 to remove.\nAfter this operation, 100 MB disk space will be freed.\n";
        let plan = parse(text);
        assert_eq!(plan.packages_to_remove, vec!["firefox", "firefox-l10n-id"]);
        assert_eq!(plan.disk_space_freed, "100 MB");
    }

    #[test]
    fn rejects_invalid_package_names() {
        assert!(!is_valid_package_name("--purge"));
        assert!(!is_valid_package_name("firefox;rm"));
        assert!(is_valid_package_name("firefox:amd64"));
    }

    #[test]
    fn plan_guard_compares_removal_lists_not_estimates() {
        let reviewed = parse("The following packages will be REMOVED:\n  firefox\n");
        let same_packages_different_estimate =
            parse("The following packages will be REMOVED:\n  firefox\nAfter this operation, 1 MB disk space freed.\n");
        let changed_packages = parse("The following packages will be REMOVED:\n  chromium\n");
        assert!(same_removal_lists(
            &reviewed,
            &same_packages_different_estimate
        ));
        assert!(!same_removal_lists(&reviewed, &changed_packages));
    }
}
