use super::*;
use crate::shared::scene_ui::inspector::test_utils::FakeInspectorModule;
use engine_core::ecs::{
    Occluder, OccluderSource, LightingLayerScope, Solid, SpriteId, TilePlacement,
};
use engine_core::tiles::tile_definition_component_snapshot;

#[test]
fn inspector_nested_details_report_first_expanded_component_bounds() {
    let mut expanded_rect = None;
    let mut nested_module = FakeInspectorModule::new(Some(false));
    let rect = Rect::new(10.0, 20.0, 100.0, 24.0);
    let previous_expansion = nested_module.expansion_state();
    nested_module.set_expanded(true);

    capture_expanded_module_rect(
        &mut expanded_rect,
        &nested_module,
        previous_expansion,
        rect,
    );
    assert_eq!(
        expanded_rect,
        Some(Rect::new(rect.x, rect.y, rect.w, nested_module.height()))
    );

    let mut another_module = FakeInspectorModule::new(Some(false));
    let previous_expansion = another_module.expansion_state();
    another_module.set_expanded(true);
    capture_expanded_module_rect(
        &mut expanded_rect,
        &another_module,
        previous_expansion,
        Rect::new(10.0, 80.0, 100.0, 24.0),
    );
    assert_eq!(
        expanded_rect,
        Some(Rect::new(rect.x, rect.y, rect.w, nested_module.height()))
    );
}

#[test]
fn collapse_all_collapses_nested_component_modules() {
    let mut details = TilemapDetailsModule::new();
    details.component_editor.modules = vec![
        Box::new(FakeInspectorModule::new(Some(true))),
        Box::new(FakeInspectorModule::new(None)),
    ];

    details.collapse_all();

    assert_eq!(
        details.component_editor.modules[0].expansion_state(),
        Some(false)
    );
    assert_eq!(
        details.component_editor.modules[1].expansion_state(),
        None
    );
}

#[test]
fn tile_details_when_component_snapshot_changes_then_preserves_tile_cell_occluder() {
    let occluder = Occluder {
        source: OccluderSource::TileCell,
        layer_scope: LightingLayerScope::AllVisibleLayers,
        occlusion: 1.0,
        self_shadow: false,
    };
    let mut editor = TileDefinitionComponentEditor::new();
    editor.temp_entity = editor
        .temp_ecs
        .create_entity()
        .with(TilePlacement::default())
        .with(Solid(true))
        .with(occluder)
        .finish();
    let definition = TileDef {
        sprite_id: SpriteId(5),
        components: Vec::new(),
    };

    let captured = editor.capture_temp_definition(definition.sprite_id);
    let expected_occluder = tile_definition_component_snapshot(occluder);

    assert!(captured.components.contains(&expected_occluder));
    assert!(
        captured
            .components
            .contains(&tile_definition_component_snapshot(Solid(true)))
    );
}
