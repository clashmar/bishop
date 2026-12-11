use engine_core::tiles::{TileDef, TileDefId, TileSet};

type TileSetSnapshot = (TileSet, Vec<(TileDefId, TileDef)>);

mod create_tile_set_cmd;
mod delete_tile_set_cmd;
mod import_aseprite_tileset_cmd;
mod aseprite_tileset_import_files;
mod refresh_aseprite_tileset_cmd;
mod update_tile_set_cmd;

pub use create_tile_set_cmd::*;
pub use delete_tile_set_cmd::*;
pub use import_aseprite_tileset_cmd::*;
pub use refresh_aseprite_tileset_cmd::*;
pub use update_tile_set_cmd::*;

#[cfg(test)]
mod tests;
