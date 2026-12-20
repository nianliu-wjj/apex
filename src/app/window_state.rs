//! 窗口几何与显示状态的原子持久化与恢复（§12.2）。

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use apex::platform::{ScreenInfo, WindowOptions, WindowStateSnapshot};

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

    /// 将已保存的尺寸与位置应用到基础 [`WindowOptions`]，并按当前可用显示器工作区做安全裁剪。
    ///
    /// 当外接显示器拔出或分辨率缩小时，自动把窗口拉回主屏可见工作区，并在顶部避开
    /// 菜单栏/刘海安全区（`safe_area_top`），避免窗口恢复在屏幕之外。
    #[must_use]
    pub fn restore_options_clamped(
        &self,
        window_id: &str,
        base: WindowOptions,
        screens: &[ScreenInfo],
    ) -> WindowOptions {
        let restored = self.restore_options(window_id, base);
        clamp_window_options_to_screens(restored, screens)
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

/// 将 [`WindowOptions`] 的尺寸与位置裁剪到给定显示器集合的可见工作区内。
#[must_use]
pub fn clamp_window_options_to_screens(
    options: WindowOptions,
    screens: &[ScreenInfo],
) -> WindowOptions {
    let Some(primary) = screens.first() else {
        return options;
    };
    let (raw_w, raw_h) = options.logical_size();
    let Some((x, y)) = options.position() else {
        let [l, t, r, b] = primary.work_area().edges();
        let max_w = ((r - l).max(1.0)) as u32;
        let max_h = ((b - t).max(1.0)) as u32;
        return options.with_size(raw_w.min(max_w).max(1), raw_h.min(max_h).max(1));
    };

    // 选择包含窗口中心点或与之相交的屏幕；若全都不相交（例如外接屏已断开）则回退到主屏。
    let cx = x + f64::from(raw_w) * 0.5;
    let cy = y + f64::from(raw_h) * 0.5;
    let target = screens
        .iter()
        .find(|screen| {
            let [l, t, r, b] = screen.work_area().edges();
            cx >= f64::from(l) && cx <= f64::from(r) && cy >= f64::from(t) && cy <= f64::from(b)
        })
        .unwrap_or(primary);

    let [left, top, right, bottom] = target.work_area().edges();
    let work_left = f64::from(left);
    // 顶部同时尊重工作区顶边和刘海/菜单栏安全区高度。
    let work_top = f64::from(top).max(target.safe_area_top());
    let work_right = f64::from(right);
    let work_bottom = f64::from(bottom);
    let avail_w = (work_right - work_left).max(1.0);
    let avail_h = (work_bottom - work_top).max(1.0);

    let clamped_w = raw_w.min(avail_w as u32).max(1);
    let clamped_h = raw_h.min(avail_h as u32).max(1);
    let max_x = (work_right - f64::from(clamped_w)).max(work_left);
    let max_y = (work_bottom - f64::from(clamped_h)).max(work_top);
    let clamped_x = x.clamp(work_left, max_x);
    let clamped_y = y.clamp(work_top, max_y);

    options
        .with_size(clamped_w, clamped_h)
        .with_position(clamped_x, clamped_y)
}

#[cfg(test)]
mod tests {
    use super::*;
    use apex::core::Rect;

    #[test]
    fn window_state_store_clamps_offscreen_window_into_visible_work_area() {
        let Some(frame) = Rect::from_xywh(0.0, 0.0, 1440.0, 900.0) else {
            return;
        };
        let Some(work) = Rect::from_xywh(0.0, 32.0, 1440.0, 868.0) else {
            return;
        };
        let screen = ScreenInfo::new(0, "Built-in", frame, work, 2.0, 37.0, None, None);
        let opts = WindowOptions::new("Main", 1600, 1000).with_position(4000.0, -200.0);
        let clamped = clamp_window_options_to_screens(opts, &[screen]);
        let (w, h) = clamped.logical_size();
        assert!(w <= 1440);
        assert!(h <= 863);
        assert!(clamped.position().is_some());
        if let Some((x, y)) = clamped.position() {
            assert!(x >= 0.0 && x + f64::from(w) <= 1440.0);
            assert!(y >= 37.0 && y + f64::from(h) <= 900.0);
        }
    }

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
