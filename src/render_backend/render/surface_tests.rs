use super::*;
use apex_base::core::Rect;
use apex_base::scene::{Bitmap, BitmapFormat, Fill, ImageQuad, Node, PathPrim, Quad, Scene};
use std::cell::Cell;
use std::error::Error;
use std::process::{Command, Stdio};
use winit::application::ApplicationHandler;
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::platform::windows::EventLoopBuilderExtWindows;
use winit::window::Window;

type TestResult<T = ()> = Result<T, Box<dyn Error>>;
const CHILD_FLAG: &str = "APEX_HIDDEN_SURFACE_TEST_CHILD";
const TEST_NAME: &str = "surface::native_tests::hidden_surface_draws_resizes_tracks_damage_and_stops_submission_on_failure";

fn wait_for_gpu(surface: &GpuSurface) -> TestResult {
    surface.device.poll(wgpu::PollType::Wait {
        submission_index: None,
        timeout: Some(Duration::from_secs(3)),
    })?;
    Ok(())
}

fn draw_frame(
    surface: &mut GpuSurface,
    window: &Window,
    size: PhysicalSize,
    scale: f32,
    items: &[PaintItem],
    damage: Option<&DamageTracker>,
) -> TestResult<GpuFrame> {
    let before = Cell::new(0);
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        wait_for_gpu(surface)?;
        match surface.draw_with_damage(
            size,
            Color::rgb(20, 30, 40),
            scale,
            items,
            damage,
            || {
                before.set(before.get() + 1);
                window.pre_present_notify();
            },
        )? {
            GpuDraw::Presented(frame) => {
                assert_eq!(before.get(), 1);
                return Ok(frame);
            }
            GpuDraw::Retry if Instant::now() < deadline => {
                assert_eq!(before.get(), 0);
                std::thread::sleep(Duration::from_millis(10));
            }
            other => return Err(format!("drawable surface did not present: {other:?}").into()),
        }
    }
}

fn exercise_surface(window: Arc<Window>, transparent_window: Arc<Window>) -> TestResult {
    let size = PhysicalSize::new(96, 64);
    let background = Color::rgb(20, 30, 40);
    let mut surface = pollster::block_on(GpuSurface::new(Arc::clone(&window)))?;
    assert!(surface.config.format.is_srgb());
    assert_eq!(surface.config.present_mode, PresentMode::Fifo);
    assert_eq!(surface.recovery_state(), GpuRecoveryState::Active);
    assert_eq!(surface.configured_size, None);
    assert_eq!(*surface.texture_residency_stats().resident_count(), 0);
    assert_eq!(
        *surface.texture_residency_stats().budget_bytes(),
        crate::render::DEFAULT_TEXTURE_BUDGET_BYTES
    );
    assert_eq!(surface.last_gpu_time_ms(), 0.0);
    assert_eq!(surface.last_pass_gpu_ms(), 0.0);
    assert_eq!(
        surface.pass_timing_supported(),
        surface.pass_timestamp.is_some()
    );
    let callbacks = Cell::new(0);
    for scale in [0.0, -1.0, f32::NAN, f32::INFINITY, f32::MIN_POSITIVE] {
        assert!(matches!(
            surface.draw(size, background, scale, &[], || callbacks
                .set(callbacks.get() + 1)),
            Err(GpuError::Scale(_))
        ));
    }
    for extent in [PhysicalSize::new(0, 64), PhysicalSize::new(96, 0)] {
        assert_eq!(
            surface.draw(extent, background, 1.0, &[], || callbacks
                .set(callbacks.get() + 1))?,
            GpuDraw::Idle
        );
        assert!(!surface.clear(extent, background, || callbacks.set(callbacks.get() + 1))?);
    }
    let limit = surface.device.limits().max_texture_dimension_2d;
    for extent in [
        PhysicalSize::new(limit + 1, 64),
        PhysicalSize::new(96, limit + 1),
    ] {
        assert!(
            matches!(surface.draw(extent, background, 1.0, &[], || callbacks.set(callbacks.get() + 1)), Err(GpuError::Extent(actual, actual_limit)) if actual == extent && actual_limit == limit)
        );
    }
    assert_eq!(callbacks.get(), 0);
    assert_eq!(surface.configured_size, None);

    // Pending fences deterministically exercise backpressure without forcing GPU failure.
    let first = surface.frames.fence();
    assert_eq!(
        surface.draw(size, background, 1.0, &[], || callbacks
            .set(callbacks.get() + 1))?,
        GpuDraw::Retry
    );
    let second = surface.frames.fence();
    let third = surface.frames.fence();
    surface.configured_size = Some(size);
    assert_eq!(
        surface.draw(size, background, 1.0, &[], || callbacks
            .set(callbacks.get() + 1))?,
        GpuDraw::Retry
    );
    surface.configured_size = None;
    first();
    second();
    third();
    assert_eq!(callbacks.get(), 0);

    let frame = draw_frame(&mut surface, &window, size, 1.0, &[], None)?;
    assert_eq!(*frame.draw_calls(), 0);
    assert_eq!(*frame.instances(), 0);
    assert_eq!(surface.configured_size, Some(size));
    wait_for_gpu(&surface)?;
    assert!(surface.clear(size, background, || callbacks.set(callbacks.get() + 1))?);
    assert_eq!(callbacks.get(), 1);

    let mut scene = Scene::default();
    let rect = Rect::from_xywh(4.0, 4.0, 16.0, 12.0).ok_or("quad rectangle")?;
    let quad = scene.insert(
        None,
        Node::default().with_draw(Some(
            Quad::new(rect, Fill::Solid(Color::rgb(220, 30, 40).into())).into(),
        )),
    )?;
    let bitmap = Bitmap::new(
        PhysicalSize::new(2, 2),
        BitmapFormat::Rgba8Srgb,
        vec![255; 16],
    )?;
    scene.insert(
        None,
        Node::default().with_draw(Some(
            ImageQuad::new(
                bitmap,
                Rect::from_xywh(40.0, 6.0, 8.0, 8.0).ok_or("image rectangle")?,
            )
            .into(),
        )),
    )?;
    let frame = draw_frame(&mut surface, &window, size, 1.0, &scene.paint_items(), None)?;
    assert!(*frame.draw_calls() > 0);
    assert_eq!(*frame.instances(), 2);
    assert!(*frame.instance_upload_bytes() > 0);
    assert!(*frame.texture_upload_bytes() > 0);
    assert_eq!(*surface.texture_residency_stats().resident_count(), 1);
    let cached = draw_frame(&mut surface, &window, size, 1.0, &scene.paint_items(), None)?;
    assert_eq!(*cached.texture_upload_bytes(), 0);
    assert!(*surface.texture_residency_stats().hits() > 0);

    if surface.config.usage.contains(wgpu::TextureUsages::COPY_DST) {
        for x in [5.0, 6.0] {
            scene.clear_damage();
            let moved = Rect::from_xywh(x, 4.0, 16.0, 12.0).ok_or("moved quad")?;
            scene.update(
                quad,
                Node::default().with_draw(Some(
                    Quad::new(moved, Fill::Solid(Color::rgb(220, 30, 40).into())).into(),
                )),
            )?;
            assert!(damage_region(size, 1.0, scene.damage()).is_some());
            let frame = draw_frame(
                &mut surface,
                &window,
                size,
                1.0,
                &scene.paint_items(),
                Some(scene.damage()),
            )?;
            assert!(*frame.draw_calls() > 0);
            assert!(surface.retained.is_some());
            assert!(surface.damaged_items.is_empty());
        }
    }
    let path = PathPrim::new(
        vec![[55.0, 10.0], [70.0, 10.0], [65.0, 25.0]],
        Color::rgb(20, 80, 210).into(),
    )
    .ok_or("path")?;
    scene.insert(None, Node::default().with_draw(Some(path.into())))?;
    let frame = draw_frame(
        &mut surface,
        &window,
        size,
        1.0,
        &scene.paint_items(),
        Some(scene.damage()),
    )?;
    assert!(*frame.draw_calls() >= 2);
    assert!(surface.paths.is_some());
    assert!(surface.retained.is_none());
    let resized = PhysicalSize::new(80, 60);
    draw_frame(
        &mut surface,
        &window,
        resized,
        2.0,
        &scene.paint_items(),
        None,
    )?;
    assert_eq!(surface.configured_size, Some(resized));
    for _ in 0..9 {
        draw_frame(
            &mut surface,
            &window,
            resized,
            2.0,
            &scene.paint_items(),
            None,
        )?;
    }
    wait_for_gpu(&surface)?;
    assert!(surface.last_gpu_time_ms().is_finite());
    assert!(surface.last_gpu_time_ms() >= 0.0);
    assert!(surface.last_pass_gpu_ms().is_finite());
    assert!(surface.last_pass_gpu_ms() >= 0.0);
    if let Some(timestamp) = &surface.pass_timestamp {
        assert!(!timestamp.pending.load(Ordering::Acquire));
    }
    surface.lost.store(true, Ordering::Release);
    assert!(matches!(
        surface.draw(resized, background, 1.0, &[], || callbacks
            .set(callbacks.get() + 1)),
        Err(GpuError::DeviceLost)
    ));
    assert_eq!(surface.recovery_state(), GpuRecoveryState::Lost);
    assert_eq!(callbacks.get(), 1);
    drop(surface);

    let options = SurfaceOptions::default()
        .with_alpha(SurfaceAlphaMode::Premultiplied)
        .with_vsync(false);
    let mut transparent = pollster::block_on(GpuSurface::new_with_options(
        Arc::clone(&transparent_window),
        options,
    ))?;
    assert_eq!(transparent.options, options);
    assert!(
        !transparent
            .config
            .usage
            .contains(wgpu::TextureUsages::COPY_DST)
    );
    let frame = draw_frame(
        &mut transparent,
        &transparent_window,
        size,
        1.0,
        &scene.paint_items(),
        Some(scene.damage()),
    )?;
    assert!(*frame.draw_calls() >= 2);
    assert!(transparent.retained.is_none());
    wait_for_gpu(&transparent)?;
    Ok(())
}

#[derive(Default)]
struct Driver {
    result: Option<TestResult>,
}

impl ApplicationHandler for Driver {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        let attributes = Window::default_attributes()
            .with_title("Apex hidden surface test")
            .with_visible(false)
            .with_inner_size(winit::dpi::PhysicalSize::new(96, 64));
        let transparent_attrs = Window::default_attributes()
            .with_title("Apex hidden transparent surface test")
            .with_visible(false)
            .with_transparent(true)
            .with_inner_size(winit::dpi::PhysicalSize::new(96, 64));
        self.result = Some(
            match (
                event_loop.create_window(attributes),
                event_loop.create_window(transparent_attrs),
            ) {
                (Ok(window), Ok(transparent_window)) => {
                    exercise_surface(Arc::new(window), Arc::new(transparent_window))
                }
                (Err(error), _) | (_, Err(error)) => Err(error.into()),
            },
        );
        event_loop.exit();
    }

    fn window_event(
        &mut self,
        _event_loop: &ActiveEventLoop,
        _id: winit::window::WindowId,
        _event: winit::event::WindowEvent,
    ) {
    }
}

#[test]
#[ignore = "requires a Windows desktop and DX12 adapter; creates only a hidden window"]
fn hidden_surface_draws_resizes_tracks_damage_and_stops_submission_on_failure() -> TestResult {
    if std::env::var_os(CHILD_FLAG).is_some() {
        let mut builder = EventLoop::builder();
        builder.with_any_thread(true);
        let event_loop = builder.build()?;
        let mut driver = Driver::default();
        event_loop.run_app(&mut driver)?;
        return driver.result.ok_or("native window was never resumed")?;
    }
    let mut child = Command::new(std::env::current_exe()?)
        .args([
            "--exact",
            TEST_NAME,
            "--ignored",
            "--nocapture",
            "--test-threads=1",
        ])
        .env(CHILD_FLAG, "1")
        .stdin(Stdio::null())
        .spawn()?;
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        if let Some(status) = child.try_wait()? {
            assert!(status.success(), "hidden surface child failed: {status}");
            return Ok(());
        }
        if Instant::now() >= deadline {
            child.kill()?;
            child.wait()?;
            return Err("hidden surface fixture exceeded 30 seconds".into());
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}
