//! Outputs with no connector behind them, managed by the config
//! (`COMPOSITOR.output.create` / `resize` / `remove`) or the control socket.
//!
//! Once made, a headless output is an ordinary output: it has wl_output and
//! xdg-output globals, layer surfaces and windows can go on it, it is in the
//! config's output list and the display configuration places it, the pointer
//! crosses onto it, and screen capture records it. Nothing scans it out. The
//! TTY backend runs it in the same render loop as its real outputs (see
//! `backend::tty::headless`); a nested session has no headless outputs.

use smithay::{
    desktop::layer_map_for_output,
    output::{Mode, Output, PhysicalProperties, Scale, Subpixel},
};
use tracing::{info, warn};

use crate::state::ShojiWM;

/// Refresh rate of a headless output, in mHz.
const REFRESH: i32 = 60_000;
/// Largest width or height of a headless output, in pixels.
const MAX_SIZE: i32 = 16_384;
const MIN_REFRESH: i32 = 1_000;
const MAX_REFRESH: i32 = 1_000_000;

/// A headless output change requested by the config runtime.
#[derive(Debug, Clone, PartialEq)]
pub enum RuntimeHeadlessOutputRequest {
    Create {
        name: String,
        width: i32,
        height: i32,
        scale: Option<f64>,
        refresh: Option<i32>,
    },
    Remove {
        name: String,
    },
    Resize {
        name: String,
        width: i32,
        height: i32,
        refresh: Option<i32>,
    },
}

impl ShojiWM {
    pub fn apply_runtime_headless_output_request(&mut self, request: RuntimeHeadlessOutputRequest) {
        let result = match &request {
            RuntimeHeadlessOutputRequest::Create {
                name,
                width,
                height,
                scale,
                refresh,
            } => self
                .create_headless_output_with_refresh(
                    name,
                    *width,
                    *height,
                    refresh.unwrap_or(REFRESH),
                    *scale,
                )
                .map(|_| ()),
            RuntimeHeadlessOutputRequest::Remove { name } => self.remove_headless_output(name),
            RuntimeHeadlessOutputRequest::Resize {
                name,
                width,
                height,
                refresh,
            } => self.resize_headless_output_mode(name, *width, *height, *refresh),
        };
        if let Err(error) = result {
            warn!(?request, %error, "headless output request failed");
        }
    }

    /// Whether `name` is a headless output, and where it ranks among them:
    /// they are placed after the connected outputs, in the order made.
    pub fn headless_output_index(&self, name: &str) -> Option<usize> {
        self.headless_outputs
            .iter()
            .position(|output| output.name() == name)
    }

    pub fn create_headless_output(
        &mut self,
        name: &str,
        width: i32,
        height: i32,
        scale: Option<f64>,
    ) -> Result<(), String> {
        self.create_headless_output_with_refresh(name, width, height, REFRESH, scale)
            .map(|_| ())
    }

    pub(crate) fn create_headless_output_with_refresh(
        &mut self,
        name: &str,
        width: i32,
        height: i32,
        refresh: i32,
        scale: Option<f64>,
    ) -> Result<Output, String> {
        if self.winit_backend.is_some() {
            return Err("a nested session has no headless outputs".into());
        }
        if name.is_empty() {
            return Err("a headless output needs a name".into());
        }
        check_mode(width, height, refresh)?;
        if let Some(scale) = scale
            && !(scale.is_finite() && scale > 0.0)
        {
            return Err(format!("{scale} is not an output scale"));
        }
        if self
            .runtime_connected_outputs()
            .iter()
            .any(|output| output.name() == name)
        {
            return Err(format!("an output named {name} exists already"));
        }

        let output = Output::new(
            name.to_string(),
            PhysicalProperties {
                size: (0, 0).into(),
                subpixel: Subpixel::Unknown,
                make: "ShojiWM".into(),
                model: "Headless".into(),
                serial_number: String::new(),
            },
        );
        let mode = Mode {
            size: (width, height).into(),
            refresh,
        };
        output.set_preferred(mode);
        output.change_current_state(
            Some(mode),
            None,
            scale.map(Scale::Fractional),
            Some((0, 0).into()),
        );
        self.seed_xwayland_refresh_override_from_output(&output, "headless-output-created");
        self.create_output_global(&output);
        self.space.map_output(&output, (0, 0));
        self.headless_outputs.push(output.clone());
        if let Err(error) = crate::backend::tty::attach_headless_output(self, &output) {
            self.headless_outputs.pop();
            crate::backend::tty::forget_output(self, &output);
            return Err(error.to_string());
        }
        info!(
            output = name,
            width,
            height,
            refresh,
            ?scale,
            "created headless output"
        );
        self.apply_runtime_display_configuration();
        self.notify_runtime_outputs_changed();
        self.schedule_redraw();
        Ok(output)
    }

    pub fn remove_headless_output(&mut self, name: &str) -> Result<(), String> {
        let Some(index) = self.headless_output_index(name) else {
            return Err(format!("{name} is not a headless output"));
        };
        self.remove_headless_output_at(index);
        Ok(())
    }

    pub(crate) fn remove_headless_output_instance(&mut self, output: &Output) {
        if let Some(index) = self
            .headless_outputs
            .iter()
            .position(|entry| entry == output)
        {
            self.remove_headless_output_at(index);
        }
    }

    fn remove_headless_output_at(&mut self, index: usize) {
        let output = self.headless_outputs.remove(index);
        crate::backend::tty::detach_headless_output(self, &output);
        crate::backend::tty::forget_output(self, &output);
        info!(output = output.name(), "removed headless output");
    }

    pub fn resize_headless_output(
        &mut self,
        name: &str,
        width: i32,
        height: i32,
    ) -> Result<(), String> {
        self.resize_headless_output_mode(name, width, height, None)
    }

    fn resize_headless_output_mode(
        &mut self,
        name: &str,
        width: i32,
        height: i32,
        refresh: Option<i32>,
    ) -> Result<(), String> {
        let Some(index) = self.headless_output_index(name) else {
            return Err(format!("{name} is not a headless output"));
        };
        let output = self.headless_outputs[index].clone();
        let previous = output.current_mode();
        let refresh = refresh.unwrap_or_else(|| previous.map_or(REFRESH, |mode| mode.refresh));
        check_mode(width, height, refresh)?;
        let mode = Mode {
            size: (width, height).into(),
            refresh,
        };
        if previous == Some(mode) {
            return Ok(());
        }
        output.set_preferred(mode);
        output.change_current_state(Some(mode), None, None, None);
        crate::backend::tty::update_headless_output_refresh(self, &output, refresh);
        if let Some(previous) = previous {
            output.delete_mode(previous);
        }
        info!(output = name, width, height, "resized headless output");
        self.apply_runtime_display_configuration();
        // Layer surfaces are only arranged on their own commits otherwise.
        layer_map_for_output(&output).arrange();
        self.notify_runtime_outputs_changed();
        self.schedule_redraw();
        Ok(())
    }
}

pub(crate) fn check_mode(width: i32, height: i32, refresh: i32) -> Result<(), String> {
    if !(1..=MAX_SIZE).contains(&width) || !(1..=MAX_SIZE).contains(&height) {
        return Err(format!(
            "a headless output is 1 to {MAX_SIZE} pixels wide and high, not {width}x{height}"
        ));
    }
    if !(MIN_REFRESH..=MAX_REFRESH).contains(&refresh) {
        return Err(format!(
            "refresh must be {MIN_REFRESH} to {MAX_REFRESH} mHz"
        ));
    }
    Ok(())
}
