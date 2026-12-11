//! Studio GUI handlers and UI binding sync for built-in Git version management.

use super::*;
use kagari_vfx::core::project_git::{
    checkout_commit_to_project_file, commit_project_checkpoint, init_project_git_repo,
    inspect_project_git_status, switch_or_create_branch,
};

impl KagariStudio {
    fn git_repo_dir_and_file(&self) -> (std::path::PathBuf, Option<std::path::PathBuf>) {
        if let Some(pf) = self.project_file_path.as_ref() {
            let dir = pf
                .parent()
                .filter(|p| !p.as_os_str().is_empty())
                .map(std::path::Path::to_path_buf)
                .unwrap_or_else(|| expand_home_path(self.project_dir.trim()));
            return (dir, Some(pf.clone()));
        }
        let dir = expand_home_path(self.project_dir.trim());
        let fallback_dir = if dir.as_os_str().is_empty() {
            std::env::temp_dir().join("kagari_studio_project")
        } else {
            dir
        };
        (fallback_dir, None)
    }

    pub(crate) fn refresh_git_status(&mut self) {
        let (dir, pf) = self.git_repo_dir_and_file();
        self.git_repo_status =
            inspect_project_git_status(&dir, Some(&self.project_model), pf.as_deref());
        if self.git_branch_input.is_empty() && !self.git_repo_status.branch.is_empty() {
            self.git_branch_input = self.git_repo_status.branch.clone();
        }
        self.sync_bindings_logged();
    }

    pub(crate) fn git_init_repo(&mut self) {
        let (dir, _) = self.git_repo_dir_and_file();
        match init_project_git_repo(&dir) {
            Ok(()) => {
                self.git_status_feedback =
                    "Git 管理を開始しました (.gitignore 生成済み)".to_owned();
                self.refresh_git_status();
            }
            Err(err) => {
                self.git_status_feedback = format!("Git 初期化失敗: {err}");
                self.sync_bindings_logged();
            }
        }
    }

    pub(crate) fn collect_project_files_action(&mut self) {
        let (dir, existing_pf) = self.git_repo_dir_and_file();
        let filename = existing_pf
            .as_ref()
            .and_then(|p| p.file_name())
            .and_then(|n| n.to_str())
            .unwrap_or("project.json");
        match kagari_vfx::core::project_collect::collect_project_files(
            &self.project_model,
            self.project_file_path.as_deref(),
            &dir,
            filename,
        ) {
            Ok(report) => {
                self.project_file_path = Some(report.project_file);
                self.git_status_feedback = format!(
                    "素材収集完了: {}件コピー (未発見 {}件)",
                    report.copied_assets, report.missing_assets
                );
                self.refresh_git_status();
            }
            Err(err) => {
                self.git_status_feedback = err;
                self.sync_bindings_logged();
            }
        }
    }

    pub(crate) fn git_commit_checkpoint(&mut self) {
        let (dir, existing_pf) = self.git_repo_dir_and_file();
        let pf = existing_pf.unwrap_or_else(|| dir.join("project.json"));
        if let Err(err) = std::fs::create_dir_all(&dir) {
            self.git_status_feedback = format!("保存先作成失敗: {err}");
            self.sync_bindings_logged();
            return;
        }
        if let Err(err) = kagari_vfx::core::project_migration::save_project_atomic_from(
            &self.project_model,
            self.project_file_path.as_deref(),
            &pf,
        ) {
            self.git_status_feedback = format!("プロジェクト保存失敗: {err}");
            self.sync_bindings_logged();
            return;
        }
        self.project_file_path = Some(pf);
        self.project_is_dirty = false;
        let msg = if self.git_commit_message.trim().is_empty() {
            "チェックポイント保存".to_owned()
        } else {
            self.git_commit_message.trim().to_owned()
        };
        match commit_project_checkpoint(&dir, &msg) {
            Ok(hash) => {
                self.git_commit_message.clear();
                self.git_status_feedback = format!("コミット完了 ({hash})");
                self.refresh_git_status();
            }
            Err(err) => {
                self.git_status_feedback = err;
                self.sync_bindings_logged();
            }
        }
    }

    pub(crate) fn git_switch_branch(&mut self) {
        let (dir, pf) = self.git_repo_dir_and_file();
        let branch = self.git_branch_input.clone();
        match switch_or_create_branch(&dir, &branch) {
            Ok(()) => {
                if let Some(ref path) = pf {
                    if path.exists() {
                        let name = self.project_name.clone();
                        let _ = self.load_project_file(path, &name);
                    }
                }
                self.git_status_feedback = format!("ブランチ「{}」へ切替", branch.trim());
                self.refresh_git_status();
            }
            Err(err) => {
                self.git_status_feedback = err;
                self.sync_bindings_logged();
            }
        }
    }

    pub(crate) fn git_restore_commit(&mut self, rev: &str) {
        let (dir, pf) = self.git_repo_dir_and_file();
        let Some(path) = pf else {
            self.git_status_feedback = "復元対象のプロジェクトファイルがありません".to_owned();
            self.sync_bindings_logged();
            return;
        };
        match checkout_commit_to_project_file(&dir, rev, &path) {
            Ok(()) => {
                let name = self.project_name.clone();
                match self.load_project_file(&path, &name) {
                    Ok(()) => {
                        self.git_status_feedback = format!("リビジョン {rev} を復元しました");
                    }
                    Err(err) => {
                        self.git_status_feedback = format!("再読込失敗: {err}");
                    }
                }
                self.refresh_git_status();
            }
            Err(err) => {
                self.git_status_feedback = err;
                self.sync_bindings_logged();
            }
        }
    }

    pub(crate) fn sync_git_bindings(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        self.ui.set_binding(
            "git_initialized",
            Value::Bool(self.git_repo_status.initialized),
        )?;
        self.ui.set_binding(
            "git_branch",
            Value::String(self.git_repo_status.branch.clone()),
        )?;
        self.ui
            .set_binding("git_dirty", Value::Bool(self.git_repo_status.dirty))?;
        self.ui.set_binding(
            "git_commit_message",
            Value::String(self.git_commit_message.clone()),
        )?;
        self.ui.set_binding(
            "git_branch_input",
            Value::String(self.git_branch_input.clone()),
        )?;
        self.ui.set_binding(
            "git_diff_summary",
            Value::String(self.git_repo_status.diff_summary.clone()),
        )?;
        self.ui.set_binding(
            "git_status_feedback",
            Value::String(self.git_status_feedback.clone()),
        )?;
        self.ui.set_binding(
            "has_git_commits",
            Value::Bool(!self.git_repo_status.commits.is_empty()),
        )?;
        let items: Vec<Value> = self
            .git_repo_status
            .commits
            .iter()
            .map(|c| {
                let mut fields = std::collections::BTreeMap::new();
                fields.insert("hash".to_owned(), Value::String(c.hash.clone()));
                fields.insert("short_hash".to_owned(), Value::String(c.short_hash.clone()));
                fields.insert("subject".to_owned(), Value::String(c.subject.clone()));
                fields.insert("date".to_owned(), Value::String(c.date.clone()));
                Value::Record(fields)
            })
            .collect();
        self.ui.set_binding("git_commits", Value::List(items))?;
        Ok(())
    }
}
