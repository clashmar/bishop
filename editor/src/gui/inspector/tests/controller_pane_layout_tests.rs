use crate::gui::inspector::shell::Inspector;
use crate::gui::gui_constants::inspector;
use bishop::prelude::Rect;

#[test]
fn controller_inspector_uses_the_standard_header_offset() {
    let rect = Rect::new(700.0, 12.0, inspector::WIDTH, 600.0);
    let mut controller_inspector = Inspector::new();
    controller_inspector.set_rect(rect);
    controller_inspector.select_animation_controller();

    let mut room_inspector = Inspector::new();
    room_inspector.set_rect(rect);
    room_inspector.select_room();

    let controller_frame = controller_inspector.content_frame_rect();
    let room_frame = room_inspector.content_frame_rect();
    assert_eq!(controller_frame.y, room_frame.y);
    assert_eq!(controller_frame.h, room_frame.h);
    assert_eq!(controller_frame.y, rect.y + inspector::CONTENT_TOP_OFFSET);
}
