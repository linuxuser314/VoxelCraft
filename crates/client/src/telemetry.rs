use glam::Vec3;
use std::collections::VecDeque;
use std::time::{Duration, Instant};
use world::GameMode;

const FPS_WINDOW: Duration = Duration::from_secs(1);
const CHUNK_RATE_WINDOW: Duration = Duration::from_millis(1500);
const SYS_SAMPLE_INTERVAL: Duration = Duration::from_millis(500);

/// GPU and world rendering stats populated by `Renderer` each frame.
#[derive(Clone, Debug, Default)]
pub struct RenderStats {
    pub adapter_name: String,
    pub backend_name: String,
    pub loaded_chunks: usize,
    pub meshed_chunks: usize,
    pub visible_chunks: usize,
    pub dirty_chunks: usize,
    pub draw_calls: usize,
    pub triangles: u64,
    pub voxel_ram_bytes: u64,
    pub gpu_mesh_bytes: u64,
    pub gpu_pass_ms: Option<f64>,
    pub gpu_timestamps_supported: bool,
}

/// Complete snapshot rendered by the no-scroll `F3` debug overlay.
#[derive(Clone, Debug)]
pub struct DebugMetrics {
    pub fps: f32,
    pub frame_ms: f32,
    pub frame_ms_min: f32,
    pub frame_ms_max: f32,
    pub chunk_load_rate: f32,
    pub column_load_rate: f32,
    pub active_render_distance: i32,
    pub player_pos: Vec3,
    pub player_vel: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub on_ground: bool,
    pub in_water: bool,
    pub flying: bool,
    pub noclip: bool,
    pub game_mode: GameMode,
    pub hotbar_slot: u8,
    pub spectator_speed: f32,
    pub target_block: Option<([i32; 3], u8, String)>,
    pub rss_bytes: Option<u64>,
    pub cpu_system_pct: Option<f32>,
    pub cpu_cores_used: Option<f32>,
    pub cpu_core_count: usize,
    pub window_size: [u32; 2],
    pub scale_factor: f32,
    pub render: RenderStats,
}

/// Tracks rolling frame timings, chunk streaming throughput, and process CPU/RSS usage.
pub struct TelemetryTracker {
    frame_samples: VecDeque<(Instant, f32)>,
    chunk_loads: VecDeque<Instant>,
    column_loads: VecDeque<Instant>,
    last_sys_sample: Instant,
    last_cpu_secs: Option<f64>,
    rss_bytes: Option<u64>,
    cpu_system_pct: Option<f32>,
    cpu_cores_used: Option<f32>,
    cpu_core_count: usize,
}

impl TelemetryTracker {
    pub fn new() -> Self {
        let now = Instant::now();
        let cpu_core_count = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(1);

        Self {
            frame_samples: VecDeque::with_capacity(256),
            chunk_loads: VecDeque::with_capacity(1024),
            column_loads: VecDeque::with_capacity(256),
            last_sys_sample: now,
            last_cpu_secs: process_cpu_seconds(),
            rss_bytes: process_rss_bytes(),
            cpu_system_pct: None,
            cpu_cores_used: None,
            cpu_core_count,
        }
    }

    pub fn record_frame(&mut self, now: Instant, dt_secs: f32) {
        if dt_secs > 0.0 && dt_secs.is_finite() {
            self.frame_samples.push_back((now, dt_secs * 1000.0));
        }
        while let Some(&(t, _)) = self.frame_samples.front() {
            if now.duration_since(t) > FPS_WINDOW {
                self.frame_samples.pop_front();
            } else {
                break;
            }
        }
        self.prune_load_queues(now);
        self.sample_system_if_due(now);
    }

    pub fn record_chunks_loaded(&mut self, now: Instant, count: usize) {
        for _ in 0..count {
            self.chunk_loads.push_back(now);
        }
    }

    pub fn record_columns_loaded(&mut self, now: Instant, count: usize) {
        for _ in 0..count {
            self.column_loads.push_back(now);
        }
    }

    fn prune_load_queues(&mut self, now: Instant) {
        while let Some(&t) = self.chunk_loads.front() {
            if now.duration_since(t) > CHUNK_RATE_WINDOW {
                self.chunk_loads.pop_front();
            } else {
                break;
            }
        }
        while let Some(&t) = self.column_loads.front() {
            if now.duration_since(t) > CHUNK_RATE_WINDOW {
                self.column_loads.pop_front();
            } else {
                break;
            }
        }
    }

    fn sample_system_if_due(&mut self, now: Instant) {
        let elapsed = now.duration_since(self.last_sys_sample);
        if elapsed < SYS_SAMPLE_INTERVAL {
            return;
        }
        self.rss_bytes = process_rss_bytes();
        let wall_secs = elapsed.as_secs_f64();
        if let Some(cur_cpu) = process_cpu_seconds() {
            if let Some(prev_cpu) = self.last_cpu_secs {
                if wall_secs > 0.0 {
                    let delta_cpu = (cur_cpu - prev_cpu).max(0.0);
                    let cores_used = (delta_cpu / wall_secs) as f32;
                    let sys_pct =
                        (cores_used / self.cpu_core_count as f32 * 100.0).clamp(0.0, 100.0);
                    self.cpu_cores_used = Some(cores_used);
                    self.cpu_system_pct = Some(sys_pct);
                }
            }
            self.last_cpu_secs = Some(cur_cpu);
        }
        self.last_sys_sample = now;
    }

    pub fn frame_stats(&self) -> (f32, f32, f32, f32) {
        if self.frame_samples.is_empty() {
            return (0.0, 0.0, 0.0, 0.0);
        }
        let mut sum = 0.0f32;
        let mut min_ms = f32::MAX;
        let mut max_ms = 0.0f32;
        for &(_, ms) in &self.frame_samples {
            sum += ms;
            min_ms = min_ms.min(ms);
            max_ms = max_ms.max(ms);
        }
        let avg_ms = sum / self.frame_samples.len() as f32;
        let fps = if avg_ms > 0.0 { 1000.0 / avg_ms } else { 0.0 };
        (fps, avg_ms, min_ms, max_ms)
    }

    pub fn chunk_load_rate(&self) -> f32 {
        self.chunk_loads.len() as f32 / CHUNK_RATE_WINDOW.as_secs_f32()
    }

    pub fn column_load_rate(&self) -> f32 {
        self.column_loads.len() as f32 / CHUNK_RATE_WINDOW.as_secs_f32()
    }

    pub fn rss_bytes(&self) -> Option<u64> {
        self.rss_bytes
    }

    pub fn cpu_system_pct(&self) -> Option<f32> {
        self.cpu_system_pct
    }

    pub fn cpu_cores_used(&self) -> Option<f32> {
        self.cpu_cores_used
    }

    pub fn cpu_core_count(&self) -> usize {
        self.cpu_core_count
    }
}

pub fn format_bytes(bytes: u64) -> String {
    const KIB: f64 = 1024.0;
    const MIB: f64 = 1024.0 * 1024.0;
    const GIB: f64 = 1024.0 * 1024.0 * 1024.0;
    let b = bytes as f64;
    if b >= GIB {
        format!("{:.2} GiB", b / GIB)
    } else if b >= MIB {
        format!("{:.1} MiB", b / MIB)
    } else if b >= KIB {
        format!("{:.1} KiB", b / KIB)
    } else {
        format!("{bytes} B")
    }
}

/// Maps `Camera`/`MobBody` yaw radians (`-PI/2 = -Z`, `0 = +X`, `+PI/2 = +Z`, `PI = -X`)
/// to a cardinal label and axis string.
pub fn cardinal_from_yaw(yaw: f32) -> (&'static str, &'static str) {
    let dir_x = yaw.cos();
    let dir_z = yaw.sin();
    if dir_x.abs() >= dir_z.abs() {
        if dir_x >= 0.0 {
            ("East", "+X")
        } else {
            ("West", "-X")
        }
    } else if dir_z >= 0.0 {
        ("South", "+Z")
    } else {
        ("North", "-Z")
    }
}

#[cfg(unix)]
fn process_cpu_seconds() -> Option<f64> {
    let mut usage = std::mem::MaybeUninit::<libc::rusage>::zeroed();
    // SAFETY: `RUSAGE_SELF` writes into the initialized `rusage` out-pointer.
    let rc = unsafe { libc::getrusage(libc::RUSAGE_SELF, usage.as_mut_ptr()) };
    if rc == 0 {
        // SAFETY: `getrusage` succeeded and populated `usage`.
        let u = unsafe { usage.assume_init() };
        let user = u.ru_utime.tv_sec as f64 + u.ru_utime.tv_usec as f64 * 1e-6;
        let sys = u.ru_stime.tv_sec as f64 + u.ru_stime.tv_usec as f64 * 1e-6;
        Some(user + sys)
    } else {
        None
    }
}

#[cfg(not(unix))]
fn process_cpu_seconds() -> Option<f64> {
    None
}

#[cfg(target_os = "macos")]
fn process_rss_bytes() -> Option<u64> {
    const MACH_TASK_BASIC_INFO: i32 = 20;

    #[repr(C)]
    #[derive(Default)]
    struct TimeValue {
        seconds: i32,
        microseconds: i32,
    }

    #[repr(C)]
    #[derive(Default)]
    struct MachTaskBasicInfo {
        virtual_size: u64,
        resident_size: u64,
        resident_size_max: u64,
        user_time: TimeValue,
        system_time: TimeValue,
        policy: i32,
        suspend_count: i32,
    }

    unsafe extern "C" {
        static mach_task_self_: u32;
        fn task_info(
            target_task: u32,
            flavor: i32,
            task_info_out: *mut MachTaskBasicInfo,
            task_info_out_cnt: *mut u32,
        ) -> i32;
    }

    let mut info = MachTaskBasicInfo::default();
    let mut count = (std::mem::size_of::<MachTaskBasicInfo>() / std::mem::size_of::<u32>()) as u32;
    // SAFETY: `info` matches the macOS `mach_task_basic_info` ABI layout and `count` is in `natural_t` units.
    let kr = unsafe { task_info(mach_task_self_, MACH_TASK_BASIC_INFO, &mut info, &mut count) };
    if kr == 0 {
        Some(info.resident_size)
    } else {
        None
    }
}

#[cfg(target_os = "linux")]
fn process_rss_bytes() -> Option<u64> {
    let statm = std::fs::read_to_string("/proc/self/statm").ok()?;
    let rss_pages: u64 = statm.split_whitespace().nth(1)?.parse().ok()?;
    // SAFETY: `sysconf(_SC_PAGESIZE)` is a read-only OS constant query.
    let page_size = unsafe { libc::sysconf(libc::_SC_PAGESIZE) };
    if page_size > 0 {
        Some(rss_pages.saturating_mul(page_size as u64))
    } else {
        None
    }
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
fn process_rss_bytes() -> Option<u64> {
    None
}
