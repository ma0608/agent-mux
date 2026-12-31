use crate::ipc::protocol::AgentLaunchProfile;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

pub const ENV_CONFIG_PATH: &str = "AGENT_MUX_CONFIG";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkspaceConfig {
    #[serde(skip, default = "WorkspaceConfig::config_file_path")]
    pub file_path: PathBuf,
    #[serde(default)]
    pub layout: LayoutState,
    #[serde(default)]
    pub projects: Vec<ProjectEntry>,
    #[serde(default)]
    pub custom_agents: Vec<AgentLaunchProfile>,
    #[serde(default)]
    pub saved_sessions: Vec<SavedSessionEntry>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    Light,
    #[default]
    #[serde(other)]
    Dark,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TextDensity {
    Compact,
    Roomy,
    #[default]
    #[serde(other)]
    Comfortable,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LayoutState {
    #[serde(default = "default_sidebar_width")]
    pub sidebar_width: u16,
    #[serde(default = "default_true")]
    pub show_hook_drawer: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hook_drawer_height: Option<u16>,
    #[serde(default = "default_language")]
    pub language: String,
    #[serde(default)]
    pub theme: Theme,
    #[serde(default = "default_terminal_font")]
    pub font_family: String,
    #[serde(default = "default_font_size")]
    pub font_size: u16,
    #[serde(default)]
    pub text_density: TextDensity,
    #[serde(default = "default_grid_mode")]
    pub grid_mode: String,
    // Column divider and up to two row dividers, in thousandths of the stage.
    #[serde(default)]
    pub pane_sizes: std::collections::BTreeMap<String, [u16; 3]>,
    #[serde(default)]
    // TOML arrays cannot contain null: 0 is vacant, N refers to saved_sessions[N - 1].
    pub pane_slots: Vec<usize>,
    #[serde(default)]
    pub main_slot: Option<usize>,
    #[serde(default)]
    pub active_session: Option<usize>,
    #[serde(default)]
    pub sidebar_cursor: usize,
}

fn default_sidebar_width() -> u16 {
    290
}

fn default_true() -> bool {
    true
}

fn default_language() -> String {
    "zh".to_string()
}

pub fn default_terminal_font() -> String {
    detect_windows_terminal_font().unwrap_or_else(|| "JetBrainsMono NF".to_string())
}

fn default_font_size() -> u16 {
    14
}

pub fn default_grid_mode() -> String {
    "single".to_string()
}

pub fn normalize_grid_mode(mode: &str) -> &'static str {
    match mode.trim() {
        "split-h" => "split-h",
        "split-v" => "split-v",
        "main-stack" => "main-stack",
        "grid-4" => "grid-4",
        _ => "single",
    }
}

pub fn grid_mode_slot_count(mode: &str) -> usize {
    match normalize_grid_mode(mode) {
        "split-h" | "split-v" => 2,
        "main-stack" => 3,
        "grid-4" => 4,
        _ => 1,
    }
}

impl Default for LayoutState {
    fn default() -> Self {
        Self {
            sidebar_width: default_sidebar_width(),
            show_hook_drawer: true,
            hook_drawer_height: None,
            language: default_language(),
            theme: Theme::default(),
            font_family: default_terminal_font(),
            font_size: default_font_size(),
            text_density: TextDensity::default(),
            grid_mode: default_grid_mode(),
            pane_sizes: Default::default(),
            pane_slots: Vec::new(),
            main_slot: None,
            active_session: None,
            sidebar_cursor: 0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SavedSessionEntry {
    pub project_path: PathBuf,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resume_id: Option<String>,
    pub profile: AgentLaunchProfile,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto_title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent_title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_title: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ProjectEntry {
    pub name: String,
    pub path: PathBuf,
    #[serde(default)]
    pub collapsed: bool,
}

impl ProjectEntry {
    pub fn from_path(path: impl Into<PathBuf>) -> Self {
        let raw = path.into();
        let canonical = dunce_normalize(&raw);
        let name = canonical
            .file_name()
            .and_then(|n| n.to_str())
            .filter(|s| !s.is_empty())
            .unwrap_or("workspace")
            .to_string();
        Self {
            name,
            path: canonical,
            collapsed: false,
        }
    }

    pub fn git_branch(&self) -> Option<String> {
        read_git_branch(&self.path)
    }
}

impl WorkspaceConfig {
    pub fn config_file_path() -> PathBuf {
        if let Ok(custom) = std::env::var(ENV_CONFIG_PATH) {
            let trimmed = custom.trim();
            if !trimmed.is_empty() {
                return PathBuf::from(trimmed);
            }
        }
        if let Ok(appdata) = std::env::var("APPDATA") {
            return PathBuf::from(appdata)
                .join("agent-mux")
                .join("workspaces.toml");
        }
        if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
            return PathBuf::from(xdg)
                .join("agent-mux")
                .join("workspaces.toml");
        }
        if let Ok(home) = std::env::var("HOME").or_else(|_| std::env::var("USERPROFILE")) {
            return PathBuf::from(home)
                .join(".config")
                .join("agent-mux")
                .join("workspaces.toml");
        }
        std::env::temp_dir()
            .join("agent-mux")
            .join("workspaces.toml")
    }

    pub fn load_or_init(cwd: &Path, add_cwd: bool) -> Self {
        let path = Self::config_file_path();
        let mut cfg = fs::read_to_string(&path)
            .ok()
            .and_then(|s| toml::from_str::<WorkspaceConfig>(&s).ok())
            .unwrap_or_else(|| WorkspaceConfig {
                file_path: path.clone(),
                layout: LayoutState::default(),
                projects: Vec::new(),
                custom_agents: Vec::new(),
                saved_sessions: Vec::new(),
            });

        cfg.file_path = path;
        if cfg.layout.sidebar_width < 180 {
            cfg.layout.sidebar_width = 290;
        } else {
            cfg.layout.sidebar_width = cfg.layout.sidebar_width.clamp(200, 560);
        }
        if cfg.layout.language != "en" && cfg.layout.language != "zh" {
            cfg.layout.language = "zh".to_string();
        }
        if cfg.layout.font_family.trim().is_empty() {
            cfg.layout.font_family = default_terminal_font();
        }
        cfg.layout.font_size = cfg.layout.font_size.clamp(10, 28);
        cfg.layout.grid_mode = normalize_grid_mode(&cfg.layout.grid_mode).to_string();

        if !add_cwd && !cfg.projects.is_empty() {
            return cfg;
        }
        let cwd_entry = ProjectEntry::from_path(cwd);
        if !cfg
            .projects
            .iter()
            .any(|p| paths_equal(&p.path, &cwd_entry.path))
        {
            cfg.projects.push(cwd_entry);
            let _ = cfg.save();
        }
        cfg
    }

    pub fn ensure_project_path(&mut self, dir: &Path) -> Option<usize> {
        if !dir.exists() || !dir.is_dir() {
            return None;
        }
        let normalized = dunce_normalize(dir);
        if let Some(idx) = self
            .projects
            .iter()
            .position(|p| paths_equal(&p.path, &normalized))
        {
            return Some(idx);
        }
        self.projects.push(ProjectEntry::from_path(normalized));
        Some(self.projects.len() - 1)
    }

    pub fn add_project(&mut self, raw_input: &str) -> Result<usize> {
        let trimmed = raw_input.trim().trim_matches('"');
        anyhow::ensure!(!trimmed.is_empty(), "Project path cannot be empty");
        let candidate = PathBuf::from(trimmed);
        let resolved = if candidate.is_absolute() {
            candidate
        } else {
            std::env::current_dir()
                .unwrap_or_else(|_| PathBuf::from("."))
                .join(candidate)
        };
        anyhow::ensure!(
            resolved.exists() && resolved.is_dir(),
            "Directory does not exist: {}",
            resolved.display()
        );

        let entry = ProjectEntry::from_path(resolved);
        if let Some(idx) = self
            .projects
            .iter()
            .position(|p| paths_equal(&p.path, &entry.path))
        {
            return Ok(idx);
        }
        self.projects.push(entry);
        let _ = self.save();
        Ok(self.projects.len() - 1)
    }

    pub fn remove_project(&mut self, index: usize) {
        if index < self.projects.len() && self.projects.len() > 1 {
            self.projects.remove(index);
            let _ = self.save();
        }
    }

    pub fn upsert_custom_agent(&mut self, profile: AgentLaunchProfile) {
        if let Some(existing) = self
            .custom_agents
            .iter_mut()
            .find(|a| a.label.eq_ignore_ascii_case(&profile.label))
        {
            *existing = profile;
        } else {
            self.custom_agents.push(profile);
        }
        let _ = self.save();
    }

    pub fn remove_custom_agent(&mut self, index: usize) -> Option<AgentLaunchProfile> {
        if index < self.custom_agents.len() {
            let removed = self.custom_agents.remove(index);
            let _ = self.save();
            Some(removed)
        } else {
            None
        }
    }

    pub fn save(&self) -> Result<()> {
        let path = &self.file_path;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .with_context(|| format!("Failed to create config dir {}", parent.display()))?;
        }
        let body = toml::to_string_pretty(self).context("Failed to serialize workspaces.toml")?;
        fs::write(path, body)
            .with_context(|| format!("Failed to write {}", path.display()))?;
        Ok(())
    }
}

/// Normalize path without Windows `\\?\` verbatim prefix that breaks some Node/CLI tools.
pub fn dunce_normalize(path: &Path) -> PathBuf {
    match fs::canonicalize(path) {
        Ok(canon) => {
            let s = canon.to_string_lossy();
            if let Some(unc) = s.strip_prefix(r"\\?\UNC\") {
                PathBuf::from(format!(r"\\{unc}"))
            } else if let Some(stripped) = s.strip_prefix(r"\\?\") {
                PathBuf::from(stripped)
            } else {
                canon
            }
        }
        Err(_) => path.to_path_buf(),
    }
}

pub fn paths_equal(a: &Path, b: &Path) -> bool {
    if cfg!(windows) {
        a.to_string_lossy()
            .replace('\\', "/")
            .eq_ignore_ascii_case(&b.to_string_lossy().replace('\\', "/"))
    } else {
        a == b
    }
}

/// Auto-detects the user's configured font face from Windows Terminal `settings.json` if present.
pub fn detect_windows_terminal_font() -> Option<String> {
    if !cfg!(windows) {
        return None;
    }
    let local_app = PathBuf::from(std::env::var_os("LOCALAPPDATA")?);
    let mut candidates = vec![
        local_app
            .join("Microsoft")
            .join("Windows Terminal")
            .join("settings.json"),
    ];
    if let Ok(entries) = fs::read_dir(local_app.join("Packages")) {
        for entry in entries.flatten() {
            let name = entry.file_name();
            if name.to_string_lossy().starts_with("Microsoft.WindowsTerminal") {
                candidates.push(entry.path().join("LocalState").join("settings.json"));
            }
        }
    }

    for path in candidates {
        let Ok(raw) = fs::read_to_string(&path) else {
            continue;
        };
        for line in raw.lines() {
            let trimmed = line.trim();
            if let Some(rest) = trimmed.strip_prefix("\"face\"")
                && let Some((_, val_part)) = rest.split_once(':')
            {
                let cleaned = val_part
                    .trim()
                    .trim_end_matches(',')
                    .trim()
                    .trim_matches('"')
                    .trim();
                if !cleaned.is_empty() {
                    return Some(cleaned.to_string());
                }
            }
        }
    }
    None
}

/// Fast zero-subprocess `.git/HEAD` reader (supports standard repos and git worktrees).
pub fn read_git_branch(project_dir: &Path) -> Option<String> {
    let dot_git = project_dir.join(".git");
    let head_path = if dot_git.is_dir() {
        dot_git.join("HEAD")
    } else if dot_git.is_file() {
        let content = fs::read_to_string(&dot_git).ok()?;
        let gitdir = content.trim().strip_prefix("gitdir:")?.trim();
        let resolved = Path::new(gitdir);
        if resolved.is_absolute() {
            resolved.join("HEAD")
        } else {
            project_dir.join(resolved).join("HEAD")
        }
    } else {
        return None;
    };

    let head = fs::read_to_string(head_path).ok()?;
    let trimmed = head.trim();
    if let Some(reference) = trimmed.strip_prefix("ref:") {
        let r = reference.trim();
        Some(r.strip_prefix("refs/heads/").unwrap_or(r).to_string())
    } else if trimmed.len() >= 7 {
        Some(trimmed[..7].to_string())
    } else {
        None
    }
}
