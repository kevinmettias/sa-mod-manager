//! The graphics card of the PC that the tests run on, for those that need a real one.

use std::pin::pin;
use std::task::{Context, Poll, Waker};
use std::time::Duration;

use super::{can_draw, wanted_features};

/// What is asked of the graphics card is there at once.
fn now<T>(asked: impl Future<Output = T>) -> T
{
    let mut asked = pin!(asked);
    loop
    {
        if let Poll::Ready(answer) = asked.as_mut().poll(&mut Context::from_waker(Waker::noop()))
        {
            return answer;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// None on a PC without a graphics card that can draw the world.
pub(super) fn card() -> Option<(wgpu::Device, wgpu::Queue)>
{
    let adapter = now(wgpu::Instance::default().request_adapter(&wgpu::RequestAdapterOptions::default()))?;
    let asked = wgpu::DeviceDescriptor { required_features: adapter.features() & wanted_features(), required_limits: adapter.limits(), ..wgpu::DeviceDescriptor::default() };
    let (device, queue) = now(adapter.request_device(&asked, None)).ok()?;
    return can_draw(&device).then_some((device, queue));
}
