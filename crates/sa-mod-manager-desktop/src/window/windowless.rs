//! Draws the interface without a window, for a picture of it. Nothing opens on the
//! screen and nothing takes the focus, so a game can run meanwhile. The drawing
//! library does the same as in the window, at a scale of its own choosing.

use std::sync::Arc;

use eframe::egui::{self, Color32, ColorImage, FullOutput, ViewportCommand, ViewportId, ViewportInfo};
use eframe::egui_wgpu::{RenderState, ScreenDescriptor};
use eframe::{App, wgpu};
use crate::graphics::{sparing_graphics, tell_form, ways_to_draw};
use crate::views::hint::log;
use super::{Duration, Instant, PathBuf};
use self::pace::{FrameTime, Motion, timed};

mod pace;

/// Between two frames at most, as on a screen that shows sixty of them a second.
const FRAME_TIME: Duration = Duration::from_millis(16);

/// How the picture is laid out: width and height in points, and pixels to a point.
#[derive(Clone, Debug)]
pub(super) struct Sheet
{
    pub(super) size: [f32; 2],
    pub(super) scale: f32,
    /// The file for a list of what is in the picture without an explanation.
    pub(super) unexplained: Option<PathBuf>,
    /// So many frames of each motion are timed once the picture was taken.
    pub(super) pace: Option<u32>,
}

impl Sheet
{
    fn area(&self) -> egui::Rect
    {
        return egui::Rect::from_min_size(egui::Pos2::ZERO, self.size.into());
    }

    fn pixels(&self) -> [u32; 2]
    {
        // cast: allow a picture is a few thousand pixels wide, and a negative side is none
        return self.size.map(|side| return (side * self.scale).round().max(1.0) as u32);
    }
}

/// Run the interface until it closes itself. Whenever it asks for a picture of the
/// window, it gets one of what it would show there.
pub(super) fn run_without_window(application: &mut dyn App, sheet: Sheet) -> Result<(), String>
{
    let graphics = Graphics::start(&sheet)?;
    let context = egui::Context::default();
    crate::theme::install(&context);
    if sheet.unexplained.is_some()
    {
        log::keep(&context);
    }
    // The one way to a frame without a window; the drawing library's own tests use it.
    let mut frame = eframe::Frame::_new_kittest();
    let started = Instant::now();
    let mut events = Vec::new();
    loop
    {
        let window = ViewportInfo {
            native_pixels_per_point: Some(sheet.scale),
            inner_rect: Some(sheet.area()),
            focused: Some(false),
            ..ViewportInfo::default()
        };
        let mut input = egui::RawInput {
            screen_rect: Some(sheet.area()),
            time: Some(started.elapsed().as_secs_f64()),
            max_texture_side: Some(graphics.longest_texture()),
            focused: false,
            events: std::mem::take(&mut events),
            ..egui::RawInput::default()
        };
        input.viewports.insert(ViewportId::ROOT, window);
        application.raw_input_hook(&context, &mut input);
        let output = context.run(input, |context| application.update(context, &mut frame));
        let mut root = output.viewport_output.get(&ViewportId::ROOT).cloned();
        let commands = root.as_mut().map(|root| return std::mem::take(&mut root.commands)).unwrap_or_default();
        graphics.load_textures(&output);
        graphics.prepare(&context, &output);
        for command in &commands
        {
            if let ViewportCommand::Screenshot(user_data) = command
            {
                if let Some(list) = &sheet.unexplained
                {
                    let told = log::unexplained(&context, &output.shapes);
                    std::fs::write(list, told).map_err(|err| return format!("write {}: {err}", list.display()))?;
                }
                let ground = application.clear_color(&context.style().visuals);
                let image = Arc::new(graphics.picture(&context, &output, ground)?);
                events.push(egui::Event::Screenshot { viewport_id: ViewportId::ROOT, user_data: user_data.clone(), image });
            }
        }
        graphics.free_textures(&output);
        if commands.contains(&ViewportCommand::Close)
        {
            if let Some(frames) = sheet.pace
            {
                print!("{}", pace::in_words(&measured(application, (&context, &mut frame), &graphics, (&sheet, started, frames))));
            }
            return Ok(());
        }
        std::thread::sleep(root.map_or(FRAME_TIME, |root| return root.repaint_delay.min(FRAME_TIME)));
    }
}

/// The time of each frame while the page rests, is dragged and is zoomed.
fn measured(
    application: &mut dyn App,
    (context, frame): (&egui::Context, &mut eframe::Frame),
    graphics: &Graphics,
    (sheet, started, frames): (&Sheet, Instant, u32),
) -> Vec<(Motion, Vec<FrameTime>)>
{
    let mut one = |events: Vec<egui::Event>| {
        let input = egui::RawInput {
            screen_rect: Some(sheet.area()),
            time: Some(started.elapsed().as_secs_f64()),
            max_texture_side: Some(graphics.longest_texture()),
            focused: true,
            events,
            ..egui::RawInput::default()
        };
        let (output, logic) = timed(|| return context.run(input, |context| application.update(context, frame)));
        let (shapes, shaping) = timed(|| return context.tessellate(output.shapes.clone(), sheet.scale));
        let ((), drawing) = timed(|| {
            graphics.load_textures(&output);
            graphics.draw_unseen(&shapes);
            graphics.free_textures(&output);
        });
        // As in a window: the next frame is not begun before the screen shows this one.
        std::thread::sleep(FRAME_TIME.saturating_sub(logic.saturating_add(shaping).saturating_add(drawing)));
        return FrameTime { logic, shapes: shaping, drawing };
    };
    return Motion::ALL
        .map(|motion| {
            let times = (0..frames).map(|number| return one(motion.events(sheet.size, number, frames))).collect();
            // What still glides comes to rest first.
            for _ in 0..SETTLING
            {
                one(vec![egui::Event::PointerGone]);
            }
            return (motion, times);
        })
        .into();
}

/// So many frames between two motions.
const SETTLING: u32 = 40;

/// The graphics card, and the picture that is drawn on it.
struct Graphics
{
    state: RenderState,
    screen: ScreenDescriptor,
}

impl Graphics
{
    fn start(sheet: &Sheet) -> Result<Self, String>
    {
        let start = |backends: wgpu::Backends| {
            let setup = sparing_graphics(backends);
            return pollster::block_on(async {
                let instance = setup.wgpu_setup.new_instance().await;
                return RenderState::create(&setup, &instance, None, None, 1, true).await;
            });
        };
        let mut started = None;
        for backends in ways_to_draw()
        {
            let state = start(backends).map_err(|err| return format!("the graphics card cannot draw the picture: {err}"));
            let is_there = state.is_ok();
            started = Some(state);
            if is_there
            {
                break;
            }
        }
        let state = started.unwrap_or_else(|| return Err("there is no way to draw the picture".to_string()))?;
        tell_form(&state);
        let (pixels, longest) = (sheet.pixels(), state.device.limits().max_texture_dimension_2d);
        if pixels.iter().any(|side| return *side > longest)
        {
            let [width, height] = pixels;
            return Err(format!("the graphics card draws at most {longest} pixels a side, and the picture would have {width} by {height}: take a smaller size or scale"));
        }
        return Ok(Self { state, screen: ScreenDescriptor { size_in_pixels: pixels, pixels_per_point: sheet.scale } });
    }

    fn longest_texture(&self) -> usize
    {
        return usize::try_from(self.state.device.limits().max_texture_dimension_2d).unwrap_or(usize::MAX);
    }

    fn load_textures(&self, output: &FullOutput)
    {
        let mut renderer = self.state.renderer.write();
        for (id, delta) in &output.textures_delta.set
        {
            renderer.update_texture(&self.state.device, &self.state.queue, *id, delta);
        }
        // What was loaded lies in memory twice until something is handed over.
        self.state.queue.submit(std::iter::empty());
    }

    /// Let what draws on the graphics card by itself get ready, also for a frame that nobody
    /// takes a picture of: it takes what it draws bit by bit.
    fn prepare(&self, context: &egui::Context, output: &FullOutput)
    {
        let own: Vec<_> = output.shapes.iter().filter(|shape| return matches!(shape.shape, egui::Shape::Callback(_))).cloned().collect();
        if own.is_empty()
        {
            return;
        }
        let (device, queue) = (&self.state.device, &self.state.queue);
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        let shapes = context.tessellate(own, self.screen.pixels_per_point);
        let mut commands = self.state.renderer.write().update_buffers(device, queue, &mut encoder, &shapes, &self.screen);
        commands.push(encoder.finish());
        queue.submit(commands);
        // What was used up is given back only when somebody asks.
        let _ = device.poll(wgpu::Maintain::Poll);
    }

    /// Draw a frame that nobody looks at, and wait until the graphics card is through.
    fn draw_unseen(&self, shapes: &[egui::ClippedPrimitive])
    {
        let (device, queue) = (&self.state.device, &self.state.queue);
        let [width, height] = self.screen.size_in_pixels;
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("unseen"),
            size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.state.target_format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        let mut commands = self.state.renderer.write().update_buffers(device, queue, &mut encoder, shapes, &self.screen);
        {
            let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("unseen"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                })],
                ..wgpu::RenderPassDescriptor::default()
            });
            self.state.renderer.read().render(&mut pass.forget_lifetime(), shapes, &self.screen);
        }
        commands.push(encoder.finish());
        queue.submit(commands);
        let _ = device.poll(wgpu::Maintain::Wait);
    }

    fn free_textures(&self, output: &FullOutput)
    {
        let mut renderer = self.state.renderer.write();
        for id in &output.textures_delta.free
        {
            renderer.free_texture(id);
        }
    }

    /// What this frame looks like, over a ground of this colour.
    fn picture(&self, context: &egui::Context, output: &FullOutput, [red, green, blue, alpha]: [f32; 4]) -> Result<ColorImage, String>
    {
        let (device, queue) = (&self.state.device, &self.state.queue);
        let [width, height] = self.screen.size_in_pixels;
        let size = wgpu::Extent3d { width, height, depth_or_array_layers: 1 };
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("picture"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.state.target_format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let shapes = context.tessellate(output.shapes.clone(), self.screen.pixels_per_point);
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        let mut commands = self.state.renderer.write().update_buffers(device, queue, &mut encoder, &shapes, &self.screen);
        let ground = wgpu::Color { r: red.into(), g: green.into(), b: blue.into(), a: alpha.into() };
        let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("picture"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(ground), store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        self.state.renderer.read().render(&mut pass.forget_lifetime(), &shapes, &self.screen);
        let row = PixelRow::of(width);
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("picture"),
            size: u64::from(row.stored).saturating_mul(u64::from(height)),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let layout = wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row.stored), rows_per_image: None };
        encoder.copy_texture_to_buffer(texture.as_image_copy(), wgpu::TexelCopyBufferInfo { buffer: &buffer, layout }, size);
        commands.push(encoder.finish());
        queue.submit(commands);
        let (tell, wait) = std::sync::mpsc::channel();
        buffer.slice(..).map_async(wgpu::MapMode::Read, move |result| {
            // Nobody waits for it any more when this fails.
            let _ = tell.send(result);
        });
        let _ = device.poll(wgpu::Maintain::Wait);
        let read = wait.recv().map_err(|err| return format!("the picture was not drawn: {err}"))?;
        read.map_err(|err| return format!("the picture could not be read back: {err}"))?;
        let pixels = row.pixels_in(&buffer.slice(..).get_mapped_range());
        // cast: allow both are sides of a picture
        return Ok(ColorImage { size: [width as usize, height as usize], pixels });
    }
}

/// A line of the picture as the graphics card hands it over: filled up to a round
/// number of bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct PixelRow
{
    used: u32,
    stored: u32,
}

impl PixelRow
{
    fn of(width: u32) -> Self
    {
        let used = width.saturating_mul(4);
        return Self { used, stored: used.next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT) };
    }

    fn pixels_in(self, bytes: &[u8]) -> Vec<Color32>
    {
        // cast: allow a line is a few thousand bytes long
        let (used, stored) = (self.used as usize, self.stored as usize);
        let lines = bytes.chunks_exact(stored.max(1)).filter_map(|line| return line.get(..used));
        return lines
            .flat_map(|line| return line.chunks_exact(4))
            .filter_map(|pixel| return <[u8; 4]>::try_from(pixel).ok())
            .map(|[red, green, blue, alpha]| return Color32::from_rgba_premultiplied(red, green, blue, alpha))
            .collect();
    }
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn the_filling_of_a_line_is_no_part_of_the_picture()
    {
        let row = PixelRow::of(3);
        assert_eq!(row, PixelRow { used: 12, stored: 256 });
        assert_eq!(PixelRow::of(64), PixelRow { used: 256, stored: 256 });
        let mut bytes = vec![9_u8; 512];
        for (at, byte) in bytes.iter_mut().enumerate().filter(|(at, _)| return at % 256 < 12)
        {
            *byte = if at < 256 { 1 } else { 2 };
        }
        let pixels = row.pixels_in(&bytes);
        let of = |value: u8| return [Color32::from_rgba_premultiplied(value, value, value, value); 3];
        assert_eq!(pixels, [of(1), of(2)].concat());
    }

    #[test]
    fn a_picture_has_as_many_pixels_as_its_scale_says()
    {
        assert_eq!(Sheet { size: [1700.0, 945.0], scale: 2.0, unexplained: None, pace: None }.pixels(), [3400, 1890]);
        assert_eq!(Sheet { size: [333.0, 100.0], scale: 1.5, unexplained: None, pace: None }.pixels(), [500, 150]);
    }
}
