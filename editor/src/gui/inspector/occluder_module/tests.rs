use super::{
    OccluderSource,
    reset_occluder_to_default,
    set_geometry_source_to_default,
    source_options,
    visible_controls,
    OccluderModule,
};
use bishop::prelude::{Vec2, vec2};
use engine_core::ecs::{Collider, Occluder, Shape2D};
use engine_core::ecs::inspector::module::InspectorModule;
use engine_core::ecs::inspector::layout::InspectorBodyLayout;
use crate::gui::field_layout::{BOTTOM_GUTTER, FIELD_GAP, TOP_PADDING};

#[test]
fn occluder_shape_label_matches_the_shared_aabb_shape_label() {
    assert_eq!(
        Shape2D::Aabb {
            width: 16.0,
            height: 16.0,
        }
        .ui_label(),
        "AABB",
    );
}

#[test]
fn reset_occluder_uses_visual_default_bounds_and_preserves_selected_shape() {
    let default_collider = Collider {
        shape: Shape2D::Aabb {
            width: 32.0,
            height: 40.0,
        },
        offset: vec2(2.0, -3.0),
        ..Default::default()
    };
    let mut occluder = Occluder {
        source: OccluderSource::Geometry {
            shape: Shape2D::Circle { radius: 99.0 },
            offset: vec2(8.0, 9.0),
        },
        ..Default::default()
    };

    reset_occluder_to_default(&mut occluder, &default_collider);

    assert_eq!(
        occluder.source,
        OccluderSource::Geometry {
            shape: Shape2D::Circle { radius: 16.0 },
            offset: Vec2::new(2.0, -3.0),
        },
    );
}

#[test]
fn selecting_geometry_uses_visual_bounds_or_the_default_grid_size() {
    let default_collider = Collider {
        shape: Shape2D::Aabb {
            width: 32.0,
            height: 24.0,
        },
        offset: vec2(3.0, -2.0),
        ..Default::default()
    };
    let mut occluder = Occluder::default();

    set_geometry_source_to_default(&mut occluder, &default_collider);

    assert_eq!(
        occluder.source,
        OccluderSource::Geometry {
            shape: Shape2D::Aabb {
                width: 32.0,
                height: 24.0,
            },
            offset: vec2(3.0, -2.0),
        },
    );
}

#[test]
fn selecting_geometry_without_a_visual_uses_the_default_grid_shape() {
    let mut occluder = Occluder::default();

    set_geometry_source_to_default(&mut occluder, &Collider::default());

    assert_eq!(
        occluder.source,
        OccluderSource::Geometry {
            shape: Shape2D::default(),
            offset: Vec2::ZERO,
        },
    );
}

#[test]
fn occluder_module_when_used_for_an_entity_then_excludes_tile_cell_source() {
    assert!(!source_options(false).contains(&OccluderSource::TileCell));
}

#[test]
fn occluder_module_when_used_for_a_tile_then_only_offers_tile_cell_source() {
    assert_eq!(source_options(true), &[OccluderSource::TileCell]);
}

#[test]
fn self_shadow_control_is_available_only_for_displayed_alpha_occluders() {
    assert!(visible_controls(OccluderSource::DisplayedVisualAlpha, false).self_shadow);
    assert!(!visible_controls(
        OccluderSource::Geometry {
            shape: Shape2D::default(),
            offset: Vec2::ZERO,
        },
        false,
    ).self_shadow);
    assert!(!visible_controls(OccluderSource::TileCell, true).self_shadow);
}

#[test]
fn occluder_inspector_reserves_rows_for_transmission_and_self_shadow_controls() {
    let module = OccluderModule::default();
    module.controls.set(visible_controls(OccluderSource::DisplayedVisualAlpha, false));
    let expected_height = InspectorBodyLayout::new()
        .top_padding(TOP_PADDING)
        .rows(4, FIELD_GAP)
        .bottom_gutter(BOTTOM_GUTTER)
        .height();

    assert_eq!(module.body_layout().height(), expected_height);
}
