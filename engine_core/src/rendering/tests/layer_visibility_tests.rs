use super::*;
use crate::rendering::test_support::render_state;
use crate::worlds::{BackRoomLayer, InteriorZoneScope, RoomLayers};

#[test]
fn current_layer_front_when_hidden_then_renders_front_only() {
    let visible = visible_layers_for_state(
        &RoomLayers {
            back: Some(BackRoomLayer::default()),
        },
        render_state(RoomLayer::Front),
    );

    assert_eq!(visible.ordered_layers, vec![RoomLayer::Front]);
}

#[test]
fn current_layer_back_when_hidden_then_renders_back_only() {
    let visible = visible_layers_for_state(
        &RoomLayers {
            back: Some(BackRoomLayer::default()),
        },
        render_state(RoomLayer::Back),
    );

    assert_eq!(visible.ordered_layers, vec![RoomLayer::Back]);
}

#[test]
fn current_layer_front_when_dolls_house_then_renders_back_then_front() {
    let visible = visible_layers_for_state(
        &RoomLayers {
            back: Some(BackRoomLayer {
                composition_mode: LayerCompositionMode::DollsHouse,
                zone_scope: InteriorZoneScope::Occupied,
                ..Default::default()
            }),
        },
        render_state(RoomLayer::Front),
    );

    assert_eq!(visible.ordered_layers, vec![RoomLayer::Back, RoomLayer::Front]);
}

#[test]
fn current_layer_back_when_dolls_house_then_renders_back_then_front() {
    let visible = visible_layers_for_state(
        &RoomLayers {
            back: Some(BackRoomLayer {
                composition_mode: LayerCompositionMode::DollsHouse,
                zone_scope: InteriorZoneScope::Occupied,
                ..Default::default()
            }),
        },
        render_state(RoomLayer::Back),
    );

    assert_eq!(visible.ordered_layers, vec![RoomLayer::Back, RoomLayer::Front]);
}
