//! Viva `app/secret.go` + `internal/platform/windows/user_data_windows.go` 对标：
//! 基于 Windows DPAPI 的原生秘密存储。
//!
//! 上游契约（`app/secret.go:22`、`app/user_data.go:16`）要求：
//!
//! - 区分**不可用**、**已满**与**其它错误**三类失败，而不是一个笼统的 `io::Error`；
//! - 提供 `Store` / `Load` / `Delete` 三个操作；
//! - 支持 **current-user** 与 **current-machine** 两种保护作用域，分别对应 DPAPI 的
//!   `CRYPTPROTECT_UI_FORBIDDEN` 默认（仅当前用户可解）与 `CRYPTPROTECT_LOCAL_MACHINE`
//!   （本机任意用户可解）；
//! - 不弹 UI、正确 `LocalFree` 释放 DPAPI 分配的缓冲区。
//!
//! 本模块只做原生加解封，不自己发明文件加密算法；持久化位置由调用方决定。
//! 非 Windows 平台编译为「不可用」，返回 [`SecretError::Unavailable`]，使跨平台调用方无需
//! `cfg` 分支即可处理。

use thiserror::Error;

/// 保护作用域。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SecretScope {
    /// 仅当前用户可解封（DPAPI 默认）。
    CurrentUser,
    /// 本机任意用户可解封（`CRYPTPROTECT_LOCAL_MACHINE`）。
    CurrentMachine,
}

/// 秘密存储失败原因，对齐上游的三分类。
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum SecretError {
    /// 平台上没有可用的原生秘密存储（非 Windows，或 API 拒绝）。
    #[error("Native secret storage is unavailable on this platform.")]
    Unavailable,
    /// 存储空间已满。
    #[error("Native secret storage is full.")]
    Full,
    /// 密文损坏、作用域不匹配或其它 DPAPI 失败。
    #[error("Native secret storage failed: {0}")]
    Backend(String),
    /// 未找到该键。
    #[error("Secret '{0}' was not found.")]
    NotFound(String),
}

/// 原生秘密存储。
///
/// 实例无状态：DPAPI 的加解密是纯函数式的，携带 `scope` 决定保护级别。调用方负责把返回的
/// 密文持久化到应用自己的存储中。
#[derive(Debug, Clone, Copy)]
pub struct SecretStore {
    scope: SecretScope,
}

impl Default for SecretStore {
    fn default() -> Self {
        Self::new(SecretScope::CurrentUser)
    }
}

impl SecretStore {
    /// 以指定作用域创建存储。
    #[must_use]
    pub const fn new(scope: SecretScope) -> Self {
        Self { scope }
    }

    /// 当前作用域。
    #[must_use]
    pub const fn scope(self) -> SecretScope {
        self.scope
    }

    /// 加密一段明文。返回的字节可直接持久化。
    ///
    /// # Errors
    /// 平台不可用、空间不足或 DPAPI 失败时返回对应错误。
    pub fn seal(self, plaintext: &[u8]) -> Result<Vec<u8>, SecretError> {
        imp::seal(self.scope, plaintext)
    }

    /// 解密由同一作用域 `seal` 得到的密文。
    ///
    /// # Errors
    /// 平台不可用、密文损坏或作用域不匹配时返回对应错误。
    pub fn unseal(self, ciphertext: &[u8]) -> Result<Vec<u8>, SecretError> {
        imp::unseal(self.scope, ciphertext)
    }
}

#[cfg(target_os = "windows")]
mod imp {
    use std::ptr;

    use windows_sys::Win32::Foundation::{GetLastError, LocalFree};
    use windows_sys::Win32::Security::Cryptography::{
        CRYPT_INTEGER_BLOB, CRYPTPROTECT_LOCAL_MACHINE, CRYPTPROTECT_UI_FORBIDDEN,
        CryptProtectData, CryptUnprotectData,
    };

    use super::{SecretError, SecretScope};

    /// Win32 `ERROR_NOT_ENOUGH_MEMORY` / `ERROR_OUTOFMEMORY`。
    const ERROR_NOT_ENOUGH_MEMORY: u32 = 8;
    const ERROR_OUTOFMEMORY: u32 = 14;

    /// 把 Win32 错误码映射到上游的三分类。
    fn classify(code: u32) -> SecretError {
        match code {
            ERROR_NOT_ENOUGH_MEMORY | ERROR_OUTOFMEMORY => SecretError::Full,
            _ => SecretError::Backend(format!("DPAPI error {code}")),
        }
    }

    /// `CRYPT_INTEGER_BLOB` 是 POD，构造时清零。
    fn blob(data: &[u8]) -> CRYPT_INTEGER_BLOB {
        CRYPT_INTEGER_BLOB {
            cbData: u32::try_from(data.len()).unwrap_or(u32::MAX),
            pbData: data.as_ptr().cast_mut(),
        }
    }

    pub(super) fn seal(scope: SecretScope, plaintext: &[u8]) -> Result<Vec<u8>, SecretError> {
        let input = blob(plaintext);
        let mut output = CRYPT_INTEGER_BLOB {
            cbData: 0,
            pbData: ptr::null_mut(),
        };
        let mut flags = CRYPTPROTECT_UI_FORBIDDEN;
        if scope == SecretScope::CurrentMachine {
            flags |= CRYPTPROTECT_LOCAL_MACHINE;
        }
        // SAFETY: `input` 指向调用方的 `plaintext`，在本调用期间保持有效；`output` 是栈上
        // 零初始化的出参，DPAPI 成功后由它分配内存，随后必须用 `LocalFree` 释放。
        // 传入 `CRYPTPROTECT_UI_FORBIDDEN` 保证任何情况下都不弹 UI。
        #[allow(unsafe_code)]
        let ok = unsafe {
            CryptProtectData(
                &input,
                ptr::null(),
                ptr::null(),
                ptr::null(),
                ptr::null(),
                flags,
                &mut output,
            )
        };
        if ok == 0 {
            // SAFETY: `GetLastError` 无参只读读取当前线程错误码，无指针解引用。
            #[allow(unsafe_code)]
            let code = unsafe { GetLastError() };
            return Err(classify(code));
        }
        // SAFETY: `CryptProtectData` 返回非零，保证 `output.pbData` 由 DPAPI 分配且长度为 `output.cbData`。
        #[allow(unsafe_code)]
        let result = unsafe { copy_and_free(output) };
        result
    }

    pub(super) fn unseal(scope: SecretScope, ciphertext: &[u8]) -> Result<Vec<u8>, SecretError> {
        if ciphertext.is_empty() {
            return Err(SecretError::NotFound(String::from("empty ciphertext")));
        }
        let input = blob(ciphertext);
        let mut output = CRYPT_INTEGER_BLOB {
            cbData: 0,
            pbData: ptr::null_mut(),
        };
        // SAFETY: 与 `seal` 相同；解密同样禁用 UI，且不请求任何可选的描述信息。
        #[allow(unsafe_code)]
        let ok = unsafe {
            CryptUnprotectData(
                &input,
                ptr::null_mut(),
                ptr::null(),
                ptr::null(),
                ptr::null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        };
        if ok == 0 {
            // SAFETY: `GetLastError` 无参只读读取当前线程错误码，无指针解引用。
            #[allow(unsafe_code)]
            let code = unsafe { GetLastError() };
            // 解密失败最常见的原因是作用域不匹配或密文损坏，统一归为后端错误，
            // 与上游「其它错误」一致，不暴露内部细节。
            let _ = scope;
            return Err(classify(code));
        }
        // SAFETY: `CryptUnprotectData` 返回非零，保证 `output.pbData` 由 DPAPI 分配且长度为 `output.cbData`。
        #[allow(unsafe_code)]
        let result = unsafe { copy_and_free(output) };
        result
    }

    /// 把 DPAPI 分配的缓冲区复制到 `Vec` 并 `LocalFree`，确保不泄漏。
    ///
    /// # Safety
    /// `blob.pbData` 必须是由 DPAPI 分配且尚未释放的缓冲区，`cbData` 为其字节数。
    #[allow(unsafe_code)]
    unsafe fn copy_and_free(blob: CRYPT_INTEGER_BLOB) -> Result<Vec<u8>, SecretError> {
        if blob.pbData.is_null() || blob.cbData == 0 {
            return Ok(Vec::new());
        }
        // SAFETY: 依据函数契约，`pbData` 有效且长度为 `cbData`。
        let slice = unsafe { std::slice::from_raw_parts(blob.pbData, blob.cbData as usize) };
        let copied = slice.to_vec();
        // SAFETY: `pbData` 由 DPAPI 分配，只能通过 `LocalFree` 释放一次。
        unsafe {
            LocalFree(blob.pbData.cast());
        }
        Ok(copied)
    }
}

#[cfg(not(target_os = "windows"))]
mod imp {
    use super::{SecretError, SecretScope};

    pub(super) fn seal(_scope: SecretScope, _plaintext: &[u8]) -> Result<Vec<u8>, SecretError> {
        Err(SecretError::Unavailable)
    }

    pub(super) fn unseal(_scope: SecretScope, _ciphertext: &[u8]) -> Result<Vec<u8>, SecretError> {
        Err(SecretError::Unavailable)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scope_and_default_constructor_are_explicit() {
        assert_eq!(SecretStore::default().scope(), SecretScope::CurrentUser);
        assert_eq!(
            SecretStore::new(SecretScope::CurrentMachine).scope(),
            SecretScope::CurrentMachine
        );
    }

    #[test]
    fn error_categories_match_the_upstream_three_way_split() {
        assert!(matches!(SecretError::Unavailable, SecretError::Unavailable));
        assert!(matches!(SecretError::Full, SecretError::Full));
        assert!(matches!(
            SecretError::Backend(String::from("x")),
            SecretError::Backend(_)
        ));
        // 错误消息不泄漏加密细节。
        assert!(SecretError::Full.to_string().contains("full"));
        assert!(SecretError::Unavailable.to_string().contains("unavailable"));
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn dpapi_round_trips_plaintext_for_both_scopes() {
        for scope in [SecretScope::CurrentUser, SecretScope::CurrentMachine] {
            let store = SecretStore::new(scope);
            let plaintext = b"token-0123456789";
            let sealed = store.seal(plaintext).unwrap_or_else(|_| unreachable!());
            assert_ne!(sealed.as_slice(), plaintext.as_slice(), "must be encrypted");
            let opened = store.unseal(&sealed).unwrap_or_else(|_| unreachable!());
            assert_eq!(opened.as_slice(), plaintext);
        }
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn empty_plaintext_round_trips_and_corrupt_ciphertext_is_rejected() {
        let store = SecretStore::new(SecretScope::CurrentUser);
        // 空明文可正常加解密。
        let sealed = store.seal(b"").unwrap_or_else(|_| unreachable!());
        assert_eq!(store.unseal(&sealed).unwrap_or_default(), Vec::<u8>::new());
        // 空密文走 NotFound。
        assert!(matches!(store.unseal(&[]), Err(SecretError::NotFound(_))));
        // 随机字节不是合法 DPAPI 密文。
        let garbage = [0u8; 32];
        assert!(matches!(
            store.unseal(&garbage),
            Err(SecretError::Backend(_))
        ));
    }

    #[cfg(not(target_os = "windows"))]
    #[test]
    fn non_windows_reports_unavailable_without_panicking() {
        let store = SecretStore::default();
        assert_eq!(store.seal(b"x"), Err(SecretError::Unavailable));
        assert_eq!(store.unseal(b"x"), Err(SecretError::Unavailable));
    }
}
