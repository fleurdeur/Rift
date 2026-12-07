//! Minimal software display backed by the single `ANativeWindow` of the app.

use std::rc::Rc;

use i_slint_core::api::PhysicalSize as PhysicalWindowSize;
use i_slint_core::platform::WindowAdapter;
use i_slint_core::window::WindowProperties;
use slint::platform::software_renderer::{LineBufferProvider, SoftwareRenderer};
use slint::{PhysicalPosition, Window};

use super::anative::{AndroidWindow, BYTES_PER_PIXEL};

pub struct AndroidDisplay {
    window: AndroidWindow,
    renderer: SoftwareRenderer,
    line_buffer: std::cell::RefCell<Vec<slint::Rgb8Pixel>>,
}

impl AndroidDisplay {
    pub fn new(window: AndroidWindow) -> Rc<Self> {
        Rc::new(Self {
            window,
            renderer: SoftwareRenderer::new(),
            line_buffer: std::cell::RefCell::new(Vec::new()),
        })
    }

    /// The native window. Only the platform's event loop touches it, from the
    /// UI thread, so a shared accessor is enough.
    pub fn android_window(&self) -> &AndroidWindow {
        &self.window
    }

    pub fn request_redraw(&self) {
        if let Some(w) = self.window.window() {
            w.request_redraw();
        }
    }

    /// Paint the dirty region of the window into the native window buffer.
    pub fn render(&self) {
        let Some(size) = self.window.native_size() else { return };
        if size.width == 0 || size.height == 0 {
            return;
        }
        let mut pixels = self.line_buffer.borrow_mut();
        pixels.resize(size.width as usize, slint::Rgb8Pixel::default());
        let mut buffer = RenderBuffer {
            window: &self.window,
            pixels: &mut pixels,
        };
        self.renderer.render_by_line(&mut buffer);
    }
}

/// Writes rendered lines into the locked native buffer.
struct RenderBuffer<'a> {
    window: &'a AndroidWindow,
    pixels: &'a mut Vec<slint::Rgb8Pixel>,
}

impl<'a> LineBufferProvider for &mut RenderBuffer<'a> {
    type TargetPixel = slint::Rgb8Pixel;

    fn process_line(
        &mut self,
        line: usize,
        range: std::ops::Range<usize>,
        render_fn: impl FnOnce(&mut [Self::TargetPixel]),
    ) {
        let pixels = &mut *self.pixels;
        let _ = self.window.with_locked_buffer(|mut locked| {
            let stride = locked.stride();
            let Some(bytes) = locked.bytes() else { return };
            let start = line * stride + range.start * BYTES_PER_PIXEL;
            let len = range.len() * BYTES_PER_PIXEL;
            if start + len > bytes.len() {
                return;
            }
            let slice = &mut pixels[..range.len()];
            render_fn(slice);
            // RGBA_8888: Android always hands out at least four bytes per pixel.
            for (dst, px) in bytes[start..start + len]
                .chunks_exact_mut(BYTES_PER_PIXEL)
                .zip(slice.iter())
            {
                dst[0].write(px.r);
                dst[1].write(px.g);
                dst[2].write(px.b);
                dst[3].write(0xff);
            }
        });
    }
}

impl WindowAdapter for AndroidDisplay {
    fn window(&self) -> &Window {
        self.window.window().expect("the platform owns the window")
    }

    fn size(&self) -> PhysicalWindowSize {
        self.window.native_size().unwrap_or_default()
    }

    fn set_size(&self, _size: i_slint_core::api::WindowSize) {}

    fn request_redraw(&self) {
        self.request_redraw();
    }

    fn position(&self) -> Option<PhysicalPosition> {
        // Android windows are always full screen.
        Some(PhysicalPosition::default())
    }

    fn update_window_properties(&self, _properties: WindowProperties<'_>) {}

    fn renderer(&self) -> &dyn i_slint_core::renderer::Renderer {
        &self.renderer
    }
}
