use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum AppSource {
    Apt,
    Flatpak,
    Appimage,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledApp {
    pub id: String,
    pub name: String,
    pub package_name: String,
    pub source: AppSource,
    pub version: String,
    pub arch: Option<String>,
    pub size_bytes: Option<u64>,
    pub icon_path: Option<String>,
    pub desktop_file: Option<String>,
    pub executable_path: Option<String>,
    pub is_protected: bool,
    pub is_system_package: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LeftoverItem {
    pub id: String,
    pub path: String,
    pub category: String,
    pub size_bytes: u64,
    pub default_checked: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AptPlan {
    pub packages_to_remove: Vec<String>,
    pub packages_to_autoremove: Vec<String>,
    pub disk_space_freed: String,
}
