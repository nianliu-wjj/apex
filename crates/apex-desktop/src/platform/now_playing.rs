//! 媒体传输契约：Now Playing 元数据与媒体键事件（MyGo `nowplaying.go` 对标）。
//!
//! 上游 MyGo 用 `NowPlaying` 把「当前播放的曲目」交给平台（macOS 的
//! `MPNowPlayingInfoCenter`、Windows 的 SMTC、Linux 的 MPRIS），平台再把
//! 播放/暂停/上一首/下一首等媒体键事件的回调送回应用。
//!
//! Apex 只定义**平台无关的契约**：元数据形状、播放状态机、事件类型与能力探测。
//! 真实后端由平台 crate 注入——与 [`crate::platform::NativeShell`] 的做法一致，
//! 不在核心 crate 里绑定 WinRT/MPRIS 依赖。

use crate::platform::CapabilitySupport;

/// 媒体播放状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PlaybackState {
    /// 没有可播放内容。
    Stopped,
    /// 正在播放。
    Playing,
    /// 已暂停但保留进度。
    Paused,
}

impl PlaybackState {
    /// 是否会推进播放进度（用于驱动 UI 的「动态内容」判定）。
    #[must_use]
    pub const fn advances(self) -> bool {
        matches!(self, Self::Playing)
    }
}

/// 一条 Now Playing 元数据。
///
/// 字段对应 SMTC 的 `MediaProperties`、MPRIS 的 `org.mpris.MediaPlayer2.Player`
/// 与 `MPNowPlayingInfoCenter` 的最小公共集：标题、作者、专辑、封面与时长。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackMetadata {
    title: String,
    artist: Option<String>,
    album: Option<String>,
    art_url: Option<String>,
    duration_ms: Option<u64>,
}

impl TrackMetadata {
    /// 用标题创建；空标题会被拒绝。
    ///
    /// # Errors
    /// `title` 为空白时返回 [`ServiceError::Failed`](crate::platform::ServiceError::Failed)。
    pub fn new(title: impl Into<String>) -> Result<Self, crate::platform::ServiceError> {
        let title = title.into();
        if title.trim().is_empty() {
            return Err(crate::platform::ServiceError::Failed {
                service: "now-playing",
                detail: "track title must not be blank".to_owned(),
            });
        }
        Ok(Self {
            title,
            artist: None,
            album: None,
            art_url: None,
            duration_ms: None,
        })
    }

    /// 设置作者。
    #[must_use]
    pub fn with_artist(mut self, artist: impl Into<String>) -> Self {
        self.artist = Some(artist.into());
        self
    }

    /// 设置专辑。
    #[must_use]
    pub fn with_album(mut self, album: impl Into<String>) -> Self {
        self.album = Some(album.into());
        self
    }

    /// 设置封面地址（`file://`、`https://` 或后端自定义 scheme）。
    #[must_use]
    pub fn with_art_url(mut self, url: impl Into<String>) -> Self {
        self.art_url = Some(url.into());
        self
    }

    /// 设置时长（毫秒）。零时长会被忽略。
    #[must_use]
    pub fn with_duration_ms(mut self, duration_ms: u64) -> Self {
        if duration_ms > 0 {
            self.duration_ms = Some(duration_ms);
        }
        self
    }

    /// 标题。
    #[must_use]
    pub fn title(&self) -> &str {
        &self.title
    }

    /// 作者。
    #[must_use]
    pub fn artist(&self) -> Option<&str> {
        self.artist.as_deref()
    }

    /// 专辑。
    #[must_use]
    pub fn album(&self) -> Option<&str> {
        self.album.as_deref()
    }

    /// 封面地址。
    #[must_use]
    pub fn art_url(&self) -> Option<&str> {
        self.art_url.as_deref()
    }

    /// 时长（毫秒）。
    #[must_use]
    pub const fn duration_ms(&self) -> Option<u64> {
        self.duration_ms
    }
}

/// 媒体键事件。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MediaControl {
    /// 播放/暂停切换。
    PlayPause,
    /// 停止。
    Stop,
    /// 下一首。
    Next,
    /// 上一首。
    Previous,
    /// 快进（按住时重复触发）。
    SeekForward,
    /// 快退（按住时重复触发）。
    SeekBackward,
    /// 跳转到进度（毫秒）。
    SeekTo(u64),
}

/// Now Playing 会话。
///
/// 应用在开始播放时 [`NowPlayingSession::update`]，在曲目变化时再次 `update`，
/// 在停止时 [`NowPlayingSession::clear`]。后端（若存在）据此更新系统媒体面板。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NowPlayingSession {
    metadata: Option<TrackMetadata>,
    state: PlaybackState,
    position_ms: u64,
    capability: CapabilitySupport,
    pending_controls: Vec<MediaControl>,
}

impl NowPlayingSession {
    /// 创建一个没有曲目的会话。
    ///
    /// `capability` 来自 [`PlatformCapabilities::now_playing`](crate::platform::PlatformCapabilities::now_playing)；
    /// 传 `Unsupported` 时会话仍然可用（供进程内 UI 消费事件），只是不会到达系统面板。
    #[must_use]
    pub const fn new(capability: CapabilitySupport) -> Self {
        Self {
            metadata: None,
            state: PlaybackState::Stopped,
            position_ms: 0,
            capability,
            pending_controls: Vec::new(),
        }
    }

    /// 后端能力。
    #[must_use]
    pub const fn capability(&self) -> CapabilitySupport {
        self.capability
    }

    /// 当前曲目。
    #[must_use]
    pub const fn metadata(&self) -> Option<&TrackMetadata> {
        self.metadata.as_ref()
    }

    /// 当前状态。
    #[must_use]
    pub const fn state(&self) -> PlaybackState {
        self.state
    }

    /// 当前进度（毫秒）。
    #[must_use]
    pub const fn position_ms(&self) -> u64 {
        self.position_ms
    }

    /// 更新曲目并把状态置为播放中。
    ///
    /// 进度归零；若新曲目自带时长，进度上限由后端负责夹取。
    pub fn update(&mut self, metadata: TrackMetadata) {
        self.metadata = Some(metadata);
        self.state = PlaybackState::Playing;
        self.position_ms = 0;
    }

    /// 设置播放状态。
    pub fn set_state(&mut self, state: PlaybackState) {
        // 没有曲目时不允许进入 Playing/Paused。
        self.state = if self.metadata.is_some() {
            state
        } else {
            PlaybackState::Stopped
        };
    }

    /// 设置进度；超过曲目时长时夹到时长上限。
    pub fn set_position_ms(&mut self, position_ms: u64) {
        self.position_ms = match self.metadata.as_ref().and_then(TrackMetadata::duration_ms) {
            Some(duration) => position_ms.min(duration),
            None => position_ms,
        };
    }

    /// 清空会话：移除曲目、归零进度、状态回到 Stopped。
    pub fn clear(&mut self) {
        self.metadata = None;
        self.state = PlaybackState::Stopped;
        self.position_ms = 0;
    }

    /// 后端收到媒体键时调用，把事件排入队列。
    pub fn push_control(&mut self, control: MediaControl) {
        self.pending_controls.push(control);
    }

    /// 取走全部待处理的媒体键事件。
    #[must_use]
    pub fn take_controls(&mut self) -> Vec<MediaControl> {
        std::mem::take(&mut self.pending_controls)
    }

    /// 是否有待处理事件。
    #[must_use]
    pub const fn has_pending_controls(&self) -> bool {
        !self.pending_controls.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track() -> TrackMetadata {
        // 测试里标题非空，构造必然成功。
        TrackMetadata::new("Song").unwrap_or_else(|_| unreachable!("non-blank title"))
    }

    #[test]
    fn blank_title_is_rejected() {
        assert!(TrackMetadata::new("   ").is_err());
        assert!(TrackMetadata::new("").is_err());
    }

    #[test]
    fn update_starts_playing_and_resets_position() {
        let mut session = NowPlayingSession::new(CapabilitySupport::Supported);
        let mut meta = track().with_duration_ms(120_000);
        meta = meta.with_artist("Artist");
        session.update(meta);
        assert_eq!(session.state(), PlaybackState::Playing);
        assert_eq!(session.position_ms(), 0);
        assert_eq!(
            session.metadata().and_then(TrackMetadata::artist),
            Some("Artist")
        );
    }

    #[test]
    fn state_cannot_play_without_metadata() {
        let mut session = NowPlayingSession::new(CapabilitySupport::Degraded);
        session.set_state(PlaybackState::Playing);
        assert_eq!(session.state(), PlaybackState::Stopped);
        session.update(track());
        session.set_state(PlaybackState::Paused);
        assert_eq!(session.state(), PlaybackState::Paused);
    }

    #[test]
    fn position_is_clamped_to_duration() {
        let mut session = NowPlayingSession::new(CapabilitySupport::Supported);
        session.update(track().with_duration_ms(5_000));
        session.set_position_ms(9_000);
        assert_eq!(session.position_ms(), 5_000);
        // 无时长时不做夹取。
        let mut endless = NowPlayingSession::new(CapabilitySupport::Supported);
        endless.update(track());
        endless.set_position_ms(u64::MAX);
        assert_eq!(endless.position_ms(), u64::MAX);
    }

    #[test]
    fn clear_resets_everything() {
        let mut session = NowPlayingSession::new(CapabilitySupport::Supported);
        session.update(track().with_duration_ms(1_000));
        session.set_position_ms(500);
        session.clear();
        assert_eq!(session.state(), PlaybackState::Stopped);
        assert!(session.metadata().is_none());
        assert_eq!(session.position_ms(), 0);
    }

    #[test]
    fn controls_queue_and_drain_in_order() {
        let mut session = NowPlayingSession::new(CapabilitySupport::Supported);
        assert!(!session.has_pending_controls());
        session.push_control(MediaControl::PlayPause);
        session.push_control(MediaControl::Next);
        session.push_control(MediaControl::SeekTo(1_500));
        assert!(session.has_pending_controls());
        assert_eq!(
            session.take_controls(),
            vec![
                MediaControl::PlayPause,
                MediaControl::Next,
                MediaControl::SeekTo(1_500)
            ]
        );
        assert!(!session.has_pending_controls());
    }

    #[test]
    fn zero_duration_is_ignored() {
        let meta = track().with_duration_ms(0);
        assert_eq!(meta.duration_ms(), None);
    }
}

#[cfg(test)]
mod capability_tests {
    use super::*;

    #[test]
    fn capability_probe_reports_now_playing_state() {
        // 本机是 Windows，默认未开 native-shell → Degraded；开了 → Supported。
        let caps = crate::platform::PlatformCapabilities::detect();
        let now_playing = caps.now_playing();
        if cfg!(all(
            feature = "native-shell",
            any(target_os = "macos", target_os = "windows")
        )) {
            assert_eq!(now_playing, CapabilitySupport::Supported);
        } else {
            assert_ne!(now_playing, CapabilitySupport::Supported);
        }
    }
}
