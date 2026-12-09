use super::RoomMarquee;
use crate::world::room_selection::RoomSelection;
use bishop::prelude::{Rect, Vec2};
use engine_core::worlds::RoomId;

#[test]
fn room_marquee_tracks_world_preview_and_applies_selection_on_finish() {
    let mut marquee = RoomMarquee::default();
    let mut selection = RoomSelection::default();
    let start_world = Vec2::new(100.0, 100.0);
    let start_screen = Vec2::new(50.0, 50.0);
    let end_world = Vec2::new(10.0, 10.0);
    let end_screen = Vec2::new(100.0, 100.0);
    let hit = RoomId(1);
    let bounds = [(hit, Rect::new(20.0, 20.0, 30.0, 30.0))];

    marquee.begin(start_world, start_screen, false);
    assert!(marquee.is_active());
    assert_eq!(marquee.preview(), Some((start_world, start_world)));

    marquee.update(end_world, end_screen);
    assert_eq!(marquee.preview(), Some((start_world, end_world)));

    let applied = marquee.finish(&mut selection, end_world, end_screen, &bounds);

    assert!(applied);
    assert!(selection.contains(hit));
    assert_eq!(selection.primary(), Some(hit));
    assert!(!marquee.is_active());
    assert_eq!(marquee.preview(), None);
}

#[test]
fn room_marquee_intersects_rooms_during_the_preview() {
    let mut marquee = RoomMarquee::default();
    marquee.begin(Vec2::new(0.0, 0.0), Vec2::new(0.0, 0.0), false);
    marquee.update(Vec2::new(30.0, 30.0), Vec2::new(4.0, 4.0));
    assert!(!marquee.intersects(Rect::new(25.0, 25.0, 20.0, 20.0)));

    marquee.update(Vec2::new(30.0, 30.0), Vec2::new(10.0, 0.0));
    assert!(marquee.intersects(Rect::new(25.0, 25.0, 20.0, 20.0)));
    assert!(!marquee.intersects(Rect::new(40.0, 40.0, 20.0, 20.0)));
}

#[test]
fn room_marquee_cancel_clears_the_preview() {
    let mut marquee = RoomMarquee::default();
    marquee.begin(Vec2::new(10.0, 20.0), Vec2::new(3.0, 4.0), true);
    marquee.update(Vec2::new(30.0, 40.0), Vec2::new(30.0, 40.0));

    marquee.cancel();

    assert!(!marquee.is_active());
    assert_eq!(marquee.preview(), None);
}

#[test]
fn room_marquee_keeps_short_pointer_motion_as_click_not_drag() {
    let mut marquee = RoomMarquee::default();
    let mut selection = RoomSelection::default();
    let existing = RoomId(8);
    selection.select_only(existing);
    let start_world = Vec2::new(0.0, 0.0);
    let end_world = Vec2::new(50.0, 50.0);
    let bounds = [(RoomId(1), Rect::new(10.0, 10.0, 20.0, 20.0))];
    marquee.begin(start_world, Vec2::new(10.0, 10.0), false);
    marquee.update(end_world, Vec2::new(14.0, 10.0));

    let applied = marquee.finish(
        &mut selection,
        end_world,
        Vec2::new(14.0, 10.0),
        &bounds,
    );

    assert!(!applied);
    assert!(selection.contains(existing));
    assert_eq!(selection.primary(), Some(existing));
    assert!(!marquee.is_active());
}
