//! Data ingestion, stdin JSON adapter, line-1 transcript peek, collectors, and TTL cache (Wave 3).

pub mod cache;
pub mod context;
pub mod demand;
pub mod memory;
pub mod payload;
pub mod transcript;

pub use cache::{
    CacheLookup, CachePolicy, DiskCache, cache_key_filename, resolve_cache_dir,
    resolve_cache_dir_with_env,
};
pub use context::{
    Collector, CollectorInput, GitCoreInfo, GitInfo, GitRemoteEndpoint, GitRemoteInfo,
    GitWorktreeInfo, MemoryInfo, RenderContext, TranscriptStart,
};
pub use demand::{DataDemand, GitEligibility, RenderTarget, check_git_eligibility};
pub use memory::{MemoryProvider, SysinfoMemoryProvider, collect_memory, collect_memory_with};
pub use payload::{
    AgentPayload, ContextWindowPayload, CostPayload, CurrentUsagePayload, ModelPayload,
    PayloadDecodeResult, PayloadDecodeStatus, QuotaBucketPayload, StdinPayload, SubagentPayload,
    VcsPayload, VimPayload, WorkspacePayload, decode_stdin_payload,
};
pub use transcript::{MAX_LINE1_BYTES, parse_rfc3339_to_epoch_ms, peek_transcript_start};
