//! Restore the desktop window within the current Windows monitor work area.
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use website_blocker::store::{atomic_write, read_limited};
use windows_sys::Win32::{
    Foundation::RECT,
    Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromRect},
    UI::WindowsAndMessaging::{SWP_NOACTIVATE, SWP_NOZORDER, SetWindowPos},
};
use winit::{
    dpi::{LogicalSize, PhysicalSize},
    platform::windows::MonitorHandleExtWindows as _,
    raw_window_handle::{HasWindowHandle, RawWindowHandle},
    window::Window,
};

pub const DEFAULT_CLIENT: LogicalSize<f64> = LogicalSize::new(740.0, 520.0);
pub const MIN_CLIENT: LogicalSize<f64> = LogicalSize::new(680.0, 460.0);

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub struct Bounds {
    x: i32,
    y: i32,
    width: u32,
    height: u32,
    scale: f64,
}

impl Bounds {
    fn valid(self) -> bool {
        (1..=16_384).contains(&self.width)
            && (1..=16_384).contains(&self.height)
            && (-1_000_000..=1_000_000).contains(&self.x)
            && (-1_000_000..=1_000_000).contains(&self.y)
            && (0.5..=8.0).contains(&self.scale)
    }

    fn from_window(window: &Window) -> Option<Self> {
        if window.is_visible() != Some(true)
            || window.is_minimized().unwrap_or(false)
            || window.is_maximized()
            || window.fullscreen().is_some()
        {
            return None;
        }
        let position = window.outer_position().ok()?;
        let size = window.outer_size();
        let bounds = Self {
            x: position.x,
            y: position.y,
            width: size.width,
            height: size.height,
            scale: window.scale_factor(),
        };
        bounds.valid().then_some(bounds)
    }

    fn rect(self) -> RECT {
        RECT {
            left: self.x,
            top: self.y,
            right: self.x + self.width as i32,
            bottom: self.y + self.height as i32,
        }
    }

    fn fit(self, work: RECT, scale: f64, decoration: PhysicalSize<u32>) -> Option<Self> {
        let available_width = work.right.checked_sub(work.left)? as u32;
        let available_height = work.bottom.checked_sub(work.top)? as u32;
        if available_width == 0 || available_height == 0 || !(0.5..=8.0).contains(&scale) {
            return None;
        }
        let minimum = MIN_CLIENT.to_physical::<u32>(scale);
        let width = ((f64::from(self.width) / self.scale * scale).round() as u32).clamp(
            (minimum.width + decoration.width).min(available_width),
            available_width,
        );
        let height = ((f64::from(self.height) / self.scale * scale).round() as u32).clamp(
            (minimum.height + decoration.height).min(available_height),
            available_height,
        );
        Some(Self {
            x: self.x.clamp(work.left, work.right - width as i32),
            y: self.y.clamp(work.top, work.bottom - height as i32),
            width,
            height,
            scale,
        })
    }

    fn work_area(self, window: &Window) -> Option<(RECT, f64)> {
        let rect = self.rect();
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        // SAFETY: Both stack structures meet the Win32 layouts and live through these calls.
        let monitor = unsafe { MonitorFromRect(&rect, MONITOR_DEFAULTTONEAREST) };
        if monitor.is_null() || unsafe { GetMonitorInfoW(monitor, &mut info) } == 0 {
            return None;
        }
        let scale = window
            .available_monitors()
            .find(|candidate| candidate.hmonitor() as usize == monitor as usize)?
            .scale_factor();
        Some((info.rcWork, scale))
    }

    fn place(self, window: &Window) -> bool {
        let Ok(handle) = window.window_handle() else {
            return false;
        };
        let RawWindowHandle::Win32(handle) = handle.as_raw() else {
            return false;
        };
        // SAFETY: The HWND belongs to this live window on the current event-loop thread.
        unsafe {
            SetWindowPos(
                handle.hwnd.get() as _,
                std::ptr::null_mut(),
                self.x,
                self.y,
                self.width as i32,
                self.height as i32,
                SWP_NOACTIVATE | SWP_NOZORDER,
            ) != 0
        }
    }
}

pub struct Placement {
    path: PathBuf,
    saved: Option<Bounds>,
    normal: Option<Bounds>,
}

impl Placement {
    pub fn load(data: &Path) -> Self {
        let path = data.join("window-placement.json");
        let saved = read_limited(&path, 2048)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Bounds>(&bytes).ok())
            .filter(|bounds| bounds.valid());
        Self {
            path,
            saved,
            normal: None,
        }
    }

    pub fn restored_bounds(&self, window: &Window) -> Option<Bounds> {
        let saved = self.saved?;
        let (work, scale) = saved.work_area(window)?;
        let outer = window.outer_size();
        let inner = window.inner_size();
        let ratio = scale / window.scale_factor();
        let decoration = PhysicalSize::new(
            (f64::from(outer.width.saturating_sub(inner.width)) * ratio).round() as u32,
            (f64::from(outer.height.saturating_sub(inner.height)) * ratio).round() as u32,
        );
        let fitted = saved.fit(work, scale, decoration)?;
        // The first move can trigger a DPI resize. Apply the same work-area bounds after it.
        if !fitted.place(window) {
            return None;
        }
        if (ratio - 1.0).abs() > f64::EPSILON {
            fitted.place(window);
        }
        Some(fitted)
    }

    pub fn observe(&mut self, window: &Window) {
        if let Some(bounds) = Bounds::from_window(window)
            && let Some((work, _)) = bounds.work_area(window)
            && bounds.rect().right.min(work.right) - bounds.x.max(work.left) >= 80
            && bounds.y >= work.top
            && bounds.y < work.bottom - 24
        {
            self.normal = Some(bounds);
        }
    }

    pub fn save(&self) -> Result<Option<Bounds>, String> {
        if let Some(bounds) = self.normal.filter(|normal| Some(*normal) != self.saved) {
            atomic_write(
                &self.path,
                &serde_json::to_vec(&bounds).map_err(|e| e.to_string())?,
            )?;
        }
        Ok(self.normal)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fits_missing_monitor_position_and_scales_to_the_selected_work_area() {
        let saved = Bounds {
            x: -2200,
            y: -400,
            width: 900,
            height: 600,
            scale: 1.0,
        };
        let area = RECT {
            left: -1500,
            top: -50,
            right: -200,
            bottom: 808,
        };
        let fitted = saved.fit(area, 1.25, PhysicalSize::new(18, 42)).unwrap();
        assert_eq!((fitted.x, fitted.y), (-1500, -50));
        assert_eq!((fitted.width, fitted.height), (1125, 750));
    }

    #[test]
    fn caps_the_minimum_and_leaves_the_title_on_small_work_areas() {
        let saved = Bounds {
            x: 900,
            y: 2000,
            width: 200,
            height: 200,
            scale: 1.0,
        };
        let area = RECT {
            left: 0,
            top: 0,
            right: 620,
            bottom: 432,
        };
        let fitted = saved.fit(area, 1.0, PhysicalSize::new(14, 33)).unwrap();
        assert_eq!(
            (fitted.x, fitted.y, fitted.width, fitted.height),
            (0, 0, 620, 432)
        );
    }
}
