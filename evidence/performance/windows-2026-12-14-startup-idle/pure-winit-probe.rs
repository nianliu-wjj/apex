use std::time::Instant;
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::{Window, WindowId};

struct Probe { start: Instant, window: Option<Window> }

impl ApplicationHandler for Probe {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        let t = Instant::now();
        let w = el.create_window(Window::default_attributes().with_title("probe")).ok();
        eprintln!("create_window_ms={}", t.elapsed().as_millis());
        eprintln!("total_ms={}", self.start.elapsed().as_millis());
        self.window = w;
        el.exit();
    }
    fn window_event(&mut self, _: &ActiveEventLoop, _: WindowId, _: WindowEvent) {}
}

fn main() {
    let start = Instant::now();
    let el = EventLoop::with_user_event().build().unwrap();
    eprintln!("event_loop_build_ms={}", start.elapsed().as_millis());
    el.set_control_flow(ControlFlow::Wait);
    let mut p = Probe { start, window: None };
    el.run_app(&mut p).unwrap();
}
