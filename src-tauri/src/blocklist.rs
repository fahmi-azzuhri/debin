pub fn is_protected(package: &str) -> bool {
    let exact = [
        "apt",
        "dpkg",
        "sudo",
        "systemd",
        "systemd-sysv",
        "libc6",
        "coreutils",
        "bash",
        "policykit-1",
        "pkexec",
        "dbus",
        "network-manager",
        "openssh-client",
        "xorg",
        "wayland",
        "gdm3",
        "sddm",
        "lightdm",
    ];
    if exact.contains(&package) {
        return true;
    }
    ["linux-image-", "linux-headers-", "grub-"]
        .iter()
        .any(|prefix| package.starts_with(prefix))
}

#[cfg(test)]
mod tests {
    use super::is_protected;

    #[test]
    fn blocks_exact_and_wildcard_packages() {
        assert!(is_protected("apt"));
        assert!(is_protected("linux-image-6.1.0-amd64"));
        assert!(is_protected("grub-pc"));
        assert!(!is_protected("firefox"));
    }
}
