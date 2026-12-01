//! Built-in Git version control & semantic project diffing for Kagari projects.

use crate::core::timeline::Project;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::process::Command;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitCommitEntry {
    pub hash: String,
    pub short_hash: String,
    pub subject: String,
    pub author: String,
    pub date: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GitRepoStatus {
    pub initialized: bool,
    pub branch: String,
    pub branches: Vec<String>,
    pub dirty: bool,
    pub commits: Vec<GitCommitEntry>,
    pub diff_summary: String,
}

const DEFAULT_GITIGNORE: &str = "\
# Kagari Studio temporary & cache files
.kagari-cache/
frames/
proxy/
renders/
autosave/
*.tmp
.DS_Store
";

fn git_cmd(dir: &Path) -> Command {
    let mut cmd = Command::new("git");
    cmd.current_dir(dir)
        .env("GIT_TERMINAL_PROMPT", "0");
    cmd
}

fn run_git_output(dir: &Path, args: &[&str]) -> Result<String, String> {
    let out = git_cmd(dir)
        .args(args)
        .output()
        .map_err(|e| format!("git 実行失敗: {e}"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_owned();
        return Err(if err.is_empty() {
            format!("git {:?} failed ({})", args, out.status)
        } else {
            err
        });
    }
    Ok(String::from_utf8_lossy(&out.stdout).to_string())
}

pub fn init_project_git_repo(dir: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("ディレクトリ作成失敗: {e}"))?;
    if run_git_output(dir, &["rev-parse", "--is-inside-work-tree"]).is_err() {
        if run_git_output(dir, &["init", "-b", "main"]).is_err() {
            run_git_output(dir, &["init"])?;
        }
    }
    let ignore_path = dir.join(".gitignore");
    if !ignore_path.exists() {
        std::fs::write(&ignore_path, DEFAULT_GITIGNORE)
            .map_err(|e| format!(".gitignore 作成失敗: {e}"))?;
    }
    if run_git_output(dir, &["config", "user.name"])
        .map(|s| s.trim().is_empty())
        .unwrap_or(true)
    {
        let _ = run_git_output(dir, &["config", "--local", "user.name", "Kagari Studio"]);
    }
    if run_git_output(dir, &["config", "user.email"])
        .map(|s| s.trim().is_empty())
        .unwrap_or(true)
    {
        let _ = run_git_output(
            dir,
            &["config", "--local", "user.email", "studio@kagari.local"],
        );
    }
    Ok(())
}

pub fn commit_project_checkpoint(dir: &Path, message: &str) -> Result<String, String> {
    let trimmed = message.trim();
    if trimmed.is_empty() {
        return Err("コミットメッセージを入力してください".to_owned());
    }
    init_project_git_repo(dir)?;
    run_git_output(dir, &["add", "-A"])?;
    let porcelain = run_git_output(dir, &["status", "--porcelain"])?;
    if porcelain.trim().is_empty() {
        return Err("コミットする変更がありません".to_owned());
    }
    run_git_output(dir, &["commit", "-m", trimmed])?;
    let short = run_git_output(dir, &["rev-parse", "--short", "HEAD"])
        .unwrap_or_default()
        .trim()
        .to_owned();
    Ok(short)
}

pub fn switch_or_create_branch(dir: &Path, branch: &str) -> Result<(), String> {
    let name = branch.trim();
    if name.is_empty() || name.contains(char::is_whitespace) || name.starts_with('-') {
        return Err("有効なブランチ名を入力してください".to_owned());
    }
    if run_git_output(dir, &["rev-parse", "--verify", name]).is_ok() {
        run_git_output(dir, &["checkout", name])?;
    } else {
        run_git_output(dir, &["checkout", "-b", name])?;
    }
    Ok(())
}

pub fn checkout_commit_to_project_file(
    dir: &Path,
    rev: &str,
    project_file: &Path,
) -> Result<(), String> {
    let clean_rev = rev.trim();
    if clean_rev.is_empty() || clean_rev.starts_with('-') {
        return Err("有効なコミットハッシュを指定してください".to_owned());
    }
    let rel = project_file
        .strip_prefix(dir)
        .unwrap_or(project_file);
    let rel_str = rel.to_string_lossy();
    run_git_output(dir, &["checkout", clean_rev, "--", &rel_str])?;
    Ok(())
}

pub fn summarize_project_semantic_diff(old_proj: &Project, new_proj: &Project) -> String {
    let old_comps: HashMap<&str, &crate::core::timeline::Composition> = old_proj
        .compositions
        .iter()
        .map(|c| (c.id.as_str(), c))
        .collect();
    let new_comps: HashMap<&str, &crate::core::timeline::Composition> = new_proj
        .compositions
        .iter()
        .map(|c| (c.id.as_str(), c))
        .collect();

    let mut notes = Vec::new();
    for new_c in &new_proj.compositions {
        let Some(old_c) = old_comps.get(new_c.id.as_str()) else {
            notes.push(format!("+コンポ「{}」", new_c.name));
            continue;
        };
        let old_layers: HashMap<&str, &crate::core::timeline::Layer> =
            old_c.layers.iter().map(|l| (l.id.as_str(), l)).collect();
        let new_ids: HashSet<&str> = new_c.layers.iter().map(|l| l.id.as_str()).collect();
        let mut added = Vec::new();
        let mut modified = Vec::new();
        let mut removed = Vec::new();
        for nl in &new_c.layers {
            match old_layers.get(nl.id.as_str()) {
                None => added.push(nl.name.as_str()),
                Some(ol) => {
                    let same = serde_json::to_string(ol).ok() == serde_json::to_string(nl).ok();
                    if !same {
                        modified.push(nl.name.as_str());
                    }
                }
            }
        }
        for ol in &old_c.layers {
            if !new_ids.contains(ol.id.as_str()) {
                removed.push(ol.name.as_str());
            }
        }
        let mut parts = Vec::new();
        if !added.is_empty() {
            parts.push(format!("+追加({})", added.join(",")));
        }
        if !modified.is_empty() {
            parts.push(format!("~変更({})", modified.join(",")));
        }
        if !removed.is_empty() {
            parts.push(format!("-削除({})", removed.join(",")));
        }
        if !parts.is_empty() {
            notes.push(format!("「{}」: {}", new_c.name, parts.join(" / ")));
        }
    }
    for old_c in &old_proj.compositions {
        if !new_comps.contains_key(old_c.id.as_str()) {
            notes.push(format!("-コンポ「{}」", old_c.name));
        }
    }
    if notes.is_empty() {
        "未コミットの差分はありません".to_owned()
    } else {
        notes.join(" | ")
    }
}

pub fn inspect_project_git_status(
    dir: &Path,
    current_project: Option<&Project>,
    project_file: Option<&Path>,
) -> GitRepoStatus {
    let Ok(inside) = run_git_output(dir, &["rev-parse", "--is-inside-work-tree"]) else {
        return GitRepoStatus::default();
    };
    if inside.trim() != "true" {
        return GitRepoStatus::default();
    }
    let branch = run_git_output(dir, &["rev-parse", "--abbrev-ref", "HEAD"])
        .map(|s| s.trim().to_owned())
        .unwrap_or_else(|_| "main".to_owned());
    let branches = run_git_output(dir, &["branch", "--format=%(refname:short)"])
        .map(|s| {
            s.lines()
                .map(str::trim)
                .filter(|l| !l.is_empty())
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();
    let dirty = run_git_output(dir, &["status", "--porcelain"])
        .map(|s| !s.trim().is_empty())
        .unwrap_or(false);
    let commits = run_git_output(
        dir,
        &[
            "log",
            "-n",
            "25",
            "--format=%H\t%h\t%s\t%an\t%ad",
            "--date=short",
        ],
    )
    .map(|raw| {
        raw.lines()
            .filter_map(|line| {
                let mut cols = line.splitn(5, '\t');
                Some(GitCommitEntry {
                    hash: cols.next()?.to_owned(),
                    short_hash: cols.next()?.to_owned(),
                    subject: cols.next()?.to_owned(),
                    author: cols.next()?.to_owned(),
                    date: cols.next()?.to_owned(),
                })
            })
            .collect()
    })
    .unwrap_or_default();

    let diff_summary = match (current_project, project_file) {
        (Some(cur), Some(pf)) => {
            let rel = pf.strip_prefix(dir).unwrap_or(pf);
            let spec = format!("HEAD:{}", rel.to_string_lossy());
            match run_git_output(dir, &["show", &spec])
                .ok()
                .and_then(|json| crate::core::project_migration::load_project_migrated(&json).ok())
            {
                Some(head_proj) => summarize_project_semantic_diff(&head_proj, cur),
                None if dirty => "初回コミット待ちの変更があります".to_owned(),
                None => "コミット履歴なし".to_owned(),
            }
        }
        _ if dirty => "未コミットの変更があります".to_owned(),
        _ => "未コミットの差分はありません".to_owned(),
    };

    GitRepoStatus {
        initialized: true,
        branch,
        branches,
        dirty,
        commits,
        diff_summary,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::project_migration::save_project_atomic_from;
    use crate::core::timeline::{Layer, LayerType};

    #[test]
    fn git_repo_init_commit_semantic_diff_branch_and_restore_work() {
        let dir = std::env::temp_dir().join(format!("kagari_git_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let pf = dir.join("project.json");

        let mut proj = Project::default();
        save_project_atomic_from(&proj, None, &pf).unwrap();

        init_project_git_repo(&dir).unwrap();
        assert!(dir.join(".gitignore").exists());
        let h1 = commit_project_checkpoint(&dir, "初期構成").unwrap();
        assert!(!h1.is_empty());

        // Add a layer and verify semantic diff reports it before second commit
        proj.active_composition_mut().layers.push(Layer::new(
            "l_title".to_owned(),
            "タイトル帯".to_owned(),
            LayerType::Null,
            120,
        ));
        let st = inspect_project_git_status(&dir, Some(&proj), Some(&pf));
        assert!(st.initialized);
        assert!(st.diff_summary.contains("タイトル帯"));

        save_project_atomic_from(&proj, None, &pf).unwrap();
        let _h2 = commit_project_checkpoint(&dir, "タイトル追加").unwrap();

        // Create feature branch and verify switch
        switch_or_create_branch(&dir, "alt-cut").unwrap();
        let st_branch = inspect_project_git_status(&dir, Some(&proj), Some(&pf));
        assert_eq!(st_branch.branch, "alt-cut");
        assert_eq!(st_branch.commits.len(), 2);

        // Restore first commit project file onto working tree
        checkout_commit_to_project_file(&dir, &h1, &pf).unwrap();
        let restored = crate::core::project_migration::load_project_migrated(
            &std::fs::read_to_string(&pf).unwrap(),
        )
        .unwrap();
        assert!(!restored
            .active_composition()
            .layers
            .iter()
            .any(|l| l.id == "l_title"));

        let _ = std::fs::remove_dir_all(&dir);
    }
}
