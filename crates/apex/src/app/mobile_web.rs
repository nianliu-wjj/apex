//! Mobile (iOS `CADisplayLink` / Android `Choreographer`) and Web (WASM `requestAnimationFrame`
//! and Canvas2D/WebGPU RGBA8 buffer export) cross-platform host delivery bridges, SafeArea insets,
//! soft keyboard insets, and multi-touch pinch/pan gesture recognition.

use std::collections::BTreeMap;

use apex::components::{Element, UiError};
use apex::core::{Color, PhysicalSize, Point};
use apex::reactive::Reactive;
use apex::runtime::PlatformTouchPhase;
use apex_macros::{AllArgsConstructor, Getter, Setter};

use crate::app::host_driver::{HostDriver, HostEvent, HostSurfaceKind, HostTickResult};

/// System display safe-area insets in logical pixels (iOS Dynamic Island/notch/home indicator,
/// Android cutouts/navigation bars, or browser viewport insets).
#[derive(Debug, Default, Clone, Copy, PartialEq, Getter, Setter, AllArgsConstructor)]
pub struct SafeAreaInsets {
    top: f32,
    right: f32,
    bottom: f32,
    left: f32,
}

/// On-screen virtual soft keyboard visibility and height in logical pixels.
#[derive(Debug, Default, Clone, Copy, PartialEq, Getter, Setter, AllArgsConstructor)]
pub struct SoftKeyboardState {
    visible: bool,
    height_logical: f32,
}

/// Single mobile/touchscreen pointer contact delivered from UIKit / Android MotionEvent / DOM TouchEvent.
#[derive(Debug, Clone, Copy, PartialEq, Getter, Setter, AllArgsConstructor)]
pub struct TouchContact {
    id: u64,
    phase: PlatformTouchPhase,
    position: Point,
}

/// Recognized high-level multi-touch gesture synthesized from raw [`TouchContact`] streams.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MobileGesture {
    /// Primary tap at logical coordinates.
    Tap(Point),
    /// Single-finger pan displacement.
    Pan {
        /// Incremental logical displacement `(dx, dy)`.
        delta: Point,
    },
    /// Two-finger pinch zoom relative to initial contact separation.
    Pinch {
        /// Multiplicative scale factor (`> 1.0` zoom in, `< 1.0` zoom out).
        scale: f32,
        /// Logical midpoint between the two active fingers.
        center: Point,
    },
}

/// Pure-Rust multi-touch recognizer converting UIKit/Android/DOM contact streams into taps, pans, and pinches.
#[derive(Debug, Default, Clone)]
pub struct TouchGestureRecognizer {
    active: BTreeMap<u64, Point>,
    initial_pinch_distance: Option<f64>,
}

impl TouchGestureRecognizer {
    /// Feeds one [`TouchContact`] update and emits a recognized [`MobileGesture`] when applicable.
    pub fn on_touch(&mut self, contact: TouchContact) -> Option<MobileGesture> {
        let id = *contact.id();
        let pos = *contact.position();
        match *contact.phase() {
            PlatformTouchPhase::Started => {
                self.active.insert(id, pos);
                if self.active.len() == 2 {
                    self.initial_pinch_distance = self.two_finger_distance();
                }
                None
            }
            PlatformTouchPhase::Moved => {
                let prev = self.active.insert(id, pos);
                if self.active.len() == 2 {
                    let dist = self.two_finger_distance()?;
                    let base = self.initial_pinch_distance.unwrap_or(dist).max(1.0);
                    let center = self.two_finger_center()?;
                    Some(MobileGesture::Pinch {
                        scale: (dist / base) as f32,
                        center,
                    })
                } else if self.active.len() == 1
                    && let Some(prev_pt) = prev
                {
                    let dx = *pos.x() - *prev_pt.x();
                    let dy = *pos.y() - *prev_pt.y();
                    if dx.abs() > 0.5 || dy.abs() > 0.5 {
                        Some(MobileGesture::Pan {
                            delta: Point::new(dx, dy),
                        })
                    } else {
                        None
                    }
                } else {
                    None
                }
            }
            PlatformTouchPhase::Ended => {
                let was_single = self.active.len() == 1;
                self.active.remove(&id);
                if self.active.len() < 2 {
                    self.initial_pinch_distance = None;
                }
                if was_single {
                    Some(MobileGesture::Tap(pos))
                } else {
                    None
                }
            }
            PlatformTouchPhase::Cancelled => {
                self.active.remove(&id);
                if self.active.len() < 2 {
                    self.initial_pinch_distance = None;
                }
                None
            }
        }
    }

    fn two_finger_distance(&self) -> Option<f64> {
        let mut iter = self.active.values();
        let a = iter.next()?;
        let b = iter.next()?;
        Some((*b.x() - *a.x()).hypot(*b.y() - *a.y()))
    }

    fn two_finger_center(&self) -> Option<Point> {
        let mut iter = self.active.values();
        let a = iter.next()?;
        let b = iter.next()?;
        Some(Point::new((*a.x() + *b.x()) * 0.5, (*a.y() + *b.y()) * 0.5))
    }
}

/// WebAssembly / browser delivery bridge driven by `window.requestAnimationFrame`
/// and exporting RGBA8 pixel buffers directly compatible with HTML5 Canvas2D `ImageData` / WebGPU.
pub struct WebCanvasBridge {
    driver: HostDriver,
    safe_area: SafeAreaInsets,
    keyboard: SoftKeyboardState,
    last_raf_ms: f64,
}

impl WebCanvasBridge {
    /// Creates a browser Canvas2D/WebGPU bridge driving a reactive Apex view.
    #[must_use]
    pub fn new(
        size: PhysicalSize,
        device_pixel_ratio: f64,
        background: Color,
        graph: Reactive,
        build: impl Fn() -> Element + 'static,
    ) -> Self {
        Self {
            driver: HostDriver::new(
                HostSurfaceKind::WebCanvas,
                size,
                device_pixel_ratio,
                background,
                graph,
                build,
            ),
            safe_area: SafeAreaInsets::default(),
            keyboard: SoftKeyboardState::default(),
            last_raf_ms: 0.0,
        }
    }

    /// Invoked from browser `requestAnimationFrame(timestamp_ms)`.
    ///
    /// # Errors
    /// Propagates [`UiError`] on view synchronization failure.
    pub fn on_animation_frame(&mut self, timestamp_ms: f64) -> Result<HostTickResult, UiError> {
        self.last_raf_ms = timestamp_ms;
        #[cfg(feature = "logging")]
        apex::log::trace!(
            target: "apex::app::web",
            timestamp_ms = timestamp_ms,
            "processing web rAF tick"
        );
        self.driver.tick()
    }

    /// Forwards a normalized host event (resize, pointer tap, scroll, suspend/resume).
    ///
    /// # Errors
    /// Propagates [`UiError`] on routing failure.
    pub fn push_event(&mut self, event: HostEvent) -> Result<(), UiError> {
        self.driver.push_event(event)
    }

    /// Converts the backing `0x00RRGGBB` framebuffer into straight RGBA8 bytes suitable for
    /// browser `CanvasRenderingContext2D::putImageData` or WebGPU `queue.writeTexture`.
    #[must_use]
    pub fn export_rgba8_bytes(&self) -> Vec<u8> {
        let pixels = self.driver.pixels();
        let mut out = Vec::with_capacity(pixels.len() * 4);
        for &px in pixels {
            out.push(((px >> 16) & 0xFF) as u8);
            out.push(((px >> 8) & 0xFF) as u8);
            out.push((px & 0xFF) as u8);
            out.push(255);
        }
        out
    }

    /// Updates browser safe-area insets.
    pub fn set_safe_area(&mut self, insets: SafeAreaInsets) {
        self.safe_area = insets;
    }

    /// Current safe-area insets.
    #[must_use]
    pub const fn safe_area(&self) -> SafeAreaInsets {
        self.safe_area
    }

    /// Updates virtual keyboard state (VisualViewport API).
    pub fn set_keyboard(&mut self, state: SoftKeyboardState) {
        self.keyboard = state;
    }

    /// Current virtual keyboard state.
    #[must_use]
    pub const fn keyboard(&self) -> SoftKeyboardState {
        self.keyboard
    }
}

/// iOS UIKit / `CADisplayLink` + `CAMetalLayer` host delivery bridge.
pub struct IosHostBridge {
    driver: HostDriver,
    safe_area: SafeAreaInsets,
    keyboard: SoftKeyboardState,
    gestures: TouchGestureRecognizer,
    last_timestamp_secs: f64,
}

impl IosHostBridge {
    /// Creates an iOS `CADisplayLink` bridge wrapping a reactive Apex view.
    #[must_use]
    pub fn new(
        size: PhysicalSize,
        scale: f64,
        background: Color,
        graph: Reactive,
        build: impl Fn() -> Element + 'static,
    ) -> Self {
        Self {
            driver: HostDriver::new(
                HostSurfaceKind::IosMetal,
                size,
                scale,
                background,
                graph,
                build,
            ),
            safe_area: SafeAreaInsets::default(),
            keyboard: SoftKeyboardState::default(),
            gestures: TouchGestureRecognizer::default(),
            last_timestamp_secs: 0.0,
        }
    }

    /// Invoked on each iOS `CADisplayLink` vsync callback.
    ///
    /// # Errors
    /// Propagates [`UiError`] on view synchronization failure.
    pub fn on_display_link(&mut self, timestamp_secs: f64) -> Result<HostTickResult, UiError> {
        self.last_timestamp_secs = timestamp_secs;
        self.driver.tick()
    }

    /// Processes a UIKit touch contact, routing taps/pans into the host driver and returning gestures.
    ///
    /// # Errors
    /// Propagates [`UiError`] if input routing fails.
    pub fn on_touch(&mut self, contact: TouchContact) -> Result<Option<MobileGesture>, UiError> {
        let gesture = self.gestures.on_touch(contact);
        if let Some(MobileGesture::Tap(pt)) = gesture {
            self.driver.push_event(HostEvent::Tap(pt))?;
        }
        Ok(gesture)
    }

    /// Updates iOS `UIView.safeAreaInsets`.
    pub fn set_safe_area(&mut self, insets: SafeAreaInsets) {
        self.safe_area = insets;
    }

    /// Returns current iOS safe-area insets.
    #[must_use]
    pub const fn safe_area(&self) -> SafeAreaInsets {
        self.safe_area
    }

    /// Updates iOS software keyboard geometry.
    pub fn set_keyboard(&mut self, state: SoftKeyboardState) {
        self.keyboard = state;
    }

    /// Returns current iOS software keyboard geometry.
    #[must_use]
    pub const fn keyboard(&self) -> SoftKeyboardState {
        self.keyboard
    }
}

/// Android `Choreographer` + `ANativeWindow` / `MotionEvent` host delivery bridge.
pub struct AndroidHostBridge {
    driver: HostDriver,
    safe_area: SafeAreaInsets,
    keyboard: SoftKeyboardState,
    gestures: TouchGestureRecognizer,
    last_vsync_ns: u64,
}

impl AndroidHostBridge {
    /// Creates an Android `Choreographer` bridge wrapping a reactive Apex view.
    #[must_use]
    pub fn new(
        size: PhysicalSize,
        density: f64,
        background: Color,
        graph: Reactive,
        build: impl Fn() -> Element + 'static,
    ) -> Self {
        Self {
            driver: HostDriver::new(
                HostSurfaceKind::AndroidSurface,
                size,
                density,
                background,
                graph,
                build,
            ),
            safe_area: SafeAreaInsets::default(),
            keyboard: SoftKeyboardState::default(),
            gestures: TouchGestureRecognizer::default(),
            last_vsync_ns: 0,
        }
    }

    /// Invoked on each Android `Choreographer.FrameCallback.doFrame(frameTimeNanos)`.
    ///
    /// # Errors
    /// Propagates [`UiError`] on view synchronization failure.
    pub fn on_vsync_nanos(&mut self, frame_time_ns: u64) -> Result<HostTickResult, UiError> {
        self.last_vsync_ns = frame_time_ns;
        self.driver.tick()
    }

    /// Processes an Android `MotionEvent` contact update.
    ///
    /// # Errors
    /// Propagates [`UiError`] on input routing failure.
    pub fn on_motion_event(
        &mut self,
        contact: TouchContact,
    ) -> Result<Option<MobileGesture>, UiError> {
        let gesture = self.gestures.on_touch(contact);
        if let Some(MobileGesture::Tap(pt)) = gesture {
            self.driver.push_event(HostEvent::Tap(pt))?;
        }
        Ok(gesture)
    }

    /// Updates Android `WindowInsets` safe-area margins.
    pub fn set_safe_area(&mut self, insets: SafeAreaInsets) {
        self.safe_area = insets;
    }

    /// Returns current Android safe-area insets.
    #[must_use]
    pub const fn safe_area(&self) -> SafeAreaInsets {
        self.safe_area
    }

    /// Updates Android IME soft-keyboard state.
    pub fn set_keyboard(&mut self, state: SoftKeyboardState) {
        self.keyboard = state;
    }

    /// Returns current Android IME soft-keyboard state.
    #[must_use]
    pub const fn keyboard(&self) -> SoftKeyboardState {
        self.keyboard
    }
}
