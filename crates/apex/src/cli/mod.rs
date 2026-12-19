//! Apex engineering CLI: project scaffolding, hot-restart dev loop, cross-platform packaging,
//! cryptographic manifest signing/verification, delta patching updater, component catalog docs
//! generator, and live headless performance budget gates.

mod bench_gate;
#[allow(clippy::module_inception)]
mod cli;
mod css_tool;
mod dev_reload;
mod dev_target;
mod docs_gen;
mod error;
mod manifest_gate;
mod packager;
mod release_ext;
mod scaffold;
mod signer;
mod trust;
mod updater;

pub use bench_gate::{
    BenchMetrics, BudgetReport, BudgetViolation, evaluate_budget, run_live_headless_bench,
};
pub use cli::{Command, run_command, run_from_args};
pub use css_tool::{CssBuildOutput, CssScanReport, build_css, check_css};
pub use dev_reload::{DevWatcher, SnapshotSession, compute_workspace_fingerprint};
pub use dev_target::{
    BindAddress, DevTarget, TargetReadiness, check_readiness, resolve_bind_address,
};
pub use docs_gen::generate_catalog_docs;
pub use error::CliError;
pub use manifest_gate::{
    CoverageReport, ManifestEntry, ManifestPriority, ManifestStatus, check_manifest,
    encode_manifest, parse_manifest, summarize, verify_maturity_checklist, verify_test_references,
    write_behavior_manifest, write_component_manifest, write_feature_manifest,
};
pub use packager::{PackageConfig, PackageOutput, TargetPlatform, package_app};
pub use release_ext::{
    DocSymbolVerifier, ExtendedPackageFormat, ToolParamSpec, ToolSpec, TransactionalUpdater,
    VerifiedDevReloader, generate_extended_package_descriptor, macos_notarize_staple_plan,
    notarize_app,
};
pub use scaffold::{discover_apex_workspace, init_project, init_project_with_apex_path};
pub use signer::{KeyPair, SignedManifest, sha256, sha256_hex, sign_manifest, verify_manifest};
pub use trust::{
    KeyId, ReleaseCertificate, RootCertificate, SignedPackage, SignedRevocationList, TrustError,
    TrustStore,
};
pub use updater::{DeltaPatch, UpdateResult, apply_verified_update, compute_delta};
