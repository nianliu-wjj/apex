//! 平台媒体服务契约：`VideoService` 与 `AudioOutputService`（见 §6.8.3 API 草案，决策 A5）。
//!
//! 遵循决策 A5/A6：播放器 UI 壳由 `apex-components::widgets::video_player_view` 纯自绘实现，
//! 音视频解码、帧表面产出与音频输出设备控制经本模块的安全平台 trait 接入操作系统能力。

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

use thiserror::Error;

/// 媒体服务错误。
#[derive(Debug, Error, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum MediaError {
    /// 目标句柄无效或已关闭。
    #[error("invalid media handle: {0}")]
    InvalidHandle(u64),
    /// 不支持的媒体来源或编解码器（例如 DRM 内容按 §6.8.3 明确不支持）。
    #[error("unsupported media source or codec: {0}")]
    Unsupported(String),
    /// 媒体路径或 URL 未通过安全白名单校验。
    #[error("disallowed media source: {0}")]
    DisallowedSource(String),
    /// 底层设备不可用。
    #[error("media device unavailable: {0}")]
    DeviceUnavailable(String),
}

/// 视频/音频输入来源。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MediaSource {
    /// 本地文件路径。
    File(PathBuf),
    /// 允许的 `https://` 流地址。
    HttpsUrl(String),
    /// 内存缓冲（用于测试或嵌入短片）。
    Memory {
        /// MIME 类型（如 `"video/mp4"`）。
        mime: String,
        /// 编码字节。
        bytes: Vec<u8>,
    },
}

impl MediaSource {
    /// 安全边界校验：拒绝 `javascript:` / `file:` 绕过、空路径与非法协议。
    ///
    /// # Errors
    /// 来源不合法时返回 [`MediaError::DisallowedSource`]。
    pub fn validate(&self) -> Result<(), MediaError> {
        match self {
            Self::File(path) if path.as_os_str().is_empty() => Err(MediaError::DisallowedSource(
                String::from("empty file path"),
            )),
            Self::HttpsUrl(url) => {
                let lower = url.trim().to_ascii_lowercase();
                if lower.starts_with("https://") && lower.len() > 8 {
                    Ok(())
                } else {
                    Err(MediaError::DisallowedSource(format!(
                        "only https:// media URLs are permitted, got `{url}`"
                    )))
                }
            }
            Self::Memory { bytes, .. } if bytes.is_empty() => Err(MediaError::DisallowedSource(
                String::from("empty media buffer"),
            )),
            _ => Ok(()),
        }
    }
}

/// 活跃视频会话句柄。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct VideoHandle(u64);

impl VideoHandle {
    /// 构造视频句柄。
    #[must_use]
    pub const fn new(id: u64) -> Self {
        Self(id)
    }

    /// 原始会话编号。
    #[must_use]
    pub const fn id(&self) -> u64 {
        self.0
    }
}

/// 平台产出的视频帧表面元数据（与 `apex-render::external` 外部纹理路径对接）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrameSurface {
    width: u32,
    height: u32,
    pts: Duration,
    rgba: Vec<u8>,
}

impl FrameSurface {
    /// 构造视频帧表面元数据。
    #[must_use]
    pub const fn new(width: u32, height: u32, pts: Duration, rgba: Vec<u8>) -> Self {
        Self {
            width,
            height,
            pts,
            rgba,
        }
    }

    /// 物理像素宽度。
    #[must_use]
    pub const fn width(&self) -> u32 {
        self.width
    }

    /// 物理像素高度。
    #[must_use]
    pub const fn height(&self) -> u32 {
        self.height
    }

    /// 显示时间戳（PTS）。
    #[must_use]
    pub const fn pts(&self) -> Duration {
        self.pts
    }

    /// 帧 RGBA8 像素数据。
    #[must_use]
    pub fn rgba(&self) -> &[u8] {
        &self.rgba
    }
}

/// 平台视频解码与播放服务 trait（见 §6.8.3 API 草案）。
pub trait VideoService: Send {
    /// 打开媒体来源，返回会话句柄。
    ///
    /// # Errors
    /// 来源非法、不受支持或解码器初始化失败时返回 [`MediaError`]。
    fn open(&mut self, source: MediaSource) -> Result<VideoHandle, MediaError>;

    /// 开始播放。
    ///
    /// # Errors
    /// 句柄无效时返回 [`MediaError::InvalidHandle`]。
    fn play(&mut self, handle: VideoHandle) -> Result<(), MediaError>;

    /// 暂停播放。
    ///
    /// # Errors
    /// 句柄无效时返回 [`MediaError::InvalidHandle`]。
    fn pause(&mut self, handle: VideoHandle) -> Result<(), MediaError>;

    /// 跳转到目标播放位置。
    ///
    /// # Errors
    /// 句柄无效时返回 [`MediaError::InvalidHandle`]。
    fn seek(&mut self, handle: VideoHandle, position: Duration) -> Result<(), MediaError>;

    /// 抓取当前最新已解码视频帧（无新帧返回 `Ok(None)`）。
    ///
    /// # Errors
    /// 句柄无效或解码错误时返回 [`MediaError`]。
    fn frame(&mut self, handle: VideoHandle) -> Result<Option<FrameSurface>, MediaError>;

    /// 关闭会话并释放解码资源。
    fn close(&mut self, handle: VideoHandle);
}

#[derive(Debug)]
struct HeadlessVideoSession {
    playing: bool,
    position: Duration,
    duration: Duration,
    size: (u32, u32),
}

/// 确定性无头视频服务实现（用于三平台契约与播放/seek 回归测试）。
#[derive(Debug, Default)]
pub struct HeadlessVideoService {
    next_id: u64,
    sessions: HashMap<u64, HeadlessVideoSession>,
}

impl VideoService for HeadlessVideoService {
    fn open(&mut self, source: MediaSource) -> Result<VideoHandle, MediaError> {
        source.validate()?;
        self.next_id += 1;
        let id = self.next_id;
        self.sessions.insert(
            id,
            HeadlessVideoSession {
                playing: false,
                position: Duration::ZERO,
                duration: Duration::from_secs(60),
                size: (16, 9),
            },
        );
        Ok(VideoHandle(id))
    }

    fn play(&mut self, handle: VideoHandle) -> Result<(), MediaError> {
        let session = self
            .sessions
            .get_mut(&handle.0)
            .ok_or(MediaError::InvalidHandle(handle.0))?;
        session.playing = true;
        Ok(())
    }

    fn pause(&mut self, handle: VideoHandle) -> Result<(), MediaError> {
        let session = self
            .sessions
            .get_mut(&handle.0)
            .ok_or(MediaError::InvalidHandle(handle.0))?;
        session.playing = false;
        Ok(())
    }

    fn seek(&mut self, handle: VideoHandle, position: Duration) -> Result<(), MediaError> {
        let session = self
            .sessions
            .get_mut(&handle.0)
            .ok_or(MediaError::InvalidHandle(handle.0))?;
        session.position = position.min(session.duration);
        Ok(())
    }

    fn frame(&mut self, handle: VideoHandle) -> Result<Option<FrameSurface>, MediaError> {
        let session = self
            .sessions
            .get_mut(&handle.0)
            .ok_or(MediaError::InvalidHandle(handle.0))?;
        let (w, h) = session.size;
        let pts = session.position;
        if session.playing {
            session.position = (session.position + Duration::from_millis(16)).min(session.duration);
        }
        Ok(Some(FrameSurface {
            width: w,
            height: h,
            pts,
            rgba: vec![255u8; (w * h * 4) as usize],
        }))
    }

    fn close(&mut self, handle: VideoHandle) {
        self.sessions.remove(&handle.0);
    }
}

/// 平台音频输出设备描述符。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioDeviceInfo {
    id: String,
    name: String,
    is_default: bool,
}

impl AudioDeviceInfo {
    /// 构造音频输出设备描述符。
    #[must_use]
    pub fn new(id: impl Into<String>, name: impl Into<String>, is_default: bool) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            is_default,
        }
    }

    /// 稳定设备 ID。
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// 可读设备名。
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// 是否系统默认输出设备。
    #[must_use]
    pub const fn is_default(&self) -> bool {
        self.is_default
    }
}

/// 平台音频输出服务契约（设备枚举/切换、音量、静音、媒体键联动，见 §6.8.3）。
pub trait AudioOutputService: Send {
    /// 枚举可用音频输出设备。
    fn list_devices(&self) -> Vec<AudioDeviceInfo>;
    /// 切换当前输出设备。
    ///
    /// # Errors
    /// 目标设备不存在时返回 [`MediaError::DeviceUnavailable`]。
    fn select_device(&mut self, device_id: &str) -> Result<(), MediaError>;
    /// 设置主音量（`0.0..=1.0`）。
    fn set_volume(&mut self, volume: f32);
    /// 读取主音量。
    fn volume(&self) -> f32;
    /// 设置静音状态。
    fn set_muted(&mut self, muted: bool);
    /// 读取静音状态。
    fn is_muted(&self) -> bool;
}

/// 确定性无头音频输出服务实现。
#[derive(Debug, Clone)]
pub struct HeadlessAudioOutput {
    devices: Vec<AudioDeviceInfo>,
    active_device: String,
    volume: f32,
    muted: bool,
}

impl Default for HeadlessAudioOutput {
    fn default() -> Self {
        Self {
            devices: vec![
                AudioDeviceInfo {
                    id: String::from("default-speaker"),
                    name: String::from("System Speakers"),
                    is_default: true,
                },
                AudioDeviceInfo {
                    id: String::from("headphones"),
                    name: String::from("Studio Headphones"),
                    is_default: false,
                },
            ],
            active_device: String::from("default-speaker"),
            volume: 0.8,
            muted: false,
        }
    }
}

impl HeadlessAudioOutput {
    /// 当前选中输出设备 ID。
    #[must_use]
    pub fn active_device(&self) -> &str {
        &self.active_device
    }
}

impl AudioOutputService for HeadlessAudioOutput {
    fn list_devices(&self) -> Vec<AudioDeviceInfo> {
        self.devices.clone()
    }

    fn select_device(&mut self, device_id: &str) -> Result<(), MediaError> {
        if self.devices.iter().any(|d| d.id == device_id) {
            self.active_device = device_id.to_owned();
            Ok(())
        } else {
            Err(MediaError::DeviceUnavailable(device_id.to_owned()))
        }
    }

    fn set_volume(&mut self, volume: f32) {
        if volume.is_finite() {
            self.volume = volume.clamp(0.0, 1.0);
        }
    }

    fn volume(&self) -> f32 {
        self.volume
    }

    fn set_muted(&mut self, muted: bool) {
        self.muted = muted;
    }

    fn is_muted(&self) -> bool {
        self.muted
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn video_and_audio_services_enforce_security_and_playback_contracts() -> Result<(), MediaError>
    {
        let mut video = HeadlessVideoService::default();
        assert!(matches!(
            video.open(MediaSource::HttpsUrl(String::from(
                "http://insecure.example/v.mp4"
            ))),
            Err(MediaError::DisallowedSource(_))
        ));
        let handle = video.open(MediaSource::HttpsUrl(String::from(
            "https://cdn.apex.dev/demo.mp4",
        )))?;
        video.play(handle)?;
        video.seek(handle, Duration::from_secs(10))?;
        let frame = video.frame(handle)?;
        assert_eq!(frame.map(|f| f.pts), Some(Duration::from_secs(10)));
        video.pause(handle)?;
        video.close(handle);
        assert!(video.play(handle).is_err());

        let mut audio = HeadlessAudioOutput::default();
        assert_eq!(audio.list_devices().len(), 2);
        audio.select_device("headphones")?;
        assert_eq!(audio.active_device(), "headphones");
        assert!(audio.select_device("missing").is_err());
        audio.set_volume(1.5);
        assert!((audio.volume() - 1.0).abs() < 1e-6);
        audio.set_muted(true);
        assert!(audio.is_muted());
        Ok(())
    }
}
