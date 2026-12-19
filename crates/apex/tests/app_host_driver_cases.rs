//! Embedded lifecycle and input before mounting, idle rendering, resize, and suspension.
use apex::app::{HostDriver, HostEvent, HostSurfaceKind};
use apex::components::Element;
use apex::core::{Color, PhysicalSize, Point};
use apex::reactive::Reactive;

#[test]
fn all_host_surface_kinds_handle_lifecycle_and_idle_ticks() -> Result<(), Box<dyn std::error::Error>>
{
    for kind in [
        HostSurfaceKind::WebCanvas,
        HostSurfaceKind::IosMetal,
        HostSurfaceKind::AndroidSurface,
        HostSurfaceKind::EmbeddedSoftware,
    ] {
        let mut host = HostDriver::new(
            kind,
            PhysicalSize::new(20, 20),
            1.0,
            Color::rgb(1, 2, 3),
            Reactive::default(),
            || Element::column([]),
        );
        assert_eq!(host.surface_kind(), kind);
        host.push_event(HostEvent::Tap(Point::new(1.0, 1.0)))?;
        host.push_event(HostEvent::Scroll {
            origin: Point::new(1.0, 1.0),
            dy: 1.0,
        })?;
        assert!(host.tick()?.rendered());
        assert!(!host.tick()?.rendered());
        host.push_event(HostEvent::Tap(Point::new(1.0, 1.0)))?;
        host.push_event(HostEvent::Scroll {
            origin: Point::new(1.0, 1.0),
            dy: 1.0,
        })?;
        host.push_event(HostEvent::Suspend)?;
        let paused = host.tick()?;
        assert!(paused.is_suspended());
        assert!(!paused.rendered());
        host.push_event(HostEvent::Resize {
            size: PhysicalSize::new(10, 10),
            scale: 1.0,
        })?;
        host.push_event(HostEvent::Resume)?;
        let resumed = host.tick()?;
        assert!(!resumed.is_suspended());
        assert!(resumed.frame_count() >= 2);
        assert_eq!(host.pixels().len(), 100);
    }
    Ok(())
}
