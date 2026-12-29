use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug)]
pub struct SyncEntry {
    #[allow(dead_code)]
    pub slug: String,
    pub target_name: String,
    pub dest_path: PathBuf,
}

fn target_dir(repo_root: &Path, target: &str) -> Option<(&'static str, PathBuf)> {
    match target.trim().to_ascii_lowercase().as_str() {
        "claude" | "claude-code" => Some(("Claude Code", repo_root.join(".claude/skills"))),
        "cursor" => Some(("Cursor", repo_root.join(".cursor/skills"))),
        "agents" | "codex" => Some(("Codex CLI", repo_root.join(".agents/skills"))),
        _ => None,
    }
}

#[cfg(unix)]
fn link_or_copy_dir(src: &Path, dest: &Path) -> Result<(), String> {
    if dest.exists() || dest.symlink_metadata().is_ok() {
        if dest.is_dir() && !dest.is_symlink() {
            fs::remove_dir_all(dest).map_err(|e| format!("remove old dir: {e}"))?;
        } else {
            fs::remove_file(dest).map_err(|e| format!("remove old link: {e}"))?;
        }
    }
    std::os::unix::fs::symlink(src, dest).map_err(|e| format!("symlink {}: {e}", dest.display()))
}

#[cfg(not(unix))]
fn link_or_copy_dir(src: &Path, dest: &Path) -> Result<(), String> {
    fs::create_dir_all(dest).map_err(|e| e.to_string())?;
    for entry in fs::read_dir(src).map_err(|e| e.to_string())?.flatten() {
        let from = entry.path();
        let to = dest.join(entry.file_name());
        if from.is_file() {
            fs::copy(&from, &to).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

/// Projects all skill bundles under `.hotpath/skills/` into the requested harness directories.
pub fn sync_skill_bundles(
    repo_root: &Path,
    targets: &[String],
) -> Result<Vec<SyncEntry>, String> {
    let skills_root = repo_root.join(".hotpath").join("skills");
    if !skills_root.is_dir() {
        return Ok(Vec::new());
    }

    let mut slugs = Vec::new();
    for entry in fs::read_dir(&skills_root)
        .map_err(|e| format!("read .hotpath/skills: {e}"))?
        .flatten()
    {
        let p = entry.path();
        if p.is_dir() && p.join("SKILL.md").is_file() {
            if let Some(name) = p.file_name().and_then(|n| n.to_str()) {
                slugs.push((name.to_string(), p));
            }
        }
    }
    slugs.sort_by(|a, b| a.0.cmp(&b.0));

    let mut synced = Vec::new();
    for target in targets {
        let Some((label, dest_root)) = target_dir(repo_root, target) else {
            continue;
        };
        fs::create_dir_all(&dest_root)
            .map_err(|e| format!("create {}: {e}", dest_root.display()))?;
        for (slug, src_path) in &slugs {
            let dest = dest_root.join(slug);
            link_or_copy_dir(src_path, &dest)?;
            synced.push(SyncEntry {
                slug: slug.clone(),
                target_name: label.to_string(),
                dest_path: dest,
            });
        }
    }

    Ok(synced)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn syncs_hotpath_skills_to_all_three_harnesses() {
        let tmp = TempDir::new().unwrap();
        let skill_dir = tmp.path().join(".hotpath/skills/pg-migration-check");
        fs::create_dir_all(&skill_dir).unwrap();
        fs::write(skill_dir.join("SKILL.md"), "# pg-migration-check\n").unwrap();

        let targets = vec![
            "claude".to_string(),
            "cursor".to_string(),
            "agents".to_string(),
        ];
        let entries = sync_skill_bundles(tmp.path(), &targets).unwrap();
        assert_eq!(entries.len(), 3);
        assert!(tmp.path().join(".claude/skills/pg-migration-check/SKILL.md").is_file());
        assert!(tmp.path().join(".cursor/skills/pg-migration-check/SKILL.md").is_file());
        assert!(tmp.path().join(".agents/skills/pg-migration-check/SKILL.md").is_file());
    }
}
