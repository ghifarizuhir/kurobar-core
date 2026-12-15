use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct SystemSample {
    pub cpu_percent: u8,
    pub memory_percent: u8,
    pub memory_used_mb: u64,
    pub memory_total_mb: u64,
}

pub struct SystemMonitor {
    system: sysinfo::System,
}

impl SystemMonitor {
    pub fn new() -> Self {
        let mut system = sysinfo::System::new();
        system.refresh_memory();
        system.refresh_cpu_usage();
        Self { system }
    }

    pub fn sample(&mut self) -> SystemSample {
        self.system.refresh_memory();
        self.system.refresh_cpu_usage();
        sample_from_raw(
            self.system.global_cpu_usage(),
            self.system.used_memory(),
            self.system.total_memory(),
        )
    }
}

impl Default for SystemMonitor {
    fn default() -> Self {
        Self::new()
    }
}

pub fn sample_from_raw(cpu_percent: f32, used_bytes: u64, total_bytes: u64) -> SystemSample {
    const MB: u64 = 1024 * 1024;
    let cpu = if cpu_percent.is_finite() {
        cpu_percent.round().clamp(0.0, 100.0) as u8
    } else {
        0
    };
    let memory_percent = if total_bytes == 0 {
        0
    } else {
        (((used_bytes as u128 * 100 + (total_bytes as u128 / 2)) / total_bytes as u128) as u8).min(100)
    };
    SystemSample {
        cpu_percent: cpu,
        memory_percent,
        memory_used_mb: used_bytes / MB,
        memory_total_mb: total_bytes / MB,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_and_clamps_raw_values() {
        let sample = sample_from_raw(123.4, 4 * 1024 * 1024 * 1024, 8 * 1024 * 1024 * 1024);
        assert_eq!(sample.cpu_percent, 100);
        assert_eq!(sample.memory_percent, 50);
        assert_eq!(sample.memory_used_mb, 4096);
        assert_eq!(sample.memory_total_mb, 8192);

        let empty = sample_from_raw(-2.0, 0, 0);
        assert_eq!(empty.cpu_percent, 0);
        assert_eq!(empty.memory_percent, 0);
        assert_eq!(empty.memory_total_mb, 0);
    }

    #[test]
    fn samples_live_system() {
        let mut monitor = SystemMonitor::new();
        let sample = monitor.sample();
        if sysinfo::IS_SUPPORTED_SYSTEM {
            assert!(sample.memory_total_mb > 0);
        }
        assert!(sample.cpu_percent <= 100);
        assert!(sample.memory_percent <= 100);
    }
}
