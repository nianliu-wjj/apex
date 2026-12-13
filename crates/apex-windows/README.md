# apex-windows

Windows 平台桥白名单 crate：基于 DPAPI 的原生秘密存储与 Windows 11 Mica / Acrylic / Tabbed 原生背景材质。

## 模块作用

工作区对其余所有 crate 强制 `forbid(unsafe_code)`。需要直接调用 Win32 API 的能力集中在本 crate，并按**逐处** `#[allow(unsafe_code)]` + 安全契约注释实现。`lib.rs` 声明 `#![deny(unsafe_code)]`：任何未标注的 `unsafe` 块都会被拦截，只有显式 `#[allow(unsafe_code)]` 的条目可以调用 Win32。

这与 `apex-macos` 对等，两者都不反向依赖 `apex-platform`——句柄以裸数值 `NativeWindowHandle` 传递，避免平台桥 crate 依赖上层窗口类型。

- **依赖**：`apex-core`（workspace 依赖）、`thiserror`；Windows 下 `windows-sys 0.61`（`Win32_Foundation`、`Win32_Graphics_Dwm`、`Win32_System_LibraryLoader`、`Win32_UI_WindowsAndMessaging`、`Win32_Security_Cryptography`、`Win32_Security_Credentials`）。
- **被依赖**：当前仓库内尚无 crate 声明依赖它。
- **非 Windows 编译**：两个模块都有 `#[cfg(not(target_os = "windows"))]` 空实现，`SecretStore` 返回 `SecretError::Unavailable`，`detect_capability` 返回 `BackdropCapability::Unsupported`，跨平台调用方无需 `cfg` 分支。

## 已实现功能

`secret.rs`：

- `SecretScope::{CurrentUser, CurrentMachine}`：分别映射 DPAPI 默认（仅当前用户可解）与 `CRYPTPROTECT_LOCAL_MACHINE`（本机任意用户可解）。
- `SecretError::{Unavailable, Full, Backend(String), NotFound(String)}`：对齐上游 `app/secret.go` 的三分类失败（不可用 / 已满 / 其它），而非笼统 `io::Error`。
- `SecretStore::{new(scope), default(), scope, seal, unseal}`：`seal(&[u8]) -> Vec<u8>` 返回可直接持久化的密文，`unseal(&[u8]) -> Vec<u8>` 解封；实例无状态（`Copy`），持久化位置由调用方决定。
- Win32 错误码 `ERROR_NOT_ENOUGH_MEMORY(8)` / `ERROR_OUTOFMEMORY(14)` 映射为 `SecretError::Full`，其余为 `Backend("DPAPI error {code}")`；空密文走 `NotFound`；空明文可正常往返；DPAPI 缓冲区经 `copy_and_free` 复制后 `LocalFree`；所有调用带 `CRYPTPROTECT_UI_FORBIDDEN`，任何情况下不弹 UI。

`backdrop.rs`：

- `BackdropCapability::{Unsupported, LegacyAcrylic, SystemBackdrop}`（派生 `PartialOrd` / `Ord`，序关系反映能力强弱）。
- `BackdropMaterial::{Mica, Acrylic, Tabbed, None}` → `DWM_SYSTEMBACKDROP_TYPE` 2 / 3 / 4 / 1（`DWMSBT_MAINWINDOW` / `DWMSBT_TRANSIENTWINDOW` / `DWMSBT_TABBEDWINDOW` / `DWMSBT_NONE`）。
- `BackdropOutcome::{capability, applied, dark}`：`applied` 可能低于请求值（降级）或为 `None`（不支持）。
- `detect_capability()`：用 `RtlGetVersion`（而非会说谎的 `GetVersionEx`）取真实构建号，`>= 22621`（Win11 22H2）为 `SystemBackdrop`，`>= 18362`（Win10 1903）为 `LegacyAcrylic`，否则 `Unsupported`。
- `NativeWindowHandle::{from_raw(usize), raw()}`：与 `apex-platform::Window` 解耦的裸句柄。
- `apply_backdrop(handle, material, dark) -> BackdropOutcome`（`unsafe fn`）：先设 `DWMWA_USE_IMMERSIVE_DARK_MODE`（属性 20），再按能力等级应用材质；SystemBackdrop 被 DWM 拒绝时自动退回旧版 Acrylic。

## 实现原理

### `SetWindowCompositionAttribute` 动态解析

旧版 Acrylic 的唯一入口 `SetWindowCompositionAttribute` **没有**被 windows-sys 导出，只能从 `user32.dll` 运行时解析。源码在类型定义处直接标注了这一点（`crates/apex-windows/src/backdrop.rs`）：

```rust
#[allow(unsafe_code)]
/// `SetWindowCompositionAttribute` 未在 windows-sys 中公开导出，必须用
/// `GetProcAddress` 从 `user32.dll` 动态解析。
type SetCompositionAttr =
    unsafe extern "system" fn(*mut c_void, *mut WindowCompositionAttribData) -> i32;
```

```rust
fn resolve_set_composition_attr() -> Option<SetCompositionAttr> {
    unsafe {
        let module = GetModuleHandleW(wide("user32.dll").as_ptr());
        if module.is_null() {
            return None;
        }
        let address = GetProcAddress(module, c"SetWindowCompositionAttribute".as_ptr().cast());
        address.map(|function| std::mem::transmute::<_, SetCompositionAttr>(function))
    }
}
```

`ACCENT_POLICY` 使用 `accent_flags: 2` 与极淡的白色着色 `0x40FF_FFFF`（ABGR），真实色调由窗口内容决定。解析失败时返回 `Unsupported` 而不是伪造成功。

### 能力探测与降级决策

```mermaid
flowchart TD
    A[apply_backdrop] --> B[DWM 深色模式属性 20]
    B --> C{detect_capability}
    C -- SystemBackdrop --> D[DWMWA_SYSTEMBACKDROP_TYPE=38]
    D -- S_OK --> E[applied = 请求材质]
    D -- 失败 --> F[apply_legacy_acrylic]
    C -- LegacyAcrylic --> F
    C -- Unsupported --> G[applied = None]
    F -- GetProcAddress 成功 --> H[ACCENT_ENABLE_ACRYLICBLURBEHIND]
    F -- 解析失败 --> G
```

`detect_capability` 只依据构建号做保守判断：旧版探测本身需要真实窗口句柄，而该函数无参，因此不做句柄级探测。

### DPAPI 封解封

```rust
pub(super) fn seal(scope: SecretScope, plaintext: &[u8]) -> Result<Vec<u8>, SecretError> {
    let input = blob(plaintext);
    let mut output = CRYPT_INTEGER_BLOB { cbData: 0, pbData: ptr::null_mut() };
    // ... SAFETY 注释见源码 ...
    let mut flags = CRYPTPROTECT_UI_FORBIDDEN;
    if scope == SecretScope::CurrentMachine { flags |= CRYPTPROTECT_LOCAL_MACHINE; }
    let ok = unsafe { CryptProtectData(&input, ptr::null(), ptr::null(), ptr::null(), ptr::null(), flags, &mut output) };
    if ok == 0 { return Err(classify(unsafe { GetLastError() })); }
    unsafe { copy_and_free(output) }
}
```

`copy_and_free` 把 `pbData` 复制进 `Vec` 后 `LocalFree`；解密失败（作用域不匹配或密文损坏）统一归为 `Backend`，不暴露加密细节。

## 使用方式

```rust
use apex_windows::{
    BackdropCapability, BackdropMaterial, NativeWindowHandle, SecretScope, SecretStore,
    apply_backdrop, detect_capability,
};

// 1. 原生秘密存储：同作用域 seal/unseal，密文交给调用方持久化。
let store = SecretStore::new(SecretScope::CurrentUser);
let sealed = store.seal(b"token-0123456789")?;
let opened = store.unseal(&sealed)?;
assert_eq!(opened, b"token-0123456789".to_vec());

// 2. 能力探测：任何平台都返回确定结果，不 panic。
assert!(matches!(
    detect_capability(),
    BackdropCapability::Unsupported
        | BackdropCapability::LegacyAcrylic
        | BackdropCapability::SystemBackdrop
));

// 3. 应用背景材质：需要真实的本进程 HWND，此处只演示调用形状。
fn apply_to(raw: usize) {
    // SAFETY: 调用方必须保证 raw 是有效且存活的 Win32 HWND。
    let outcome = unsafe {
        apply_backdrop(NativeWindowHandle::from_raw(raw), BackdropMaterial::Mica, true)
    };
    let _ = (outcome.capability(), outcome.applied(), outcome.dark());
}
```

完整真机验证见 `crates/apex-windows/tests/backdrop_native.rs`：用 `CreateWindowExW` 创建一个 `STATIC` 顶层窗口，依次应用 Mica / Acrylic / Tabbed 并断言 `BackdropOutcome::applied` 与探测能力一致，最后 `DestroyWindow`。

## 已知限制

- 能力探测只看构建号，不验证 DWM 是否真的接受 `DWMWA_SYSTEMBACKDROP_TYPE`（远程会话、禁用透明效果等情况可能降级）。
- `apply_backdrop` 是 `unsafe fn`：句柄有效性由调用方保证，函数内部无法校验 `HWND` 归属。
- `SecretStore` 只做原生加解封，不负责持久化位置、密钥轮换或作用域迁移；`seal` 同一明文的输出因 DPAPI 内部随机化而每次不同（源码测试断言了 `sealed != plaintext`）。
- 旧版 Acrylic 路径返回的 `BackdropOutcome.dark` 恒为 `false`，不反映此前已设置的深色标题栏。
- `CurrentMachine` 作用域下本机任意用户均可解封，不适合高敏感凭据。
- `windows-sys` 0.61 未导出 `SetWindowCompositionAttribute`，旧版 Acrylic 路径依赖 `GetProcAddress`；该符号在未来 Windows 版本上不保证存在。

## 测试与校验

```sh
cargo test -p apex-windows --all-targets
cargo clippy -p apex-windows --all-targets -- -D warnings
```
