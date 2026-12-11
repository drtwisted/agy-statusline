//! Data ingestion, stdin JSON adapter, line-1 transcript peek, collectors, and TTL cache (Wave 3).

pub mod context;
pub mod demand;
pub mod payload;

pub use context::{
    Collector, CollectorInput, GitCoreInfo, GitInfo, GitRemoteEndpoint, GitRemoteInfo,
    GitWorktreeInfo, MemoryInfo, RenderContext, TranscriptStart,
};
pub use demand::{DataDemand, GitEligibility, RenderTarget, check_git_eligibility};
pub use payload::{
    AgentPayload, ContextWindowPayload, CostPayload, CurrentUsagePayload, ModelPayload,
    PayloadDecodeResult, PayloadDecodeStatus, QuotaBucketPayload, StdinPayload, SubagentPayload,
    VcsPayload, VimPayload, WorkspacePayload, decode_stdin_payload,
};
