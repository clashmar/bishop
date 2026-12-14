use engine_core::animation::controller::{AnimationController, AnimationControllerId};
use std::fs;
use std::io;
use std::path::PathBuf;

/// The registered resource and editable model currently open in the controller workspace.
pub(crate) struct AnimationControllerDocument {
    pub(super) controller_id: AnimationControllerId,
    pub(super) resource_path: PathBuf,
    pub(super) controller: AnimationController,
}

impl AnimationControllerDocument {
    /// Loads the RON model from the registered asset's resource path.
    pub(crate) fn load(
        controller_id: AnimationControllerId,
        resource_path: PathBuf,
    ) -> io::Result<Self> {
        let contents = fs::read_to_string(&resource_path)?;
        let controller = ron::from_str(&contents).map_err(io::Error::other)?;
        Ok(Self {
            controller_id,
            resource_path,
            controller,
        })
    }

    /// Returns the registered asset identity of this document.
    pub(crate) fn controller_id(&self) -> AnimationControllerId {
        self.controller_id
    }

    pub(crate) fn controller(&self) -> &AnimationController {
        &self.controller
    }

    pub(crate) fn replace_controller(
        &mut self,
        controller_id: AnimationControllerId,
        controller: AnimationController,
    ) -> io::Result<()> {
        if self.controller_id != controller_id {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "controller snapshot does not match the open document",
            ));
        }
        self.controller = controller;
        Ok(())
    }

    /// Serializes the current model back to its registered resource path.
    pub(crate) fn save(&self) -> io::Result<()> {
        let contents = ron::to_string(&self.controller).map_err(io::Error::other)?;
        fs::write(&self.resource_path, contents)
    }
}
