//! Programs that move the mouse (zwlr_virtual_pointer_v1: remote desktop, Hearth's controller as a mouse, the tests).
//! What they do is what a mouse would do, through the same code (input_handler.rs).

use std::sync::Mutex;

use smithay::{
    backend::input::{Axis, AxisSource, ButtonState},
    input::pointer::AxisFrame,
    output::Output,
    reexports::{
        wayland_protocols_wlr::virtual_pointer::v1::server::{
            zwlr_virtual_pointer_manager_v1::{self, ZwlrVirtualPointerManagerV1},
            zwlr_virtual_pointer_v1::{self, ZwlrVirtualPointerV1},
        },
        wayland_server::{
            protocol::{wl_pointer, wl_output::WlOutput},
            Client, DataInit, Dispatch, DisplayHandle, GlobalDispatch, New, WEnum,
        },
    },
    utils::Point,
};

use crate::state::{Backend, ClientState, HearthState};

/// One program's mouse: the screen it's for (when it said), and the scrolling since its last "frame".
#[derive(Default)]
pub struct Mouse {
    screen: Option<Output>,
    scroll: Mutex<Option<AxisFrame>>,
}

pub fn init<B: Backend + 'static>(dh: &DisplayHandle) {
    dh.create_global::<HearthState<B>, ZwlrVirtualPointerManagerV1, _>(2, ());
}

impl<B: Backend + 'static> GlobalDispatch<ZwlrVirtualPointerManagerV1, ()> for HearthState<B> {
    fn bind(
        _state: &mut Self,
        _dh: &DisplayHandle,
        _client: &Client,
        resource: New<ZwlrVirtualPointerManagerV1>,
        _data: &(),
        data_init: &mut DataInit<'_, Self>,
    ) {
        data_init.init(resource, ());
    }

    /// Not for sandboxed apps.
    fn can_view(client: Client, _data: &()) -> bool {
        client.get_data::<ClientState>().map_or(true, |s| s.security_context.is_none())
    }
}

impl<B: Backend + 'static> Dispatch<ZwlrVirtualPointerManagerV1, ()> for HearthState<B> {
    fn request(
        _state: &mut Self,
        _client: &Client,
        _manager: &ZwlrVirtualPointerManagerV1,
        request: zwlr_virtual_pointer_manager_v1::Request,
        _data: &(),
        _dh: &DisplayHandle,
        data_init: &mut DataInit<'_, Self>,
    ) {
        use zwlr_virtual_pointer_manager_v1::Request;
        let screen = |o: Option<WlOutput>| o.as_ref().and_then(Output::from_resource);
        match request {
            Request::CreateVirtualPointer { id, .. } => {
                data_init.init(id, Mouse::default());
            }
            Request::CreateVirtualPointerWithOutput { output, id, .. } => {
                data_init.init(id, Mouse { screen: screen(output), scroll: Mutex::default() });
            }
            _ => {}
        }
    }
}

fn axis_of(a: WEnum<wl_pointer::Axis>) -> Option<Axis> {
    match a.into_result().ok()? {
        wl_pointer::Axis::VerticalScroll => Some(Axis::Vertical),
        wl_pointer::Axis::HorizontalScroll => Some(Axis::Horizontal),
        _ => None,
    }
}

impl<B: Backend + 'static> Dispatch<ZwlrVirtualPointerV1, Mouse> for HearthState<B> {
    fn request(
        state: &mut Self,
        _client: &Client,
        _pointer: &ZwlrVirtualPointerV1,
        request: zwlr_virtual_pointer_v1::Request,
        mouse: &Mouse,
        _dh: &DisplayHandle,
        _data_init: &mut DataInit<'_, Self>,
    ) {
        use zwlr_virtual_pointer_v1::Request;
        let scroll = |time: u32, change: &dyn Fn(AxisFrame) -> AxisFrame| {
            let mut s = mouse.scroll.lock().unwrap();
            let f = s.take().unwrap_or_else(|| AxisFrame::new(time));
            *s = Some(change(f));
        };
        if !matches!(request, Request::Destroy) {
            state.idle_notifier_state.notify_activity(&state.seat.clone());
        }
        match request {
            Request::Motion { time, dx, dy } => {
                let to = state.pointer.current_location() + Point::from((dx, dy));
                state.pointer_to(to, time);
            }
            Request::MotionAbsolute { time, x, y, x_extent, y_extent } if x_extent > 0 && y_extent > 0 => {
                // of its screen, or of all of them together
                let room = match mouse.screen.as_ref().and_then(|o| state.space.output_geometry(o)) {
                    Some(g) => Some(g),
                    None => state.space.outputs().filter_map(|o| state.space.output_geometry(o)).reduce(|a, b| a.merge(b)),
                };
                if let Some(g) = room.map(|g| g.to_f64()) {
                    let share = Point::from((
                        x as f64 / x_extent as f64 * g.size.w,
                        y as f64 / y_extent as f64 * g.size.h,
                    ));
                    state.pointer_to(g.loc + share, time);
                }
            }
            Request::Button { time, button, state: s } => {
                let down = match s.into_result() {
                    Ok(wl_pointer::ButtonState::Pressed) => ButtonState::Pressed,
                    _ => ButtonState::Released,
                };
                state.pointer_button(button, down, time);
            }
            Request::Axis { time, axis, value } => {
                if let Some(a) = axis_of(axis) {
                    scroll(time, &|f| f.value(a, value));
                }
            }
            Request::AxisDiscrete { time, axis, value, discrete } => {
                if let Some(a) = axis_of(axis) {
                    scroll(time, &|f| f.value(a, value).v120(a, discrete * 120));
                }
            }
            Request::AxisStop { time, axis } => {
                if let Some(a) = axis_of(axis) {
                    scroll(time, &|f| f.stop(a));
                }
            }
            Request::AxisSource { axis_source } => {
                let source = match axis_source.into_result() {
                    Ok(wl_pointer::AxisSource::Finger) => AxisSource::Finger,
                    Ok(wl_pointer::AxisSource::Continuous) => AxisSource::Continuous,
                    _ => AxisSource::Wheel,
                };
                let now = state.clock.now().as_millis();
                scroll(now, &|f| f.source(source));
            }
            Request::Frame => {
                let pointer = state.pointer.clone();
                let turned = mouse.scroll.lock().unwrap().take();
                if let Some(f) = turned {
                    pointer.axis(state, f);
                }
                pointer.frame(state);
            }
            _ => {}
        }
    }
}
