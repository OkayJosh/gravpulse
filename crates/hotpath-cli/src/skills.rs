use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use gravpulse_core::hotpath::manifest_scanner::default_hotpath_dir;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ArchivedSkillRecord {
    pub slug: String,
    /// Original active paths where this skill lived before archiving.
    pub original_paths: Vec<String>,
    /// If the original entry was a symlink, store its target instead of copying/moving the target dir.
    pub symlink_target: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SkillLibraryIndex {
    pub skills: BTreeMap<String, ArchivedSkillRecord>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SkillProfilesStore {
    pub profiles: BTreeMap<String, Vec<String>>,
}

#[derive(Debug, Clone)]
pub struct SkillRoots {
    pub hotpath_dir: PathBuf,
    pub global_skill_dirs: Vec<(String, PathBuf)>,
}

impl SkillRoots {
    pub fn default_local() -> Result<Self, String> {
        let hotpath_dir =
            default_hotpath_dir().ok_or_else(|| "unable to resolve ~/.hotpath".to_string())?;
        let home = dirs::home_dir().ok_or_else(|| "unable to resolve home dir".to_string())?;
        Ok(Self {
            hotpath_dir,
            global_skill_dirs: vec![
                ("antigravity".to_string(), home.join(".gemini/config/skills")),
                ("claude".to_string(), home.join(".claude/skills")),
                ("cursor".to_string(), home.join(".cursor/skills")),
                ("agents".to_string(), home.join(".agents/skills")),
            ],
        })
    }

    pub fn library_dir(&self) -> PathBuf {
        self.hotpath_dir.join("skill-library")
    }

    pub fn index_path(&self) -> PathBuf {
        self.library_dir().join("index.json")
    }

    pub fn profiles_path(&self) -> PathBuf {
        self.hotpath_dir.join("profiles.json")
    }
}

pub fn load_index(roots: &SkillRoots) -> SkillLibraryIndex {
    fs::read_to_string(roots.index_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save_index(roots: &SkillRoots, index: &SkillLibraryIndex) -> Result<(), String> {
    fs::create_dir_all(roots.library_dir()).map_err(|e| format!("create skill-library: {e}"))?;
    let json = serde_json::to_string_pretty(index).map_err(|e| e.to_string())?;
    fs::write(roots.index_path(), format!("{json}\n")).map_err(|e| format!("write index.json: {e}"))
}

pub fn load_profiles(roots: &SkillRoots) -> SkillProfilesStore {
    fs::read_to_string(roots.profiles_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save_profiles(roots: &SkillRoots, store: &SkillProfilesStore) -> Result<(), String> {
    fs::create_dir_all(&roots.hotpath_dir).map_err(|e| format!("create ~/.hotpath: {e}"))?;
    let json = serde_json::to_string_pretty(store).map_err(|e| e.to_string())?;
    fs::write(roots.profiles_path(), format!("{json}\n"))
        .map_err(|e| format!("write profiles.json: {e}"))
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<(), String> {
    fs::create_dir_all(dst).map_err(|e| format!("create {}: {e}", dst.display()))?;
    for entry in fs::read_dir(src)
        .map_err(|e| format!("read {}: {e}", src.display()))?
        .flatten()
    {
        let from = entry.path();
        let to = dst.join(entry.file_name());
        if from.is_dir() {
            copy_dir_recursive(&from, &to)?;
        } else {
            fs::copy(&from, &to).map_err(|e| format!("copy {}: {e}", from.display()))?;
        }
    }
    Ok(())
}

fn move_dir_safely(src: &Path, dst: &Path) -> Result<(), String> {
    if fs::rename(src, dst).is_ok() {
        return Ok(());
    }
    copy_dir_recursive(src, dst)?;
    fs::remove_dir_all(src).map_err(|e| format!("cleanup {}: {e}", src.display()))
}

#[cfg(unix)]
fn create_symlink(src: &Path, dst: &Path) -> Result<(), String> {
    if dst.symlink_metadata().is_ok() {
        if dst.is_dir() && !dst.is_symlink() {
            return Err(format!(
                "refusing to overwrite real directory at {}",
                dst.display()
            ));
        }
        fs::remove_file(dst).map_err(|e| format!("remove old link {}: {e}", dst.display()))?;
    }
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("create {}: {e}", parent.display()))?;
    }
    std::os::unix::fs::symlink(src, dst)
        .map_err(|e| format!("symlink {} -> {}: {e}", dst.display(), src.display()))
}

#[cfg(not(unix))]
fn create_symlink(src: &Path, dst: &Path) -> Result<(), String> {
    copy_dir_recursive(src, dst)
}

/// Moves a skill out of active global `skills/` folders into `~/.hotpath/skill-library/<slug>/`
/// (reversibly, preserving symlinks and original paths in `index.json`).
pub fn archive_skill(roots: &SkillRoots, slug: &str, dry_run: bool) -> Result<Vec<PathBuf>, String> {
    let clean_slug = slug.strip_prefix("skill:").unwrap_or(slug).trim();
    if clean_slug.is_empty() || clean_slug.contains('/') || clean_slug.contains("..") {
        return Err(format!("invalid skill slug: {slug}"));
    }

    let mut found: Vec<PathBuf> = Vec::new();
    for (_, dir) in &roots.global_skill_dirs {
        let candidate = dir.join(clean_slug);
        if candidate.symlink_metadata().is_ok() {
            found.push(candidate);
        }
    }

    if found.is_empty() {
        return Ok(Vec::new());
    }
    if dry_run {
        return Ok(found);
    }

    fs::create_dir_all(roots.library_dir()).map_err(|e| e.to_string())?;
    let mut index = load_index(roots);
    let record = index
        .skills
        .entry(clean_slug.to_string())
        .or_insert_with(|| ArchivedSkillRecord {
            slug: clean_slug.to_string(),
            original_paths: Vec::new(),
            symlink_target: None,
        });

    let lib_entry = roots.library_dir().join(clean_slug);

    for active_path in &found {
        let path_str = active_path.to_string_lossy().to_string();
        if !record.original_paths.contains(&path_str) {
            record.original_paths.push(path_str);
        }
        let meta = fs::symlink_metadata(active_path)
            .map_err(|e| format!("stat {}: {e}", active_path.display()))?;
        if meta.file_type().is_symlink() {
            let target = fs::read_link(active_path)
                .map_err(|e| format!("readlink {}: {e}", active_path.display()))?;
            // Only record external symlink targets; if it already points into skill-library, just unlink.
            if !target.starts_with(roots.library_dir()) && record.symlink_target.is_none() {
                record.symlink_target = Some(target.to_string_lossy().to_string());
            }
            fs::remove_file(active_path)
                .map_err(|e| format!("unlink {}: {e}", active_path.display()))?;
        } else if !lib_entry.exists() {
            move_dir_safely(active_path, &lib_entry)?;
        } else {
            // Library already holds canonical copy; remove duplicate active dir.
            fs::remove_dir_all(active_path)
                .map_err(|e| format!("remove {}: {e}", active_path.display()))?;
        }
    }

    save_index(roots, &index)?;
    Ok(found)
}

/// Activates a skill from `~/.hotpath/skill-library/<slug>/` (or an active global skill)
/// into either its original global harness dirs or the current repo's `.claude/.cursor/.agents/skills/`.
pub fn use_skill(
    roots: &SkillRoots,
    slug: &str,
    repo_root: Option<&Path>,
    explicit_targets: Option<&[String]>,
) -> Result<Vec<PathBuf>, String> {
    let clean_slug = slug.strip_prefix("skill:").unwrap_or(slug).trim();
    let index = load_index(roots);
    let record = index.skills.get(clean_slug);
    let lib_entry = roots.library_dir().join(clean_slug);

    // Resolve the canonical source directory to symlink.
    let source_path = if lib_entry.is_dir() {
        lib_entry
    } else if let Some(sym_target) = record.and_then(|r| r.symlink_target.as_ref()) {
        PathBuf::from(sym_target)
    } else if let Some(existing) = roots
        .global_skill_dirs
        .iter()
        .map(|(_, d)| d.join(clean_slug))
        .find(|p| p.exists())
    {
        existing
    } else {
        return Err(format!(
            "skill `{clean_slug}` not found in ~/.hotpath/skill-library/ or active global skills"
        ));
    };

    let mut destinations: Vec<PathBuf> = Vec::new();
    if let Some(repo) = repo_root {
        let targets: Vec<String> = explicit_targets
            .map(|t| t.to_vec())
            .unwrap_or_else(|| vec!["claude".into(), "cursor".into(), "agents".into()]);
        for t in targets {
            let sub = match t.to_ascii_lowercase().as_str() {
                "claude" | "claude-code" => ".claude/skills",
                "cursor" => ".cursor/skills",
                "agents" | "codex" => ".agents/skills",
                _ => continue,
            };
            destinations.push(repo.join(sub).join(clean_slug));
        }
    } else if let Some(targets) = explicit_targets {
        for t in targets {
            let lower = t.to_ascii_lowercase();
            if let Some((_, dir)) = roots
                .global_skill_dirs
                .iter()
                .find(|(name, _)| *name == lower)
            {
                destinations.push(dir.join(clean_slug));
            }
        }
    } else if let Some(rec) = record {
        for orig in &rec.original_paths {
            destinations.push(PathBuf::from(orig));
        }
    } else {
        // Default to Antigravity global skills dir if no prior record exists.
        if let Some((_, dir)) = roots.global_skill_dirs.first() {
            destinations.push(dir.join(clean_slug));
        }
    }

    if destinations.is_empty() {
        return Err(format!("no target directories resolved for `{clean_slug}`"));
    }

    let mut linked = Vec::new();
    for dest in destinations {
        if dest == source_path {
            continue;
        }
        create_symlink(&source_path, &dest)?;
        linked.push(dest);
    }
    Ok(linked)
}

/// Deactivates a skill from repo skill dirs (`--repo`) or archives it back out of global `skills/`.
pub fn unuse_skill(
    roots: &SkillRoots,
    slug: &str,
    repo_root: Option<&Path>,
) -> Result<Vec<PathBuf>, String> {
    let clean_slug = slug.strip_prefix("skill:").unwrap_or(slug).trim();
    if let Some(repo) = repo_root {
        let mut removed = Vec::new();
        for sub in [".claude/skills", ".cursor/skills", ".agents/skills"] {
            let p = repo.join(sub).join(clean_slug);
            if let Ok(meta) = fs::symlink_metadata(&p) {
                if meta.file_type().is_symlink() {
                    fs::remove_file(&p).map_err(|e| format!("unlink {}: {e}", p.display()))?;
                    removed.push(p);
                }
            }
        }
        return Ok(removed);
    }
    archive_skill(roots, clean_slug, false)
}

/// Lists all skills in `~/.hotpath/skill-library/` with active/parked status.
pub fn list_library(roots: &SkillRoots) -> Vec<(String, bool, Vec<String>)> {
    let index = load_index(roots);
    let mut slugs: BTreeSet<String> = index.skills.keys().cloned().collect();
    if let Ok(entries) = fs::read_dir(roots.library_dir()) {
        for e in entries.flatten() {
            if e.path().is_dir() {
                if let Some(name) = e.file_name().to_str() {
                    slugs.insert(name.to_string());
                }
            }
        }
    }

    slugs
        .into_iter()
        .map(|slug| {
            let active_in: Vec<String> = roots
                .global_skill_dirs
                .iter()
                .filter(|(_, d)| d.join(&slug).symlink_metadata().is_ok())
                .map(|(name, _)| name.clone())
                .collect();
            let is_active = !active_in.is_empty();
            (slug, is_active, active_in)
        })
        .collect()
}

/// Applies a named profile, optionally parking all other active global skills (`exclusive`).
pub fn apply_profile(
    roots: &SkillRoots,
    name: &str,
    repo_root: Option<&Path>,
    exclusive: bool,
) -> Result<(Vec<String>, Vec<String>), String> {
    let store = load_profiles(roots);
    let Some(profile_skills) = store.profiles.get(name) else {
        return Err(format!(
            "profile `{name}` not found (run `hotpath profile list`)"
        ));
    };

    let wanted: BTreeSet<String> = profile_skills
        .iter()
        .map(|s| s.strip_prefix("skill:").unwrap_or(s).to_string())
        .collect();

    let mut parked = Vec::new();
    if exclusive && repo_root.is_none() {
        // Archive any active global skill not in this profile.
        let mut active_global: BTreeSet<String> = BTreeSet::new();
        for (_, dir) in &roots.global_skill_dirs {
            if let Ok(entries) = fs::read_dir(dir) {
                for e in entries.flatten() {
                    if let Some(slug) = e.file_name().to_str() {
                        if !wanted.contains(slug) {
                            active_global.insert(slug.to_string());
                        }
                    }
                }
            }
        }
        for slug in active_global {
            if !archive_skill(roots, &slug, false)?.is_empty() {
                parked.push(slug);
            }
        }
    }

    let mut activated = Vec::new();
    for slug in &wanted {
        let linked = use_skill(roots, slug, repo_root, None)?;
        if !linked.is_empty() || repo_root.is_none() {
            activated.push(slug.clone());
        }
    }

    Ok((activated, parked))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn test_roots(tmp: &TempDir) -> SkillRoots {
        SkillRoots {
            hotpath_dir: tmp.path().join(".hotpath"),
            global_skill_dirs: vec![
                ("antigravity".into(), tmp.path().join("gemini_skills")),
                ("agents".into(), tmp.path().join("agents_skills")),
            ],
        }
    }

    #[test]
    fn archives_and_restores_skill_reversibly_and_supports_exclusive_profiles() {
        let tmp = TempDir::new().unwrap();
        let roots = test_roots(&tmp);

        // Create two global skills.
        let s1 = roots.global_skill_dirs[0].1.join("ui-design");
        let s2 = roots.global_skill_dirs[0].1.join("cloudflare");
        fs::create_dir_all(&s1).unwrap();
        fs::create_dir_all(&s2).unwrap();
        fs::write(s1.join("SKILL.md"), "# ui-design\n").unwrap();
        fs::write(s2.join("SKILL.md"), "# cloudflare\n").unwrap();

        // Archive cloudflare -> moved into skill-library, removed from active dir.
        let archived = archive_skill(&roots, "cloudflare", false).unwrap();
        assert_eq!(archived.len(), 1);
        assert!(!s2.exists());
        assert!(roots.library_dir().join("cloudflare/SKILL.md").is_file());

        // Restore cloudflare via `use` -> symlinked back to active dir.
        let restored = use_skill(&roots, "cloudflare", None, None).unwrap();
        assert_eq!(restored.len(), 1);
        assert!(s2.join("SKILL.md").is_file());

        // Save profile `design` with only `ui-design` and apply `--exclusive`.
        let mut store = SkillProfilesStore::default();
        store
            .profiles
            .insert("design".into(), vec!["ui-design".into()]);
        save_profiles(&roots, &store).unwrap();

        let (activated, parked) = apply_profile(&roots, "design", None, true).unwrap();
        assert_eq!(activated, vec!["ui-design"]);
        assert_eq!(parked, vec!["cloudflare"]);
        assert!(s1.join("SKILL.md").is_file());
        assert!(s2.symlink_metadata().is_err());

        // Project `cloudflare` into a specific repo only (--repo) without touching global!
        let repo = tmp.path().join("my-repo");
        fs::create_dir_all(&repo).unwrap();
        let repo_links = use_skill(&roots, "cloudflare", Some(&repo), None).unwrap();
        assert_eq!(repo_links.len(), 3);
        assert!(repo.join(".claude/skills/cloudflare/SKILL.md").is_file());
        assert!(s2.symlink_metadata().is_err()); // still parked globally!
    }
}
