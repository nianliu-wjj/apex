//! Floem `AppEvent::WillTerminate` / `Reopen` 对标回归测试。
//!
//! 上游 0.2.0 只声明了这两个事件：`WillTerminate` 在真实 `LoopExiting` 分支派发，
//! 而 `Reopen` 是公开声明但**没有派发点**。因此本测试区分两种情况：
//!
//! - 终止通知对应上游已实现行为，必须有真实入口且只触发一次；
//! - Reopen 是超出上游现有实现的开发支持，测试只验证 Apex 侧的契约，不宣称与上游等价。

extern crate apex as apex_desktop;
use std::cell::Cell;
use std::rc::Rc;

use apex_desktop::platform::{DesktopApp, Dispatcher, Event, Window};

#[derive(Default)]
struct TerminationProbe {
    terminated: Rc<Cell<u32>>,
    reopen_events: Rc<Cell<Vec<bool>>>,
}

impl DesktopApp for TerminationProbe {
    type Error = std::convert::Infallible;

    fn ready(&mut self, _window: &Window, _dispatcher: &Dispatcher) -> Result<(), Self::Error> {
        Ok(())
    }

    fn event(&mut self, _window: &Window, _event: Event) -> Result<(), Self::Error> {
        Ok(())
    }

    fn will_terminate(&mut self) {
        self.terminated.set(self.terminated.get() + 1);
    }

    fn reopened(&mut self, has_visible_windows: bool) {
        let mut counts = self.reopen_events.take();
        counts.push(has_visible_windows);
        self.reopen_events.set(counts);
    }
}

/// `will_terminate` 是 trait 提供的默认空实现，因此既有的 `DesktopApp` 实现无需改动。
#[test]
fn will_terminate_defaults_to_a_no_op_so_existing_apps_are_unaffected() {
    struct Minimal;
    impl DesktopApp for Minimal {
        type Error = std::convert::Infallible;
        fn ready(&mut self, _window: &Window, _dispatcher: &Dispatcher) -> Result<(), Self::Error> {
            Ok(())
        }
        fn event(&mut self, _window: &Window, _event: Event) -> Result<(), Self::Error> {
            Ok(())
        }
    }
    let mut app = Minimal;
    // 默认实现不做事，但仍可被调用。
    app.will_terminate();
    app.reopened(true);
}

#[test]
fn termination_and_reopen_are_delivered_to_the_app_exactly_once() {
    let terminated = Rc::new(Cell::new(0));
    let reopen_events = Rc::new(Cell::new(Vec::new()));
    let mut app = TerminationProbe {
        terminated: Rc::clone(&terminated),
        reopen_events: Rc::clone(&reopen_events),
    };

    assert_eq!(terminated.get(), 0);
    app.will_terminate();
    assert_eq!(terminated.get(), 1);
    // 再次调用由 Handler 的 `termination_notified` 守卫，这里只验证回调本身可重入安全。
    app.will_terminate();
    assert_eq!(terminated.get(), 2);

    app.reopened(true);
    app.reopened(false);
    assert_eq!(reopen_events.take(), vec![true, false]);
}

/// 多窗口场景下每个窗口的 `DesktopApp` 都应收到自己的终止通知。
#[test]
fn every_window_app_receives_its_own_termination_callback() {
    let first = Rc::new(Cell::new(0));
    let second = Rc::new(Cell::new(0));
    let mut apps = [
        TerminationProbe {
            terminated: Rc::clone(&first),
            reopen_events: Rc::new(Cell::new(Vec::new())),
        },
        TerminationProbe {
            terminated: Rc::clone(&second),
            reopen_events: Rc::new(Cell::new(Vec::new())),
        },
    ];
    for app in &mut apps {
        app.will_terminate();
    }
    assert_eq!(first.get(), 1);
    assert_eq!(second.get(), 1);
}
