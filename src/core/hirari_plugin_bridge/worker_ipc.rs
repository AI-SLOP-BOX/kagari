#[cfg(unix)]
use std::collections::HashMap;
#[cfg(unix)]
use std::ffi::c_void;
#[cfg(unix)]
use std::os::unix::io::{AsRawFd, FromRawFd, OwnedFd};
#[cfg(unix)]
use std::path::Path;
#[cfg(unix)]
use std::process::{Child, Command, Stdio};
#[cfg(unix)]
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
#[cfg(unix)]
use std::sync::{Mutex, OnceLock};
#[cfg(unix)]
use std::time::{Duration, Instant};

#[cfg(unix)]
const MAILBOX_BYTES: usize = 9_208_256;
#[cfg(unix)]
const MAX_FRAMES: usize = 8192;
#[cfg(unix)]
const MAX_CHANNELS: usize = 2;
#[cfg(unix)]
const OFFSET_REQUEST_SEQUENCE: usize = 8;
#[cfg(unix)]
const OFFSET_COMPLETED_SEQUENCE: usize = 16;
#[cfg(unix)]
const OFFSET_FRAMES: usize = 32;
#[cfg(unix)]
const OFFSET_CHANNELS: usize = 36;
#[cfg(unix)]
const OFFSET_ACTIVE_SAMPLE_RATE: usize = 40;
#[cfg(unix)]
const OFFSET_ACTIVE_CHANNELS: usize = 44;
#[cfg(unix)]
const OFFSET_INPUT_SAMPLES: usize = 4_194_688;
#[cfg(unix)]
const OFFSET_OUTPUT_SAMPLES: usize = OFFSET_INPUT_SAMPLES + MAX_CHANNELS * MAX_FRAMES * 4;
#[cfg(unix)]
const STATUS_READY: u8 = 0xA1;
#[cfg(unix)]
const COMMAND_SHUTDOWN: u8 = 0xA2;

#[cfg(all(unix, feature = "hirari-plugins"))]
const _: () = {
    use core::mem::offset_of;
    use hirari_plugin_protocol::mailbox::SharedAudioBlock;
    assert!(core::mem::size_of::<SharedAudioBlock>() == MAILBOX_BYTES);
    assert!(offset_of!(SharedAudioBlock, request_sequence) == OFFSET_REQUEST_SEQUENCE);
    assert!(offset_of!(SharedAudioBlock, completed_sequence) == OFFSET_COMPLETED_SEQUENCE);
    assert!(offset_of!(SharedAudioBlock, frames) == OFFSET_FRAMES);
    assert!(offset_of!(SharedAudioBlock, channels) == OFFSET_CHANNELS);
    assert!(offset_of!(SharedAudioBlock, active_sample_rate) == OFFSET_ACTIVE_SAMPLE_RATE);
    assert!(offset_of!(SharedAudioBlock, active_channels) == OFFSET_ACTIVE_CHANNELS);
    assert!(offset_of!(SharedAudioBlock, input) == OFFSET_INPUT_SAMPLES);
    assert!(offset_of!(SharedAudioBlock, output) == OFFSET_OUTPUT_SAMPLES);
};

#[cfg(unix)]
unsafe extern "C" {
    fn pipe(fds: *mut i32) -> i32;
    fn fcntl(fd: i32, cmd: i32, ...) -> i32;
    fn read(fd: i32, buf: *mut c_void, count: usize) -> isize;
    fn write(fd: i32, buf: *const c_void, count: usize) -> isize;
    fn poll(fds: *mut PollFd, nfds: usize, timeout: i32) -> i32;
    fn mmap(
        addr: *mut c_void,
        length: usize,
        prot: i32,
        flags: i32,
        fd: i32,
        offset: i64,
    ) -> *mut c_void;
    fn munmap(addr: *mut c_void, length: usize) -> i32;
}

#[cfg(unix)]
#[repr(C)]
struct PollFd {
    fd: i32,
    events: i16,
    revents: i16,
}

#[cfg(unix)]
const F_GETFD: i32 = 1;
#[cfg(unix)]
const F_SETFD: i32 = 2;
#[cfg(unix)]
const PROT_READ: i32 = 1;
#[cfg(unix)]
const PROT_WRITE: i32 = 2;
#[cfg(unix)]
const MAP_SHARED: i32 = 1;
#[cfg(unix)]
const MAP_FAILED: *mut c_void = !0usize as *mut c_void;

#[cfg(unix)]
fn set_cloexec(fd: i32) {
    unsafe {
        let flags = fcntl(fd, F_GETFD);
        if flags >= 0 {
            let _ = fcntl(fd, F_SETFD, flags | 1);
        }
    }
}

#[cfg(unix)]
fn clear_cloexec(fd: i32) {
    unsafe {
        let flags = fcntl(fd, F_GETFD);
        if flags >= 0 {
            let _ = fcntl(fd, F_SETFD, flags & !1);
        }
    }
}

#[cfg(unix)]
fn make_pipe() -> Option<(OwnedFd, OwnedFd)> {
    let mut fds = [-1i32; 2];
    if unsafe { pipe(fds.as_mut_ptr()) } != 0 {
        return None;
    }
    set_cloexec(fds[0]);
    set_cloexec(fds[1]);
    unsafe { Some((OwnedFd::from_raw_fd(fds[0]), OwnedFd::from_raw_fd(fds[1]))) }
}

#[cfg(unix)]
pub(super) struct WorkerDspHost {
    child: Child,
    control_write: OwnedFd,
    _shm_file: std::fs::File,
    shm_path: std::path::PathBuf,
    mapped: *mut u8,
}

#[cfg(unix)]
unsafe impl Send for WorkerDspHost {}

#[cfg(unix)]
impl WorkerDspHost {
    pub(super) fn spawn(
        worker_bin: &Path,
        plugin_path: &Path,
        format_flag: &str,
        sample_rate: u32,
    ) -> Option<Self> {
        let (ctrl_read, ctrl_write) = make_pipe()?;
        let (stat_read, stat_write) = make_pipe()?;

        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let shm_path = std::env::temp_dir().join(format!(
            "kagari_hirari_shm_{}_{}.bin",
            std::process::id(),
            nonce
        ));
        let shm_file = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(true)
            .open(&shm_path)
            .ok()?;
        if shm_file.set_len(MAILBOX_BYTES as u64).is_err() {
            let _ = std::fs::remove_file(&shm_path);
            return None;
        }
        let mapped = unsafe {
            mmap(
                std::ptr::null_mut(),
                MAILBOX_BYTES,
                PROT_READ | PROT_WRITE,
                MAP_SHARED,
                shm_file.as_raw_fd(),
                0,
            )
        };
        if mapped.is_null() || mapped == MAP_FAILED {
            let _ = std::fs::remove_file(&shm_path);
            return None;
        }

        clear_cloexec(ctrl_read.as_raw_fd());
        clear_cloexec(stat_write.as_raw_fd());
        clear_cloexec(shm_file.as_raw_fd());

        let child = Command::new(worker_bin)
            .arg("--control-fd")
            .arg(ctrl_read.as_raw_fd().to_string())
            .arg("--status-fd")
            .arg(stat_write.as_raw_fd().to_string())
            .arg("--shared-fd")
            .arg(shm_file.as_raw_fd().to_string())
            .arg("--plugin")
            .arg(plugin_path)
            .arg("--format")
            .arg(format_flag)
            .arg("--sample-rate")
            .arg(sample_rate.max(8000).to_string())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;

        drop(ctrl_read);
        drop(stat_write);

        let mut pfd = PollFd {
            fd: stat_read.as_raw_fd(),
            events: 1, // POLLIN
            revents: 0,
        };
        let ready = unsafe { poll(&mut pfd, 1, 2000) };
        let mut byte = [0u8; 1];
        let got = if ready > 0 && (pfd.revents & 1) != 0 {
            unsafe { read(stat_read.as_raw_fd(), byte.as_mut_ptr().cast::<c_void>(), 1) }
        } else {
            0
        };
        let mut host = Self {
            child,
            control_write: ctrl_write,
            _shm_file: shm_file,
            shm_path,
            mapped: mapped.cast::<u8>(),
        };
        if got == 1 && byte[0] == STATUS_READY {
            Some(host)
        } else {
            let _ = host.child.kill();
            None
        }
    }

    pub(super) fn process_interleaved_stereo(
        &mut self,
        samples: &mut [f32],
        sample_rate: u32,
    ) -> bool {
        if !matches!(self.child.try_wait(), Ok(None)) {
            return false;
        }
        if samples.is_empty() {
            return true;
        }
        let has_odd_tail = samples.len() % 2 == 1;
        let total_frames = samples.len().div_ceil(2);
        unsafe {
            self.atomic_u32(OFFSET_CHANNELS).store(2, Ordering::Relaxed);
            self.atomic_u32(OFFSET_ACTIVE_CHANNELS)
                .store(2, Ordering::Relaxed);
            self.atomic_u32(OFFSET_ACTIVE_SAMPLE_RATE)
                .store(sample_rate.max(8000), Ordering::Relaxed);
        }

        let mut frame_offset = 0usize;
        while frame_offset < total_frames {
            let chunk = (total_frames - frame_offset).min(MAX_FRAMES);
            unsafe {
                self.atomic_u32(OFFSET_FRAMES)
                    .store(chunk as u32, Ordering::Relaxed);
                let in_l = self.mapped.add(OFFSET_INPUT_SAMPLES).cast::<f32>();
                let in_r = in_l.add(MAX_FRAMES);
                for i in 0..chunk {
                    let base = (frame_offset + i) * 2;
                    let l = samples[base];
                    let r = if base + 1 < samples.len() {
                        samples[base + 1]
                    } else {
                        l
                    };
                    in_l.add(i).write(l);
                    in_r.add(i).write(r);
                }
                let req = self.atomic_u64(OFFSET_REQUEST_SEQUENCE);
                let comp = self.atomic_u64(OFFSET_COMPLETED_SEQUENCE);
                let next_seq = req.load(Ordering::Relaxed).wrapping_add(1).max(1);
                req.store(next_seq, Ordering::Release);

                let deadline = Instant::now() + Duration::from_millis(250);
                while comp.load(Ordering::Acquire) != next_seq {
                    if Instant::now() >= deadline {
                        return false;
                    }
                    std::hint::spin_loop();
                }

                let out_l = self.mapped.add(OFFSET_OUTPUT_SAMPLES).cast::<f32>();
                let out_r = out_l.add(MAX_FRAMES);
                for i in 0..chunk {
                    let base = (frame_offset + i) * 2;
                    samples[base] = out_l.add(i).read();
                    if !(has_odd_tail && base + 1 >= samples.len()) {
                        samples[base + 1] = out_r.add(i).read();
                    }
                }
            }
            frame_offset += chunk;
        }
        true
    }

    unsafe fn atomic_u32(&self, offset: usize) -> &AtomicU32 {
        unsafe { &*self.mapped.add(offset).cast::<AtomicU32>() }
    }

    unsafe fn atomic_u64(&self, offset: usize) -> &AtomicU64 {
        unsafe { &*self.mapped.add(offset).cast::<AtomicU64>() }
    }
}

#[cfg(unix)]
impl Drop for WorkerDspHost {
    fn drop(&mut self) {
        let shutdown = [COMMAND_SHUTDOWN];
        unsafe {
            let _ = write(
                self.control_write.as_raw_fd(),
                shutdown.as_ptr().cast::<c_void>(),
                1,
            );
            let _ = munmap(self.mapped.cast::<c_void>(), MAILBOX_BYTES);
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_file(&self.shm_path);
    }
}

#[cfg(unix)]
#[allow(clippy::type_complexity)]
static WORKER_CACHE: OnceLock<Mutex<HashMap<(String, String, u32), WorkerDspHost>>> =
    OnceLock::new();

#[cfg(all(unix, test))]
pub(super) fn clear_worker_cache() {
    if let Some(cache) = WORKER_CACHE.get() {
        if let Ok(mut guard) = cache.lock() {
            guard.clear();
        }
    }
}

#[cfg(unix)]
pub(super) fn process_external_slot_via_worker(
    worker_bin: &Path,
    plugin_path: &Path,
    format_flag: &str,
    sample_rate: u32,
    samples: &mut [f32],
) -> bool {
    let cache = WORKER_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    let Ok(mut guard) = cache.lock() else {
        return false;
    };
    let key = (
        plugin_path.to_string_lossy().into_owned(),
        format_flag.to_owned(),
        sample_rate,
    );
    if !guard.contains_key(&key) {
        let Some(host) = WorkerDspHost::spawn(worker_bin, plugin_path, format_flag, sample_rate)
        else {
            return false;
        };
        guard.insert(key.clone(), host);
    }
    let ok = guard
        .get_mut(&key)
        .is_some_and(|host| host.process_interleaved_stereo(samples, sample_rate));
    if !ok {
        guard.remove(&key);
    }
    ok
}
