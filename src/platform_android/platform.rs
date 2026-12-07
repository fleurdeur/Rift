//! Slint platform implementation for the software-rendered Android backend.

use std::cell::OnceCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use android_activity::input::{Axis, InputEvent, MotionAction, Source};
use android_activity::{AndroidApp, InputStatus, MainEvent, PollEvent};
use i_slint_core::api::EventLoopError;
use i_slint_core::input::PointerEventButton;
use i_slint_core::platform::{EventLoopProxy, Platform, PlatformError, WindowEvent};
use i_slint_core::window::WindowAdapter;
use slint::LogicalPosition;

use super::anative::AndroidWindow;
use super::display::AndroidDisplay;

pub struct AndroidSoftwarePlatform {
    app: AndroidApp,
    display: Rc<AndroidDisplay>,
    context: OnceCell<i_slint_core::SlintContextWeak>,
}

/// Install the software platform and hand control to the app.
pub fn run(app: AndroidApp) -> Result<(), PlatformError> {
    let platform = AndroidSoftwarePlatform::new(app);
    slint::platform::set_platform(Box::new(platform))
        .map_err(|e| PlatformError::Other(format!("platform already installed: {e}")))?;
    crate::app::run().map_err(|e| PlatformError::Other(e.to_string()))
}

impl AndroidSoftwarePlatform {
    pub fn new(app: AndroidApp) -> Self {
        Self {
            app,
            display: AndroidDisplay::new(AndroidWindow::new()),
            context: OnceCell::new(),
        }
    }

    fn scale_factor(&self) -> f32 {
        self.app
            .config()
            .density()
            .map(|dpi| dpi as f32 / 160.0)
            .unwrap_or(1.0)
    }

    fn window_handle(&self) -> Option<&slint::Window> {
        // The display outlives every borrow taken during the event loop.
        self.display.android_window().window()
    }

    fn has_active_animations(&self) -> bool {
        self.window_handle()
            .map(|w| w.has_active_animations())
            .unwrap_or(false)
    }

    fn process_inputs(&self) {
        let Some(window) = self.window_handle() else { return };
        let scale = self.scale_factor();
        let size = self.display.size().to_logical(scale);
        let mut dispatch = |event: WindowEvent| {
            window.dispatch_event(event);
        };
        let Ok(mut iter) = self.app.input_events_iter() else { return };
        loop {
            let handled = iter.next(|event| {
                match event {
                    InputEvent::MotionEvent(motion) => {
                        let action = motion.action();
                        for pointer in motion.pointers() {
                            let x =
                                pointer.axis_value(Axis::X).clamp(0.0, size.width.max(0.0)) / scale;
                            let y =
                                pointer.axis_value(Axis::Y).clamp(0.0, size.height.max(0.0)) / scale;
                            let position = LogicalPosition::new(x, y);
                            match action {
                                MotionAction::Down => dispatch(WindowEvent::PointerPressed {
                                    position,
                                    button: PointerEventButton::Left,
                                }),
                                MotionAction::Up => dispatch(WindowEvent::PointerReleased {
                                    position,
                                    button: PointerEventButton::Left,
                                }),
                                MotionAction::Move | MotionAction::HoverMove => {
                                    dispatch(WindowEvent::PointerMoved { position })
                                }
                                MotionAction::Cancel => dispatch(WindowEvent::PointerExited),
                                _ => {}
                            }
                        }
                    }
                    InputEvent::KeyEvent(key) => {
                        // Hardware keyboards are rare on phones and the soft keyboard
                        // needs an IME bridge; touch is the only input the UI needs.
                        let _ = (key.action(), key.source());
                    }
                    _ => {}
                }
                InputStatus::Handled
            });
            if !handled {
                break;
            }
        }
        self.display.request_redraw();
    }

    fn install_window(&self) {
        if let Some(native) = self.app.native_window() {
            self.display
                .android_window()
                .set_native_window(native.ptr().as_ptr() as *mut std::os::raw::c_void);
        }
        let scale = self.scale_factor();
        if let Some(window) = self.window_handle() {
            if (scale - window.scale_factor()).abs() > f32::EPSILON {
                let _ = window.dispatch_event_with_result(
                    WindowEvent::ScaleFactorChanged { scale_factor: scale },
                );
            }
        }
    }
}

impl Platform for AndroidSoftwarePlatform {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, PlatformError> {
        Ok(self.display.clone() as Rc<dyn WindowAdapter>)
    }

    fn run_event_loop(&self) -> Result<(), PlatformError> {
        let ctx = self
            .context
            .get()
            .and_then(|ctx| ctx.upgrade())
            .ok_or_else(|| PlatformError::Other("Slint context unavailable".into()))?;
        loop {
            let start = Instant::now();
            ctx.update_timers_and_animations();
            let mut redraw = false;
            let mut quit = false;
            self.app.poll_events(Some(Duration::from_millis(4)), |event| match event {
                PollEvent::Main(MainEvent::InitWindow { .. }) => {
                    self.install_window();
                    redraw = true;
                }
                // `RedrawNeeded` fires before the surface is created on some
                // devices; re-hand the native window over so the first frames are
                // never drawn into a stale (or missing) surface.
                PollEvent::Main(MainEvent::RedrawNeeded { .. }) => {
                    self.install_window();
                    redraw = true;
                }
                PollEvent::Main(MainEvent::TerminateWindow { .. }) => {
                    self.display.android_window().release();
                }
                PollEvent::Main(MainEvent::InputAvailable) => self.process_inputs(),
                PollEvent::Main(MainEvent::Destroy) => quit = true,
                _ => {}
            });
            if quit {
                break;
            }
            let animating = self.has_active_animations();
            if redraw || animating {
                ctx.update_timers_and_animations();
                self.display.render();
            }
            // No vsync driver here: pace the loop at 60 fps while animating so
            // the UI stays smooth without spinning the CPU.
            if animating {
                std::thread::sleep(Duration::from_millis(16).saturating_sub(start.elapsed()));
            }
        }
        Ok(())
    }

    fn new_event_loop_proxy(&self) -> Option<Box<dyn EventLoopProxy>> {
        Some(Box::new(AndroidEventLoopProxy {
            waker: self.app.create_waker(),
        }))
    }

    fn duration_since_start(&self) -> Duration {
        Duration::from_secs(0)
    }
}

struct AndroidEventLoopProxy {
    waker: android_activity::AndroidAppWaker,
}

impl EventLoopProxy for AndroidEventLoopProxy {
    fn quit_event_loop(&self) -> Result<(), EventLoopError> {
        self.waker.wake();
        Ok(())
    }

    fn invoke_from_event_loop(&self, event: Box<dyn FnOnce() + Send>) -> Result<(), EventLoopError> {
        event();
        self.waker.wake();
        Ok(())
    }
}
