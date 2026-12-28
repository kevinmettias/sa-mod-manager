//! Opening the windows of the program: how they are drawn, and with how much memory.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use eframe::{App, AppCreator, CreationContext, NativeOptions};
use eframe::egui_wgpu::{WgpuConfiguration, WgpuSetup, WgpuSetupCreateNew};
use eframe::wgpu::{Backends, DeviceDescriptor, MemoryHints};
use crate::prelude::log_warn;

/// The ways to draw, in the order in which they are tried. Vulkan comes alone: when it is
/// asked for together with OpenGL, both are started at every opening and one is thrown
/// away. That takes a third of a second and some memory, and OpenGL ends the whole
/// program with the drivers of some PCs. `WGPU_BACKEND` names one way and no other.
pub(crate) fn ways_to_draw() -> Vec<Backends>
{
    return Backends::from_env().map_or_else(|| return vec![Backends::VULKAN, Backends::PRIMARY | Backends::GL], |named| return vec![named]);
}

/// The usual setup for one way to draw, but with memory in small blocks: the usual ones
/// hold up to 508 MB, and are kept once they were needed.
pub(crate) fn sparing_graphics(backends: Backends) -> WgpuConfiguration
{
    let mut setup = WgpuSetupCreateNew::default();
    setup.instance_descriptor.backends = backends;
    let usual = Arc::clone(&setup.device_descriptor);
    setup.device_descriptor = Arc::new(move |adapter| {
        return DeviceDescriptor { memory_hints: MemoryHints::MemoryUsage, ..usual(adapter) };
    });
    return WgpuConfiguration { wgpu_setup: WgpuSetup::CreateNew(setup), ..WgpuConfiguration::default() };
}

/// Open a window, and come back when it was closed. `make` is asked once for what it
/// shows, as soon as something can be drawn.
pub(crate) fn run_window<'app>(
    title: &str,
    options: &NativeOptions,
    make: impl FnOnce(&CreationContext<'_>) -> Box<dyn App + 'app> + 'app,
) -> Result<(), eframe::Error>
{
    let make = Rc::new(RefCell::new(Some(make)));
    let mut ways = ways_to_draw().into_iter().peekable();
    while let Some(backends) = ways.next()
    {
        let asked = Rc::clone(&make);
        let creator: AppCreator<'app> = Box::new(move |creation| {
            let make = asked.borrow_mut().take().ok_or("the window was made before")?;
            return Ok(make(creation));
        });
        let options = NativeOptions {
            renderer: eframe::Renderer::Wgpu,
            wgpu_options: sparing_graphics(backends),
            ..options.clone()
        };
        let ended = eframe::run_native(title, options, creator);
        // Until it is made nothing was shown, so another way to draw can be tried.
        let is_unmade = make.borrow().is_some();
        match ended
        {
            Err(eframe::Error::Wgpu(reason)) if is_unmade && ways.peek().is_some() =>
            {
                log_warn!("the window cannot be drawn with {backends:?} ({reason}); trying another way");
            }
            ended => return ended,
        }
    }
    return Ok(());
}
