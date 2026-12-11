//! Tests for asset extension allowlist, root path scoping, and decoded memory/cache budgets.

use std::path::Path;

use apex_assets::{AssetBudgetCache, AssetScope, AssetSecurityError};
use apex_core::PhysicalSize;

#[test]
fn asset_scope_enforces_extension_allowlist_sandbox_and_size_budgets()
-> Result<(), Box<dyn std::error::Error>> {
    let scope = AssetScope::new(Path::new("workspace/docs"));
    assert!(
        scope
            .validate_relative_path(Path::new("images/diagram.png"))
            .is_ok()
    );
    assert!(
        scope
            .validate_relative_path(Path::new("photo.WEBP"))
            .is_ok()
    );
    assert!(
        scope
            .validate_relative_path(Path::new("icons/app.ICO"))
            .is_ok()
    );
    assert_eq!(
        scope.validate_relative_path(Path::new("../secrets.png")),
        Err(AssetSecurityError::PathTraversal)
    );
    assert_eq!(
        scope.validate_relative_path(Path::new("payload.exe")),
        Err(AssetSecurityError::DisallowedExtension)
    );
    assert!(scope.validate_encoded_size(20 * 1024 * 1024).is_ok());
    assert_eq!(
        scope.validate_encoded_size(20 * 1024 * 1024 + 1),
        Err(AssetSecurityError::FileTooLarge {
            bytes: 20 * 1024 * 1024 + 1,
            limit: 20 * 1024 * 1024,
        })
    );
    assert!(
        scope
            .validate_decoded_dimensions(PhysicalSize::new(2000, 2000))
            .is_ok()
    );
    assert!(matches!(
        scope.validate_decoded_dimensions(PhysicalSize::new(3000, 2000)),
        Err(AssetSecurityError::PixelBudgetExceeded { .. })
    ));

    // 48 MiB 预算缓存按 LRU 自动驱逐最久未使用的资产条目。
    let mut cache = AssetBudgetCache::new(1024);
    cache.insert("a", 400);
    cache.insert("b", 400);
    assert!(cache.touch("a"));
    let evicted = cache.insert("c", 400);
    assert_eq!(evicted, vec!["b".to_string()]);
    assert!(cache.used_bytes() <= 1024);
    Ok(())
}
