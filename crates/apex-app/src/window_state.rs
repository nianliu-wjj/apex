//! 窗口几何与显示状态的原子持久化与恢复（§12.2）。

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use apex_platform::{WindowOptions, WindowStateSnapshot};

/// 跨会话窗口状态持久化表（采用临时文件 + 原子重命名防崩溃写坏，损坏时安全降级为空表）。
#[derive(Debug, Clone)]
pub struct WindowStateStore {
    path: PathBuf,
    entries: BTreeMap<String, WindowStateSnapshot>,
}

impl WindowStateStore {
    /// 从磁盘载入窗口状态；文件不存在或格式损坏时安全返回空表而不 panic。
    #[must_use]
    pub fn load(path: impl Into<PathBuf>) -> Self {
        let path = path.into();
        let mut entries = BTreeMap::new();
        if let Ok(raw) = fs::read_to_string(&path) {
            for line in raw.lines() {
                let parts: Vec<&str> = line.split('\t').collect();
                if parts.len() == 7
                    && let (Ok(w), Ok(h), Ok(max), Ok(full), Ok(scale)) = (
                        parts[1].parse::<u32>(),
                        parts[2].parse::<u32>(),
                        parts[4].parse::<bool>(),
                        parts[5].parse::<bool>(),
                        parts[6].parse::<f64>(),
                    )
                {
                    let pos = parts[3].split_once(',').and_then(|(xs, ys)| {
                        Some((xs.parse::<f64>().ok()?, ys.parse::<f64>().ok()?))
                    });
                    entries.insert(
                        parts[0].to_owned(),
                        WindowStateSnapshot::new((w.max(1), h.max(1)), pos, max, full, scale),
                    );
                }
            }
        }
        Self { path, entries }
    }

    /// 记录指定逻辑窗口的最新状态快照。
    pub fn record(&mut self, window_id: impl Into<String>, snapshot: WindowStateSnapshot) {
        self.entries.insert(window_id.into(), snapshot);
    }

    /// 读取已保存的窗口状态快照。
    #[must_use]
    pub fn get(&self, window_id: &str) -> Option<&WindowStateSnapshot> {
        self.entries.get(window_id)
    }

    /// 将已保存的尺寸与位置应用到基础 [`WindowOptions`]。
    #[must_use]
    pub fn restore_options(&self, window_id: &str, base: WindowOptions) -> WindowOptions {
        let Some(snap) = self.entries.get(window_id) else {
            return base;
        };
        let (w, h) = snap.logical_size();
        let mut opts = base.with_size(w, h);
        if let Some((x, y)) = snap.position()
            && x.is_finite()
            && y.is_finite()
        {
            opts = opts.with_position(x, y);
        }
        opts
    }

    /// 原子写盘保存所有窗口状态。
    ///
    /// # Errors
    /// 目录创建、写入临时文件或原子重命名失败时返回 [`std::io::Error`]。
    pub fn save(&self) -> std::io::Result<()> {
        if let Some(parent) = self.path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent)?;
        }
        let mut body = String::new();
        for (id, snap) in &self.entries {
            let (w, h) = snap.logical_size();
            let pos = match snap.position() {
                Some((x, y)) => format!("{x},{y}"),
                None => String::from("none"),
            };
            body.push_str(&format!(
                "{id}\t{w}\t{h}\t{pos}\t{}\t{}\t{}\n",
                snap.is_maximized(),
                snap.is_fullscreen(),
                snap.scale_factor()
            ));
        }
        let tmp = self.path.with_extension("tmp");
        fs::write(&tmp, body.as_bytes())?;
        fs::rename(&tmp, &self.path)?;
        Ok(())
    }

    /// 持久化目标路径。
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_state_store_roundtrips_atomically_and_tolerates_corruption() -> std::io::Result<()> {
        let path = std::env::temp_dir().join(format!("apex-winstate-{}.tsv", std::process::id()));
        let _ = fs::remove_file(&path);
        let mut store = WindowStateStore::load(&path);
        let snap = WindowStateSnapshot::new((1280, 720), Some((100.0, 50.0)), false, false, 1.5);
        store.record("main", snap);
        store.save()?;

        let loaded = WindowStateStore::load(&path);
        assert_eq!(loaded.get("main"), Some(&snap));
        let _opts = loaded.restore_options("main", WindowOptions::new("Main", 800, 600));

        // 损坏文件安全降级不 panic。
        fs::write(&path, "corrupted\tdata\n")?;
        let recovered = WindowStateStore::load(&path);
        assert!(recovered.get("main").is_none());
        let _ = fs::remove_file(&path);
        Ok(())
    }
}
