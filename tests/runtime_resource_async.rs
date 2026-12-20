//! `ViewHost::resource`：后台加载 → 通道回填 → 资源结算的端到端验证。

use std::sync::mpsc;
use std::time::{Duration, Instant};

use apex::components::Element;
use apex::reactive::{Reactive, ResourceState};
use apex::runtime::ViewHost;

/// 推进宿主的外部通道泵直到 `done` 为真或超时。
fn pump_until(
    host: &mut ViewHost,
    done: impl Fn() -> bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let deadline = Instant::now() + Duration::from_secs(5);
    while !done() {
        if Instant::now() > deadline {
            return Err("timed out waiting for the background result".into());
        }
        host.pump_external()?;
        std::thread::sleep(Duration::from_millis(2));
    }
    Ok(())
}

#[test]
fn background_load_settles_the_resource() -> Result<(), Box<dyn std::error::Error>> {
    let (sender, receiver) = mpsc::channel::<u32>();
    // 用通道模拟后台工作：先拿到 receiver，再在测试里发送结果。
    let mut host = ViewHost::new(Reactive::default(), || Element::row([]));
    let owner = apex::reactive::Owner::default();

    let resource = host.resource(&owner, move || {
        // 后台线程通过通道等待外部投递的值，避免依赖 sleep 时序。
        receiver
            .recv_timeout(Duration::from_secs(5))
            .map_err(|error| error.to_string())
    })?;
    assert!(resource.state().is_loading());

    sender.send(7).map_err(|error| error.to_string())?;
    pump_until(&mut host, || {
        matches!(resource.state(), ResourceState::Ready(_))
    })?;
    assert_eq!(resource.state().value(), Some(&7));
    Ok(())
}

#[test]
fn rejected_load_reports_failure() -> Result<(), Box<dyn std::error::Error>> {
    let mut host = ViewHost::new(Reactive::default(), || Element::row([]));
    let owner = apex::reactive::Owner::default();
    let resource = host.resource::<u32, _>(&owner, || Err("disk full".to_owned()))?;

    pump_until(&mut host, || {
        matches!(resource.state(), ResourceState::Failed(_))
    })?;
    assert_eq!(resource.state().error(), Some("disk full"));
    Ok(())
}

#[test]
fn reload_discards_a_stale_in_flight_result() -> Result<(), Box<dyn std::error::Error>> {
    let (sender, receiver) = mpsc::channel::<u32>();
    let mut host = ViewHost::new(Reactive::default(), || Element::row([]));
    let owner = apex::reactive::Owner::default();
    let resource = host.resource(&owner, move || {
        receiver
            .recv_timeout(Duration::from_secs(5))
            .map_err(|error| error.to_string())
    })?;

    // 让第一次请求过期。
    let first = resource.generation();
    let second = resource.reload();
    assert_ne!(first, second);

    // 后台线程仍在等；给它一个值。以旧代际结算应被拒绝。
    assert!(!resource.settle(first, 1));
    assert!(resource.state().is_loading());

    // 用当前代际结算才生效（真实宿主里由通道泵按当前代际完成）。
    assert!(resource.settle(second, 2));
    assert_eq!(resource.state().value(), Some(&2));
    let _ = sender;
    Ok(())
}
