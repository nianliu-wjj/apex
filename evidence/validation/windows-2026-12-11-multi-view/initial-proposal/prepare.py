from pathlib import Path
import hashlib
import json
import subprocess

ROOT = Path('D:/apex')
OUT = ROOT / 'target/reference/runtime-multi-view-proposed'
PATHS = [
    'crates/apex-platform/src/multi_window.rs',
    'crates/apex-platform/src/multi_window_tests.rs',
    'crates/apex-platform/src/lib.rs',
    'crates/apex-runtime/src/desktop.rs',
    'crates/apex-runtime/src/desktop_tests.rs',
    'crates/apex-runtime/src/view.rs',
    'crates/apex-runtime/src/lib.rs',
    'crates/apex-runtime/src/presenter.rs',
]

def digest(data):
    return hashlib.sha256(data).hexdigest()

def replace(text, before, after):
    assert text.count(before) == 1, (before[:100], text.count(before))
    return text.replace(before, after, 1)

def write(path, text):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(text.encode())

sources = {}
for name in PATHS:
    data = (ROOT / name).read_bytes()
    base = OUT / 'base' / name
    if base.exists():
        assert base.read_bytes() == data, f'Production changed since capture: {name}'
    else:
        base.parent.mkdir(parents=True, exist_ok=True)
        base.write_bytes(data)
    sources[name] = data.decode().replace('\r\n', '\n')

name = PATHS[0]
s = sources[name]
s = replace(s, '    next_id: Arc<AtomicU64>,\n', '    next_id: Arc<AtomicU64>,\n    accessibility: bool,\n')
s = replace(s, '            next_id: Arc::new(AtomicU64::new(start_id.max(1))),\n', '            next_id: Arc::new(AtomicU64::new(start_id.max(1))),\n            accessibility: false,\n')
s = replace(s, '    /// Requests opening a new native window with an automatically allocated logical ID.\n', '''    /// Enables the accessibility bridge for windows subsequently opened through this handle.
    /// Existing windows and other clones retain their configuration.
    #[must_use]
    pub fn with_accessibility(mut self) -> Self {
        self.accessibility = true;
        self
    }

    /// Requests opening a new native window with an automatically allocated logical ID.
''')
s = replace(s, '        self.dispatcher\n            .send_window_command(WindowCommand::Open { id, options })\n', '''        let options = if self.accessibility {
            options.with_accessibility()
        } else {
            options
        };
        self.dispatcher
            .send_window_command(WindowCommand::Open { id, options })
''')
s = s.replace('F: FnMut(u64, MultiWindowControl) -> A', 'F: FnMut(u64, &WindowOptions, MultiWindowControl) -> A')
s = replace(s, '(self.factory)(logical_id, self.control.clone())', '(self.factory)(logical_id, &options, self.control.clone())')
s = replace(s, '''    factory: impl FnMut(u64, MultiWindowControl) -> A,
) -> Result<(), DesktopError<A::Error>> {
    let event_loop = EventLoop::with_user_event().build()?;''', '''    mut factory: impl FnMut(u64, MultiWindowControl) -> A,
) -> Result<(), DesktopError<A::Error>> {
    run_multi_dynamic_with_options(initial, move |id, _options, control| factory(id, control))
}

/// Runs dynamic windows while forwarding each window's effective configuration to its factory.
/// The factory runs once after native creation for each newly opened logical ID. Duplicate live
/// IDs are ignored. An empty initial list returns immediately without creating an event loop.
///
/// # Errors
/// Returns platform errors or the first application callback error. Remaining slots are dropped
/// before returning an error, including failures while initializing a dynamically opened window.
pub fn run_multi_dynamic_with_options<A: DesktopApp>(
    initial: Vec<(u64, WindowOptions)>,
    factory: impl FnMut(u64, &WindowOptions, MultiWindowControl) -> A,
) -> Result<(), DesktopError<A::Error>> {
    if initial.is_empty() {
        return Ok(());
    }
    let event_loop = EventLoop::with_user_event().build()?;''')
s = replace(s, 'max_initial + 1', 'max_initial.saturating_add(1)')
sources[name] = s

name = PATHS[1]
s = replace(sources[name], 'factory: |_, _| App::default(),', 'factory: |_, _: &WindowOptions, _| App::default(),')
anchor = '    // Drop the remaining owned test slot without closing the shared event loop.\n'
s = replace(s, anchor, '''    // Exercise the actual native factory, not the pure tracker. Keep one existing slot alive
    // so closing the newly created slot cannot exit the process's shared native test loop.
    let received = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let observed = std::rc::Rc::clone(&received);
    let mut factory_handler = MultiHandler {
        initial: Vec::new(),
        factory: move |id, options: &WindowOptions, control: MultiWindowControl| {
            observed.borrow_mut().push((id, options.title().to_owned(), options.vsync(), options.accessibility));
            assert!(!control.accessibility);
            assert!(control.with_accessibility().accessibility);
            App::default()
        },
        dispatcher: dispatcher.clone(),
        control: MultiWindowControl::new(dispatcher.clone(), 3),
        slots: std::mem::take(&mut handler.slots),
        logical_map: std::mem::take(&mut handler.logical_map),
        error: None,
    };
    factory_handler.open_slot(event_loop, 3, WindowOptions::new("Factory options", 40, 40).with_vsync(false).with_accessibility());
    factory_handler.open_slot(event_loop, 3, WindowOptions::new("Ignored duplicate", 40, 40));
    assert_eq!(&*received.borrow(), &[(3, "Factory options".to_owned(), false, true)]);
    assert!(factory_handler.error.is_none());
    let new_id = factory_handler.logical_map[&3];
    assert!(factory_handler.slots[&new_id].accessibility.is_some());
    factory_handler.close_slot(event_loop, new_id);
    assert_eq!(factory_handler.slots.len(), 1);
    assert!(!event_loop.exiting());
    // Drop the remaining owned test slot without closing the shared event loop.
''')
sources[name] = s

name = PATHS[2]
sources[name] = replace(sources[name], 'pub use multi_window::{MultiWindowControl, WindowCommand, WindowSlotTracker, run_multi_dynamic};', '''pub use multi_window::{
    MultiWindowControl, WindowCommand, WindowSlotTracker, run_multi_dynamic,
    run_multi_dynamic_with_options,
};''')

name = PATHS[3]
s = sources[name]
s = replace(s, 'use std::sync::{', 'use std::cell::Cell;\nuse std::rc::Rc;\nuse std::sync::{')
s = replace(s, 'use apex_platform::{DesktopApp, DesktopError, run_window};', 'use apex_platform::{DesktopApp, DesktopError, DispatchError, MultiWindowControl, run_window};')
s = replace(s, '    inside_frame: bool,\n}', '    inside_frame: bool,\n    window_scope: Option<(u64, &\'a MultiWindowControl)>,\n}')
s = replace(s, '    /// A weak handle for synchronizing a view after external state changes.\n', '''    /// Requests closure of this window. In a multi-window loop, other windows remain open.
    /// The dispatcher's existing global-close operation retains its original semantics.
    ///
    /// # Errors
    /// Returns an error when the event loop queue is full or closed.
    pub fn request_close(&self) -> Result<(), DispatchError> {
        if let Some((id, control)) = self.window_scope {
            control.close(id)
        } else {
            self.dispatcher.request_close()
        }
    }

    /// A weak handle for synchronizing a view after external state changes.
''')
start = s.index('    let mut app = App {', s.index('pub fn run_with('))
end = s.index('    run_window(options, &mut app)?;', start)
literal = s[start:end]
s = s[:start] + '    let mut app = App::new(backend, options.vsync(), background, callback);\n' + s[end:]
s = replace(s, 'struct App<F> {', 'pub(crate) struct App<F> {')
s = replace(s, '    stats: FrameStats,\n}', '''    stats: FrameStats,
    window_scope: Option<(u64, MultiWindowControl)>,
    stats_sink: Option<Rc<Cell<FrameStats>>>,
}''')
constructor = literal.replace('    let mut app = App {', '        Self {').replace('vsync: options.vsync(),', 'vsync,').replace('    };', '        }')
constructor = constructor.replace('        stats: FrameStats::default(),', '        stats: FrameStats::default(),\n        window_scope: None,\n        stats_sink: None,')
impl_anchor = 'impl<F: FnMut(&mut WindowContext<\'_>, AppEvent) -> Result<(), RenderError>> DesktopApp for App<F> {'
new_impl = '''impl<F> App<F> {
    pub(crate) fn new(backend: Backend, vsync: bool, background: Color, callback: F) -> Self {
CONSTRUCTOR    }

    pub(crate) fn with_window_scope(
        mut self,
        id: u64,
        control: MultiWindowControl,
        stats_sink: Rc<Cell<FrameStats>>,
    ) -> Self {
        self.window_scope = Some((id, control));
        self.stats_sink = Some(stats_sink);
        self
    }
}

impl<F> Drop for App<F> {
    fn drop(&mut self) {
        if let Some(sink) = &self.stats_sink {
            let mut stats = self.stats;
            stats.set_view_sync(sink.get().view_sync());
            sink.set(stats);
        }
        // Invalidate weak wake handles before the view/observer callback's captures are dropped.
        self.frame_requests = None;
    }
}

'''.replace('CONSTRUCTOR', constructor)
s = replace(s, impl_anchor, new_impl + impl_anchor)
assert s.count('            inside_frame: false,') == 2
s = s.replace('            inside_frame: false,', '            inside_frame: false,\n            window_scope: self.window_scope.as_ref().map(|(id, control)| (*id, control)),')
sources[name] = s

name = PATHS[4]
s = sources[name]
start = s.index('    let mut app = App {')
end = s.index('    assert_eq!(app.retry_redraw_at(), None);', start)
s = s[:start] + '''    let mut app = App::new(
        Backend::Software,
        true,
        Color::default(),
        |_: &mut WindowContext<'_>, _: AppEvent| Ok(()),
    );
    app.animation_at = Some(now);
''' + s[end:]
s += '''
#[test]
fn dropping_window_preserves_full_final_stats_and_last_view_sync() {
    let sink = Rc::new(Cell::new(FrameStats::default()));
    let timing = crate::ViewSyncTiming {
        build: Duration::from_nanos(11),
        reconcile: Duration::from_nanos(12),
        layout: Duration::from_nanos(13),
        paint: Duration::from_nanos(14),
    };
    let mut reported = FrameStats::default();
    reported.set_view_sync(timing);
    sink.set(reported);
    let mut app = App::new(Backend::Software, false, Color::default(), ());
    app.stats.record(None, Duration::from_nanos(101), Duration::from_nanos(100));
    app.stats.record(None, Duration::from_nanos(201), Duration::from_nanos(200));
    app.stats.set_render_stages(Duration::from_nanos(21), Duration::from_nanos(22), Duration::from_nanos(23));
    let mut expected = app.stats;
    expected.set_view_sync(timing);
    app.stats_sink = Some(Rc::clone(&sink));
    drop(app);
    assert_eq!(sink.get(), expected);
    assert_eq!(sink.get().frames(), 2);
}
'''
sources[name] = s

name = PATHS[5]
s = sources[name]
s = replace(s, 'use std::cell::RefCell;', 'use std::cell::{Cell, RefCell};')
s = replace(s, 'use apex_platform::DesktopError;', 'use apex_platform::{DesktopError, MultiWindowControl, run_multi_dynamic_with_options};')
s = replace(s, 'use crate::desktop::run_with;', 'use crate::desktop::{App, run_with};')
s = replace(s, '    Window, WindowOptions,', '    Window, WindowContext, WindowOptions,')
s = replace(s, '    /// Requests that the native window close after a successful presentation.\n', '''    /// Requests closure of this window after presentation or a requested/scheduled frame.
    /// The frame check also closes an unchanged view when its renderer returns idle.
''')
start = s.index('    let mut input = NativeInput::new', s.index('pub fn run_view_with_observer'))
body_end = s.index('\n#[cfg(test)]', start)
old_body = s[start:body_end]
callback_start = old_body.index('        |window, event| {')
callback_end = old_body.rindex('        },\n    )?;')
callback = old_body[callback_start:callback_end + len('        }')]
callback = callback.replace('        |window, event| {', '    let callback = move |window: &mut WindowContext<\'_>, event: AppEvent| {', 1)
callback = replace(callback, '            let now = Instant::now();', '            let now = Instant::now();\n            let requested_frame = matches!(&event, AppEvent::Frame(_));')
callback = replace(callback, '                    last_sync = std::mem::take(&mut host.pending_sync);\n                    stats.set_view_sync(last_sync);', '                    stats.set_view_sync(std::mem::take(&mut host.pending_sync));\n                    reported.set(stats);')
callback = replace(callback, '                        let _ = window.dispatcher().request_close();', '                        window.request_close()?;')
callback = replace(callback, '\n            if let Some(ui) = host.ui() {', '''
            if requested_frame && observer.should_close() {
                window.request_close()?;
                return Ok(());
            }
            if let Some(ui) = host.ui() {''')
callback += ';\n    (callback, captured)\n}\n'
new_body = '''    let (callback, captured) = view_callback(options.title().to_owned(), host, observer);
    let mut final_stats = run_with(options.with_accessibility(), backend, background, callback)?;
    final_stats.set_view_sync(captured.get().view_sync());
    Ok(final_stats)
}

/// Runs independent reactive views on a shared native desktop event loop. The factory receives each
/// logical ID and a control handle for opening or closing windows while that loop is running.
/// Dynamically opened views inherit the accessibility bridge through the provided control.
/// Each view owns its input, observer, reactive graph, scene and weak frame requester.
///
/// Returns full presentation counters and the last view synchronization timing for every created
/// window in factory order, including windows closed before the loop exits. Reusing a closed
/// logical ID appends a separate entry. An empty initial list returns an empty list immediately.
///
/// # Errors
/// Returns the first native, rendering, view or close-dispatch failure. All windows are dropped
/// before an error returns; successful per-window observer samples are still delivered beforehand.
pub fn run_views_with_observer<O: ViewObserver + 'static>(
    initial: Vec<(u64, WindowOptions)>,
    backend: Backend,
    background: Color,
    mut factory: impl FnMut(u64, MultiWindowControl) -> (ViewHost, O),
) -> Result<Vec<(u64, FrameStats)>, DesktopError<RenderError>> {
    let mut captures = Vec::new();
    run_multi_dynamic_with_options(
        initial.into_iter().map(|(id, options)| (id, options.with_accessibility())).collect(),
        |id, options, control| {
            let control = control.with_accessibility();
            let (host, observer) = factory(id, control.clone());
            let (callback, captured) = view_callback(options.title().to_owned(), host, observer);
            captures.push((id, Rc::clone(&captured)));
            App::new(backend, options.vsync(), background, callback)
                .with_window_scope(id, control, captured)
        },
    )?;
    Ok(captures.into_iter().map(|(id, stats)| (id, stats.get())).collect())
}

fn view_callback<O: ViewObserver + 'static>(
    title: String,
    mut host: ViewHost,
    mut observer: O,
) -> (
    impl FnMut(&mut WindowContext<'_>, AppEvent) -> Result<(), RenderError> + 'static,
    Rc<Cell<FrameStats>>,
) {
    let mut input = NativeInput::new(std::mem::take(&mut host.keymap));
    let mut projection = Accessibility::default();
    let mut accessible = false;
    let mut observer_deadline = None;
    let captured = Rc::new(Cell::new(FrameStats::default()));
    let reported = Rc::clone(&captured);
''' + callback
s = s[:start] + new_body + s[body_end:]
s = replace(s, '    mut host: ViewHost,\n    mut observer: O,\n) -> Result<FrameStats, DesktopError<RenderError>>', '    host: ViewHost,\n    observer: O,\n) -> Result<FrameStats, DesktopError<RenderError>>')
s = replace(s, '    use super::{NoopObserver, ViewObserver, combine_deadlines};', '    use super::{NoopObserver, ViewHost, ViewObserver, combine_deadlines, run_views_with_observer};\n    use crate::{Backend, Color, WindowOptions};')
s = replace(s, '    #[test]\n    fn noop_observer_stays_idle()', '''    #[test]
    fn empty_multi_view_does_not_create_an_event_loop_or_call_the_factory() {
        let result = run_views_with_observer(Vec::<(u64, WindowOptions)>::new(), Backend::Software, Color::default(), |_, _| -> (ViewHost, NoopObserver) {
            panic!("empty initial windows must not call the factory")
        });
        assert!(result.is_ok_and(|stats| stats.is_empty()));
    }

    #[test]
    fn noop_observer_stays_idle()''')
sources[name] = s

name = PATHS[6]
s = replace(sources[name], 'escape_notification_text, run_multi_dynamic,', 'escape_notification_text, run_multi_dynamic, run_multi_dynamic_with_options,')
s = replace(s, 'pub use view::{ViewHost, ViewObserver, run_view, run_view_with_observer};', 'pub use view::{ViewHost, ViewObserver, run_view, run_view_with_observer, run_views_with_observer};')
sources[name] = s

name = PATHS[7]
sources[name] = replace(sources[name], 'pub enum RenderError {\n', '''pub enum RenderError {
    /// A request to close this window could not be posted to the native event loop.
    #[error("Could not dispatch the window close request.")]
    Dispatch(#[from] apex_platform::DispatchError),
''')

for name, text in sources.items():
    write(OUT / 'candidate' / name, text)
write(OUT / 'base-manifest.json', json.dumps({name: {'sha256': digest((ROOT / name).read_bytes()), 'bytes': len((ROOT / name).read_bytes())} for name in PATHS}, indent=2) + '\n')
print(json.dumps({'prepared': len(sources), 'production_modified': False, 'cargo': False}))
