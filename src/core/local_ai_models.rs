//! Local AI model discovery and runner bridge for user-supplied ONNX / CoreML / SafeTensors models.

use serde::{Deserialize, Serialize};
use std::io::{BufRead, BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::{Mutex, OnceLock};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LocalAiFormat {
    Onnx,
    SafeTensors,
    CoreMl,
    Gguf,
}

impl LocalAiFormat {
    pub fn label(self) -> &'static str {
        match self {
            Self::Onnx => "ONNX",
            Self::SafeTensors => "SafeTensors",
            Self::CoreMl => "CoreML",
            Self::Gguf => "GGUF",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LocalAiTask {
    Matting,
    AudioIsolation,
    Upscale,
    Depth,
    Denoise,
    Custom,
}

impl LocalAiTask {
    pub fn label(self) -> &'static str {
        match self {
            Self::Matting => "Matting",
            Self::AudioIsolation => "Audio Isolation",
            Self::Upscale => "Upscale",
            Self::Depth => "Depth",
            Self::Denoise => "Denoise",
            Self::Custom => "Custom",
        }
    }

    pub fn infer_from_name(name: &str) -> Self {
        let lower = name.to_ascii_lowercase();
        if lower.contains("matte")
            || lower.contains("roto")
            || lower.contains("modnet")
            || lower.contains("sam")
            || lower.contains("rvm")
        {
            Self::Matting
        } else if lower.contains("demucs")
            || lower.contains("vocal")
            || lower.contains("audio")
            || lower.contains("uvr")
            || lower.contains("isolate")
        {
            Self::AudioIsolation
        } else if lower.contains("esrgan")
            || lower.contains("upscale")
            || lower.contains("superres")
            || lower.contains("4x")
            || lower.contains("2x")
        {
            Self::Upscale
        } else if lower.contains("depth") || lower.contains("midas") {
            Self::Depth
        } else if lower.contains("denoise") || lower.contains("rife") || lower.contains("nafnet") {
            Self::Denoise
        } else {
            Self::Custom
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocalAiModel {
    pub name: String,
    pub format: LocalAiFormat,
    pub task: LocalAiTask,
    pub path: PathBuf,
    pub size_bytes: u64,
}

/// Returns candidate local directories where users can drop their own AI models.
pub fn local_ai_model_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Ok(explicit) = std::env::var("KAGARI_MODELS_DIR") {
        if !explicit.trim().is_empty() {
            dirs.push(PathBuf::from(explicit));
        }
    }
    dirs.push(PathBuf::from("models"));
    if let Ok(home) = std::env::var("HOME") {
        let h = PathBuf::from(home);
        dirs.push(h.join(".kagari/models"));
        #[cfg(target_os = "macos")]
        dirs.push(h.join("Library/Application Support/Kagari/models"));
    }
    dirs
}

fn scan_models_in_dir(dir: &Path, out: &mut Vec<LocalAiModel>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("");
            if ext.eq_ignore_ascii_case("mlpackage") || ext.eq_ignore_ascii_case("mlmodelc") {
                let name = path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("Model")
                    .to_owned();
                let task = LocalAiTask::infer_from_name(&name);
                out.push(LocalAiModel {
                    name,
                    format: LocalAiFormat::CoreMl,
                    task,
                    path,
                    size_bytes: 0,
                });
            } else {
                scan_models_in_dir(&path, out);
            }
            continue;
        }
        let Some(ext) = path.extension().and_then(|s| s.to_str()) else {
            continue;
        };
        let format = if ext.eq_ignore_ascii_case("onnx") {
            LocalAiFormat::Onnx
        } else if ext.eq_ignore_ascii_case("safetensors") {
            LocalAiFormat::SafeTensors
        } else if ext.eq_ignore_ascii_case("mlmodel") {
            LocalAiFormat::CoreMl
        } else if ext.eq_ignore_ascii_case("gguf") {
            LocalAiFormat::Gguf
        } else {
            continue;
        };
        let name = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Model")
            .to_owned();
        let size_bytes = entry.metadata().map(|m| m.len()).unwrap_or(0);
        let task = LocalAiTask::infer_from_name(&format!("{}/{}", dir.display(), name));
        out.push(LocalAiModel {
            name,
            format,
            task,
            path,
            size_bytes,
        });
    }
}

/// Scans all standard local AI model directories for user-provided weights.
pub fn discover_local_ai_models() -> Vec<LocalAiModel> {
    let mut models = Vec::new();
    for dir in local_ai_model_dirs() {
        scan_models_in_dir(&dir, &mut models);
    }
    models.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.path.cmp(&b.path)));
    models.dedup_by(|a, b| a.path == b.path);
    models
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LocalAiRunner {
    CustomCommand(String),
    PythonOnnxRuntime,
}

impl LocalAiRunner {
    pub fn label(&self) -> String {
        match self {
            Self::CustomCommand(cmd) => format!("Runner({cmd})"),
            Self::PythonOnnxRuntime => "Python ONNX Runtime".to_owned(),
        }
    }
}

/// Detects an available local AI inference runner (`KAGARI_AI_RUNNER` or `python3` + `onnxruntime`).
pub fn discover_local_ai_runner() -> Option<LocalAiRunner> {
    if let Ok(cmd) = std::env::var("KAGARI_AI_RUNNER") {
        let trimmed = cmd.trim();
        if !trimmed.is_empty() {
            return Some(LocalAiRunner::CustomCommand(trimmed.to_owned()));
        }
    }
    let ok = std::process::Command::new("python3")
        .args(["-c", "import onnxruntime, numpy"])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|s| s.success());
    if ok {
        Some(LocalAiRunner::PythonOnnxRuntime)
    } else {
        None
    }
}

/// Executes a local AI image model on an RGBA8 frame using `runner` (or auto-discovered runner).
pub fn run_local_ai_image_model_with_runner(
    model: &LocalAiModel,
    width: u32,
    height: u32,
    rgba8: &[u8],
    runner: Option<&LocalAiRunner>,
) -> Result<Vec<u8>, String> {
    let expected = (width as usize)
        .checked_mul(height as usize)
        .and_then(|px| px.checked_mul(4))
        .ok_or_else(|| "Image dimensions overflow".to_owned())?;
    if expected == 0 || rgba8.len() != expected {
        return Err(format!(
            "RGBA8 buffer length mismatch: expected {expected} bytes for {width}x{height}, got {}",
            rgba8.len()
        ));
    }
    if !model.path.exists() {
        return Err(format!("Model file not found: {}", model.path.display()));
    }
    let resolved;
    let runner = match runner {
        Some(r) => r,
        None => {
            resolved = discover_local_ai_runner().ok_or_else(|| {
                "No local AI runner found (set KAGARI_AI_RUNNER or install python3 + onnxruntime)"
                    .to_owned()
            })?;
            &resolved
        }
    };

    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let work_dir =
        std::env::temp_dir().join(format!("kagari_ai_run_{}_{}", std::process::id(), nonce));
    std::fs::create_dir_all(&work_dir).map_err(|e| format!("Failed to create AI temp dir: {e}"))?;
    let in_path = work_dir.join("input.rgba");
    let out_path = work_dir.join("output.rgba");
    std::fs::write(&in_path, rgba8).map_err(|e| {
        let _ = std::fs::remove_dir_all(&work_dir);
        format!("Failed to write AI input buffer: {e}")
    })?;

    let status = match runner {
        LocalAiRunner::CustomCommand(cmd) => std::process::Command::new(cmd)
            .arg("--model")
            .arg(&model.path)
            .arg("--task")
            .arg(model.task.label())
            .arg("--input")
            .arg(&in_path)
            .arg("--output")
            .arg(&out_path)
            .arg("--width")
            .arg(width.to_string())
            .arg("--height")
            .arg(height.to_string())
            .status(),
        LocalAiRunner::PythonOnnxRuntime => {
            if model.format != LocalAiFormat::Onnx {
                let _ = std::fs::remove_dir_all(&work_dir);
                return Err(format!(
                    "Python ONNX Runtime runner requires an .onnx model, got {}",
                    model.format.label()
                ));
            }
            let res = run_persistent_onnx_worker(
                &model.path,
                &in_path,
                &out_path,
                width,
                height,
                model.task.label(),
            )
            .and_then(|()| {
                std::fs::read(&out_path)
                    .map_err(|e| format!("AI runner did not produce output.rgba: {e}"))
            })
            .and_then(|bytes| {
                if bytes.len() == expected {
                    Ok(bytes)
                } else {
                    Err(format!(
                        "AI runner output size mismatch: expected {expected}, got {}",
                        bytes.len()
                    ))
                }
            });
            let _ = std::fs::remove_dir_all(&work_dir);
            return res;
        }
    };

    let result = match status {
        Ok(s) if s.success() => std::fs::read(&out_path)
            .map_err(|e| format!("AI runner did not produce output.rgba: {e}"))
            .and_then(|bytes| {
                if bytes.len() == expected {
                    Ok(bytes)
                } else {
                    Err(format!(
                        "AI runner output size mismatch: expected {expected}, got {}",
                        bytes.len()
                    ))
                }
            }),
        Ok(s) => Err(format!("AI runner exited with status {s}")),
        Err(e) => Err(format!("Failed to launch AI runner: {e}")),
    };
    let _ = std::fs::remove_dir_all(&work_dir);
    result
}

struct PersistentOnnxWorker {
    child: Child,
    stdin: BufWriter<ChildStdin>,
    stdout: BufReader<ChildStdout>,
}

impl Drop for PersistentOnnxWorker {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl PersistentOnnxWorker {
    fn spawn() -> Result<Self, String> {
        let py_worker = r#"
import sys, json, numpy as np, onnxruntime as ort
avail = set(ort.get_available_providers())
prefs = [p for p in ['CUDAExecutionProvider', 'CoreMLExecutionProvider', 'DmlExecutionProvider', 'CPUExecutionProvider'] if p in avail]
if not prefs:
    prefs = ['CPUExecutionProvider']
sessions = {}
for line in sys.stdin:
    line = line.strip()
    if not line:
        continue
    try:
        req = json.loads(line)
        mp = req['model']
        sess = sessions.get(mp)
        if sess is None:
            sess = ort.InferenceSession(mp, providers=prefs)
            sessions[mp] = sess
        w, h, task = int(req['w']), int(req['h']), req['task']
        raw = np.fromfile(req['in'], dtype=np.uint8).reshape((h, w, 4))
        inp = sess.get_inputs()[0]
        shape = inp.shape
        rgb = raw[:, :, :3].astype(np.float32) / 255.0
        if len(shape) == 4 and shape[1] in (3, 4):
            arr = raw.astype(np.float32) / 255.0 if shape[1] == 4 else rgb
            tensor = np.transpose(arr, (2, 0, 1))[None, ...]
        elif len(shape) == 4 and shape[3] in (3, 4):
            arr = raw.astype(np.float32) / 255.0 if shape[3] == 4 else rgb
            tensor = arr[None, ...]
        else:
            tensor = np.transpose(rgb, (2, 0, 1))[None, ...]
        out = np.squeeze(sess.run(None, {inp.name: tensor.astype(np.float32)})[0])
        if out.ndim == 2:
            if task == 'Matting':
                res = raw.copy()
                res[:, :, 3] = np.clip(out * 255.0, 0, 255).astype(np.uint8)
            else:
                g = np.clip(out * 255.0, 0, 255).astype(np.uint8)
                res = np.stack([g, g, g, raw[:, :, 3]], axis=-1)
        elif out.ndim == 3 and out.shape[0] in (1, 3, 4) and out.shape[1] == h and out.shape[2] == w:
            chw = np.transpose(out, (1, 2, 0))
            if chw.shape[2] == 1:
                res = raw.copy()
                res[:, :, 3] = np.clip(chw[:, :, 0] * 255.0, 0, 255).astype(np.uint8)
            elif chw.shape[2] == 3:
                res = np.concatenate([np.clip(chw * 255.0, 0, 255).astype(np.uint8), raw[:, :, 3:4]], axis=-1)
            else:
                res = np.clip(chw * 255.0, 0, 255).astype(np.uint8)
        elif out.ndim == 3 and out.shape[0] == h and out.shape[1] == w and out.shape[2] in (1, 3, 4):
            if out.shape[2] == 1:
                res = raw.copy()
                res[:, :, 3] = np.clip(out[:, :, 0] * 255.0, 0, 255).astype(np.uint8)
            elif out.shape[2] == 3:
                res = np.concatenate([np.clip(out * 255.0, 0, 255).astype(np.uint8), raw[:, :, 3:4]], axis=-1)
            else:
                res = np.clip(out * 255.0, 0, 255).astype(np.uint8)
        else:
            raise RuntimeError(f"Unsupported ONNX output shape: {out.shape}")
        res.astype(np.uint8).tofile(req['out'])
        sys.stdout.write('{"ok":true}\n')
    except Exception as e:
        sys.stdout.write(json.dumps({"ok": False, "err": str(e)}) + '\n')
    sys.stdout.flush()
"#;
        let mut child = Command::new("python3")
            .arg("-u")
            .arg("-c")
            .arg(py_worker)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|e| format!("Failed to spawn persistent ONNX worker: {e}"))?;
        let stdin = BufWriter::new(
            child
                .stdin
                .take()
                .ok_or_else(|| "Missing ONNX worker stdin".to_owned())?,
        );
        let stdout = BufReader::new(
            child
                .stdout
                .take()
                .ok_or_else(|| "Missing ONNX worker stdout".to_owned())?,
        );
        Ok(Self {
            child,
            stdin,
            stdout,
        })
    }

    fn run_request(&mut self, req_json: &str) -> Result<(), String> {
        self.stdin
            .write_all(req_json.as_bytes())
            .and_then(|()| self.stdin.write_all(b"\n"))
            .and_then(|()| self.stdin.flush())
            .map_err(|e| format!("Failed to write to ONNX worker: {e}"))?;
        let mut resp = String::new();
        let n = self
            .stdout
            .read_line(&mut resp)
            .map_err(|e| format!("Failed to read from ONNX worker: {e}"))?;
        if n == 0 {
            return Err("ONNX worker closed stdout unexpectedly".to_owned());
        }
        let val: serde_json::Value =
            serde_json::from_str(&resp).map_err(|e| format!("Invalid ONNX worker reply: {e}"))?;
        if val.get("ok").and_then(|v| v.as_bool()) == Some(true) {
            Ok(())
        } else {
            let err = val
                .get("err")
                .and_then(|v| v.as_str())
                .unwrap_or("Unknown ONNX worker error");
            Err(err.to_owned())
        }
    }
}

static ONNX_WORKER: OnceLock<Mutex<Option<PersistentOnnxWorker>>> = OnceLock::new();

fn run_persistent_onnx_worker(
    model_path: &Path,
    in_path: &Path,
    out_path: &Path,
    width: u32,
    height: u32,
    task: &str,
) -> Result<(), String> {
    let req = serde_json::json!({
        "model": model_path.to_string_lossy(),
        "in": in_path.to_string_lossy(),
        "out": out_path.to_string_lossy(),
        "w": width,
        "h": height,
        "task": task,
    })
    .to_string();

    let cell = ONNX_WORKER.get_or_init(|| Mutex::new(None));
    let mut guard = cell
        .lock()
        .map_err(|_| "ONNX worker mutex poisoned".to_owned())?;
    for attempt in 0..2 {
        if guard.is_none() {
            *guard = Some(PersistentOnnxWorker::spawn()?);
        }
        if let Some(worker) = guard.as_mut() {
            match worker.run_request(&req) {
                Ok(()) => return Ok(()),
                Err(e) if attempt == 0 => {
                    let _ = e;
                    *guard = None;
                }
                Err(e) => return Err(e),
            }
        }
    }
    Err("ONNX worker failed after respawn".to_owned())
}

/// Runs a local AI image model using the auto-discovered runner.
pub fn run_local_ai_image_model(
    model: &LocalAiModel,
    width: u32,
    height: u32,
    rgba8: &[u8],
) -> Result<Vec<u8>, String> {
    run_local_ai_image_model_with_runner(model, width, height, rgba8, None)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecommendedLocalAiModel {
    pub filename: String,
    pub task: LocalAiTask,
    pub purpose: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocalAiDoctorReport {
    pub primary_model_dir: PathBuf,
    pub model_dirs: Vec<PathBuf>,
    pub runner_available: bool,
    pub runner_label: Option<String>,
    pub python3_available: bool,
    pub onnxruntime_installed: bool,
    pub numpy_installed: bool,
    pub discovered_models: Vec<LocalAiModel>,
    pub recommended_models: Vec<RecommendedLocalAiModel>,
    pub setup_command: String,
}

impl LocalAiDoctorReport {
    pub fn summary_line(&self) -> String {
        let runner = self
            .runner_label
            .as_deref()
            .unwrap_or("Runner Missing (click Setup Local AI)");
        format!(
            "Local AI: {} models · {} · Dir: {}",
            self.discovered_models.len(),
            runner,
            self.primary_model_dir.display()
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocalAiSetupResult {
    pub model_dir: PathBuf,
    pub guide_path: PathBuf,
    pub runner_ready: bool,
    pub message: String,
}

/// Returns the preferred local AI model directory (`KAGARI_MODELS_DIR` or `~/.kagari/models`).
pub fn primary_local_ai_model_dir() -> PathBuf {
    if let Ok(explicit) = std::env::var("KAGARI_MODELS_DIR") {
        let trimmed = explicit.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed);
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        return PathBuf::from(home).join(".kagari/models");
    }
    PathBuf::from("models")
}

/// Returns curated open ONNX model filename conventions that Kagari auto-classifies.
pub fn recommended_local_ai_models() -> Vec<RecommendedLocalAiModel> {
    vec![
        RecommendedLocalAiModel {
            filename: "modnet_photographic_portrait_matting.onnx".to_owned(),
            task: LocalAiTask::Matting,
            purpose: "人物・被写体の背景切り抜き / 自動ロトマスク".to_owned(),
        },
        RecommendedLocalAiModel {
            filename: "RealESRGAN_x4plus.onnx".to_owned(),
            task: LocalAiTask::Upscale,
            purpose: "映像フレームの超解像アップスケール".to_owned(),
        },
        RecommendedLocalAiModel {
            filename: "depth_anything_v2.onnx".to_owned(),
            task: LocalAiTask::Depth,
            purpose: "単眼深度マップ生成（被写界深度・Z合成用）".to_owned(),
        },
        RecommendedLocalAiModel {
            filename: "htdemucs_ft.onnx".to_owned(),
            task: LocalAiTask::AudioIsolation,
            purpose: "ボーカル / BGM ステム分離".to_owned(),
        },
    ]
}

fn python_module_available(module: &str) -> bool {
    std::process::Command::new("python3")
        .args(["-c", &format!("import {module}")])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

/// Diagnoses local AI runner availability, Python ONNX dependencies, and discovered models.
pub fn diagnose_local_ai() -> LocalAiDoctorReport {
    let python3_available = std::process::Command::new("python3")
        .arg("--version")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|s| s.success());
    let onnxruntime_installed = python3_available && python_module_available("onnxruntime");
    let numpy_installed = python3_available && python_module_available("numpy");
    let runner = discover_local_ai_runner();
    LocalAiDoctorReport {
        primary_model_dir: primary_local_ai_model_dir(),
        model_dirs: local_ai_model_dirs(),
        runner_available: runner.is_some(),
        runner_label: runner.as_ref().map(LocalAiRunner::label),
        python3_available,
        onnxruntime_installed,
        numpy_installed,
        discovered_models: discover_local_ai_models(),
        recommended_models: recommended_local_ai_models(),
        setup_command: "python3 -m pip install --user onnxruntime numpy".to_owned(),
    }
}

/// Creates `model_dir`, writes `README_MODELS.txt`, and optionally installs Python `onnxruntime` + `numpy`.
pub fn setup_local_ai_environment_in(
    model_dir: &Path,
    install_python_deps: bool,
) -> Result<LocalAiSetupResult, String> {
    std::fs::create_dir_all(model_dir)
        .map_err(|e| format!("Failed to create {}: {e}", model_dir.display()))?;
    let guide_path = model_dir.join("README_MODELS.txt");
    let mut guide = String::from(
        "Kagari Local AI Models Directory\n\
         ================================\n\
         Drop .onnx / .safetensors / .mlpackage / .gguf models here.\n\n\
         Recommended model filenames (auto-detected by task):\n",
    );
    for rec in recommended_local_ai_models() {
        guide.push_str(&format!(
            "  - {} [{}]: {}\n",
            rec.filename,
            rec.task.label(),
            rec.purpose
        ));
    }
    guide.push_str(
        "\nPython ONNX Runtime setup:\n  python3 -m pip install --user onnxruntime numpy\n\
         Or set KAGARI_AI_RUNNER=/path/to/custom-runner\n",
    );
    std::fs::write(&guide_path, guide)
        .map_err(|e| format!("Failed to write {}: {e}", guide_path.display()))?;

    let mut runner = discover_local_ai_runner();
    if runner.is_none() && install_python_deps {
        let status = std::process::Command::new("python3")
            .args(["-m", "pip", "install", "--user", "onnxruntime", "numpy"])
            .status()
            .map_err(|e| format!("Failed to invoke python3 pip: {e}"))?;
        if !status.success() {
            return Err(format!(
                "Model dir ready ({}), but `pip install --user onnxruntime numpy` exited with {status}",
                model_dir.display()
            ));
        }
        runner = discover_local_ai_runner();
    }

    let runner_ready = runner.is_some();
    let message = if let Some(r) = runner {
        format!(
            "Local AI Ready ({}) · Place .onnx models in {}",
            r.label(),
            model_dir.display()
        )
    } else {
        format!(
            "Dir ready ({}) · Install runner: python3 -m pip install --user onnxruntime numpy",
            model_dir.display()
        )
    };

    Ok(LocalAiSetupResult {
        model_dir: model_dir.to_path_buf(),
        guide_path,
        runner_ready,
        message,
    })
}

/// One-click local AI environment setup in the primary model directory.
pub fn setup_local_ai_environment() -> Result<LocalAiSetupResult, String> {
    let dir = primary_local_ai_model_dir();
    let should_install = discover_local_ai_runner().is_none();
    setup_local_ai_environment_in(&dir, should_install)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn infers_task_and_scans_temp_onnx_directory() {
        assert_eq!(
            LocalAiTask::infer_from_name("modnet_photographic_portrait_matting"),
            LocalAiTask::Matting
        );
        assert_eq!(
            LocalAiTask::infer_from_name("htdemucs_ft"),
            LocalAiTask::AudioIsolation
        );
        assert_eq!(
            LocalAiTask::infer_from_name("RealESRGAN_x4plus"),
            LocalAiTask::Upscale
        );

        let dir = std::env::temp_dir().join(format!("kagari_ai_test_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let file = dir.join("depth_anything_v2.onnx");
        std::fs::write(&file, b"onnx-stub").unwrap();
        let mut found = Vec::new();
        scan_models_in_dir(&dir, &mut found);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].format, LocalAiFormat::Onnx);
        assert_eq!(found[0].task, LocalAiTask::Depth);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn custom_runner_executes_and_returns_transformed_rgba8() {
        use std::os::unix::fs::PermissionsExt;

        let dir =
            std::env::temp_dir().join(format!("kagari_ai_runner_test_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let model_path = dir.join("modnet_test.onnx");
        let script_path = dir.join("mock_runner.sh");
        std::fs::write(&model_path, b"onnx-stub").unwrap();
        std::fs::write(
            &script_path,
            "#!/bin/sh\nwhile [ $# -gt 0 ]; do\n  case \"$1\" in\n    --input) IN=\"$2\"; shift 2;;\n    --output) OUT=\"$2\"; shift 2;;\n    *) shift;;\n  esac\ndone\ncp \"$IN\" \"$OUT\"\n",
        )
        .unwrap();
        let mut perms = std::fs::metadata(&script_path).unwrap().permissions();
        perms.set_mode(0o755);
        std::fs::set_permissions(&script_path, perms).unwrap();

        let model = LocalAiModel {
            name: "modnet_test".to_owned(),
            format: LocalAiFormat::Onnx,
            task: LocalAiTask::Matting,
            path: model_path,
            size_bytes: 9,
        };
        let runner = LocalAiRunner::CustomCommand(script_path.to_string_lossy().into_owned());
        let input = vec![10u8, 20, 30, 255, 40, 50, 60, 255];
        let output = run_local_ai_image_model_with_runner(&model, 2, 1, &input, Some(&runner))
            .expect("custom runner should succeed");
        assert_eq!(output, input);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn setup_and_doctor_create_model_dir_and_guide() {
        let dir = std::env::temp_dir().join(format!("kagari_ai_setup_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let res = setup_local_ai_environment_in(&dir, false).expect("setup should create dir");
        assert!(res.model_dir.is_dir());
        assert!(res.guide_path.is_file());
        let guide = std::fs::read_to_string(&res.guide_path).unwrap();
        assert!(guide.contains("modnet_photographic_portrait_matting.onnx"));
        assert!(guide.contains("RealESRGAN_x4plus.onnx"));

        let report = diagnose_local_ai();
        assert!(!report.recommended_models.is_empty());
        assert!(report.summary_line().contains("Local AI:"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
