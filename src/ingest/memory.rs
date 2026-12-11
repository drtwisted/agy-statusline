//! Cross-platform host physical RAM collector (`D5`) backed by minimal `sysinfo`.

use sysinfo::{MemoryRefreshKind, RefreshKind, System};

use crate::ingest::context::MemoryInfo;

/// Provider interface for querying raw host RAM metrics `(total_bytes, used_bytes, available_bytes)`.
pub trait MemoryProvider {
    /// Returns `(total_bytes, used_bytes, available_bytes)` when host RAM metrics are available.
    fn read_memory(&self) -> Option<(u64, u64, u64)>;
}

/// Default [`MemoryProvider`] querying RAM-only metrics via [`sysinfo::System`].
#[derive(Debug, Default, Clone, Copy)]
pub struct SysinfoMemoryProvider;

impl MemoryProvider for SysinfoMemoryProvider {
    fn read_memory(&self) -> Option<(u64, u64, u64)> {
        let system = System::new_with_specifics(
            RefreshKind::nothing().with_memory(MemoryRefreshKind::nothing().with_ram()),
        );
        Some((
            system.total_memory(),
            system.used_memory(),
            system.available_memory(),
        ))
    }
}

/// Collects host physical RAM metrics using [`SysinfoMemoryProvider`].
///
/// Returns `None` if total RAM is zero or unavailable.
#[must_use]
pub fn collect_memory() -> Option<MemoryInfo> {
    collect_memory_with(&SysinfoMemoryProvider)
}

/// Collects host physical RAM metrics using an injectable [`MemoryProvider`].
///
/// Returns `None` if the provider yields `None` or reports `total_bytes == 0`.
/// Clamps `used_bytes` to `total_bytes` and `used_percentage` to `0.0..=100.0`.
#[must_use]
pub fn collect_memory_with(provider: &dyn MemoryProvider) -> Option<MemoryInfo> {
    let (total_bytes, raw_used_bytes, raw_available_bytes) = provider.read_memory()?;
    if total_bytes == 0 {
        return None;
    }

    let used_bytes = raw_used_bytes.min(total_bytes);
    let available_bytes = raw_available_bytes.min(total_bytes);
    #[allow(clippy::cast_precision_loss)]
    let used_percentage = ((used_bytes as f64 / total_bytes as f64) * 100.0).clamp(0.0, 100.0);

    Some(MemoryInfo {
        total_bytes,
        used_bytes,
        available_bytes,
        used_percentage,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    struct StubMemoryProvider(Option<(u64, u64, u64)>);

    impl MemoryProvider for StubMemoryProvider {
        fn read_memory(&self) -> Option<(u64, u64, u64)> {
            self.0
        }
    }

    #[test]
    fn live_memory_collection_returns_valid_bounded_snapshot() {
        let info = collect_memory().expect("live host memory snapshot should be available");
        assert!(info.total_bytes > 0);
        assert!(info.used_bytes <= info.total_bytes);
        assert!((0.0..=100.0).contains(&info.used_percentage));
    }

    #[test]
    fn zero_total_and_unavailable_memory_degrade_to_none() {
        assert_eq!(
            collect_memory_with(&StubMemoryProvider(Some((0, 0, 0)))),
            None
        );
        assert_eq!(collect_memory_with(&StubMemoryProvider(None)), None);
    }

    #[test]
    fn clamps_used_bytes_and_computes_exact_percentage() {
        let normal = collect_memory_with(&StubMemoryProvider(Some((
            16_000_000_000,
            4_000_000_000,
            12_000_000_000,
        ))))
        .expect("normal memory reading should succeed");
        assert_eq!(normal.total_bytes, 16_000_000_000);
        assert_eq!(normal.used_bytes, 4_000_000_000);
        assert_eq!(normal.available_bytes, 12_000_000_000);
        assert!((normal.used_percentage - 25.0).abs() < 1e-9);

        let clamped = collect_memory_with(&StubMemoryProvider(Some((1_000, 1_500, 2_000))))
            .expect("clamped reading should succeed");
        assert_eq!(clamped.used_bytes, 1_000);
        assert_eq!(clamped.available_bytes, 1_000);
        assert!((clamped.used_percentage - 100.0).abs() < 1e-9);
    }
}
