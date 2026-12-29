use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use gravpulse_core::hotpath::entities::HotPathCluster;

#[derive(Debug)]
pub struct PromoteOutcome {
    #[allow(dead_code)]
    pub bundle_dir: PathBuf,
    pub slug: String,
    pub syntax_ok: bool,
    pub smoke_ok: bool,
}

fn sanitize_slug(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    let trimmed = cleaned.trim_matches('-').to_string();
    if trimmed.is_empty() {
        "promoted-skill".to_string()
    } else {
        trimmed
    }
}

#[cfg(unix)]
fn set_executable(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    if let Ok(meta) = fs::metadata(path) {
        let mut perms = meta.permissions();
        perms.set_mode(0o755);
        let _ = fs::set_permissions(path, perms);
    }
}

#[cfg(not(unix))]
fn set_executable(_path: &Path) {}

/// Scaffolds `.hotpath/skills/<slug>/{SKILL.md,run.sh,test.sh,manifest.json}` from a HotPathCluster.
pub fn write_skill_bundle(
    repo_root: &Path,
    cluster: &HotPathCluster,
    override_name: Option<&str>,
    run_tests: bool,
) -> Result<PromoteOutcome, String> {
    let slug = sanitize_slug(override_name.unwrap_or(&cluster.slug));
    let bundle_dir = repo_root.join(".hotpath").join("skills").join(&slug);
    fs::create_dir_all(&bundle_dir).map_err(|e| format!("create skill dir: {e}"))?;

    let params_doc = if cluster.parameters.is_empty() {
        "- None (self-contained deterministic script)".to_string()
    } else {
        cluster
            .parameters
            .iter()
            .map(|p| format!("- `{p}` — pass via environment variable or CLI arg"))
            .collect::<Vec<_>>()
            .join("\n")
    };

    let skill_md = format!(
        "---\nname: {slug}\ndescription: Deterministic skill promoted from Hotpath {cid} ({runs} repeated runs).\n---\n\n\
         # {slug}\n\n\
         Promoted by `hotpath promote` from **{runs}** repeated local agent runs (retry rate: **{retry:.0}%**, attributed cost: **${cost:.2}**).\n\n\
         ## Usage\n\n\
         Run the deterministic script instead of re-deriving ad-hoc shell commands:\n\n\
         ```bash\n\
         .hotpath/skills/{slug}/run.sh \"$@\"\n\
         ```\n\n\
         ## Parameters\n\n\
         {params_doc}\n\n\
         ## Normalized Template\n\n\
         ```bash\n\
         {tpl}\n\
         ```\n",
        cid = cluster.cluster_id,
        runs = cluster.invocations,
        retry = cluster.retry_rate,
        cost = cluster.attributed_cost_usd,
        tpl = cluster.normalized_template,
    );

    let run_body = cluster
        .sample_commands
        .first()
        .map(String::as_str)
        .unwrap_or(&cluster.normalized_template);

    let run_sh = format!(
        "#!/usr/bin/env bash\n\
         set -euo pipefail\n\n\
         # Promoted from Hotpath {cid} ({slug})\n\
         if [[ \"${{1:-}}\" == \"--dry-run\" ]]; then\n\
           echo \"[dry-run] {slug}: ready\"\n\
           exit 0\n\
         fi\n\n\
         {run_body}\n",
        cid = cluster.cluster_id,
    );

    let test_sh = format!(
        "#!/usr/bin/env bash\n\
         set -euo pipefail\n\
         DIR=\"$(cd \"$(dirname \"${{BASH_SOURCE[0]}}\")\" && pwd)\"\n\
         bash -n \"$DIR/run.sh\"\n\
         \"$DIR/run.sh\" --dry-run | grep -q \"\\[dry-run\\] {slug}: ready\"\n\
         echo \"smoke test passed: {slug}\"\n"
    );

    let manifest = serde_json::json!({
        "version": "1.0.0",
        "slug": slug,
        "cluster_id": cluster.cluster_id,
        "invocations": cluster.invocations,
        "retry_rate": cluster.retry_rate,
        "attributed_cost_usd": cluster.attributed_cost_usd,
        "estimated_monthly_savings_usd": cluster.estimated_monthly_savings_usd,
        "parameters": cluster.parameters,
    });

    let skill_path = bundle_dir.join("SKILL.md");
    let run_path = bundle_dir.join("run.sh");
    let test_path = bundle_dir.join("test.sh");
    let manifest_path = bundle_dir.join("manifest.json");

    fs::write(&skill_path, skill_md).map_err(|e| format!("write SKILL.md: {e}"))?;
    fs::write(&run_path, run_sh).map_err(|e| format!("write run.sh: {e}"))?;
    fs::write(&test_path, test_sh).map_err(|e| format!("write test.sh: {e}"))?;
    fs::write(
        &manifest_path,
        serde_json::to_string_pretty(&manifest).unwrap_or_default(),
    )
    .map_err(|e| format!("write manifest.json: {e}"))?;

    set_executable(&run_path);
    set_executable(&test_path);

    let mut syntax_ok = true;
    let mut smoke_ok = true;
    if run_tests {
        syntax_ok = Command::new("bash")
            .arg("-n")
            .arg(&run_path)
            .status()
            .is_ok_and(|s| s.success());
        smoke_ok = Command::new("bash")
            .arg(&test_path)
            .status()
            .is_ok_and(|s| s.success());
    }

    Ok(PromoteOutcome {
        bundle_dir,
        slug,
        syntax_ok,
        smoke_ok,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    use tempfile::TempDir;

    #[test]
    fn promotes_cluster_into_passing_skill_bundle() {
        let tmp = TempDir::new().unwrap();
        let cluster = HotPathCluster {
            cluster_id: "cluster-01".to_string(),
            slug: "pg-migration-check".to_string(),
            normalized_template: "psql \"$DATABASE_URL\" -c \"SELECT 1\"".to_string(),
            invocations: 12,
            error_count: 2,
            retry_rate: 16.7,
            attributed_cost_usd: 4.5,
            estimated_monthly_savings_usd: 8.2,
            provider_counts: BTreeMap::new(),
            provider_costs_usd: BTreeMap::new(),
            parameters: vec!["DATABASE_URL".to_string()],
            sample_commands: vec!["echo ok".to_string()],
        };

        let outcome = write_skill_bundle(tmp.path(), &cluster, None, cfg!(unix)).unwrap();
        assert_eq!(outcome.slug, "pg-migration-check");
        assert!(outcome.syntax_ok);
        assert!(outcome.smoke_ok);
        assert!(outcome.bundle_dir.join("SKILL.md").is_file());
        assert!(outcome.bundle_dir.join("run.sh").is_file());
        assert!(outcome.bundle_dir.join("test.sh").is_file());
        assert!(outcome.bundle_dir.join("manifest.json").is_file());
    }
}
