use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct SavedCamera {
    pub radius: f32,
    pub yaw: f32,
    pub pitch: f32,
    pub target: [f32; 3],
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct SavedTransform {
    pub position: [f32; 3],
    #[serde(rename = "rotationMatrix")]
    pub rotation_matrix: [f32; 16],
    pub scale: [f32; 3],
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct SavedObject {
    pub id: String,
    #[serde(rename = "type")]
    pub obj_type: String,
    pub transform: SavedTransform,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct SavedScene {
    pub schema: String,
    pub version: u32,
    pub camera: SavedCamera,
    #[serde(rename = "selectedId")]
    pub selected_id: Option<String>,
    pub objects: Vec<SavedObject>,
}

pub struct SceneStorage {
    path: PathBuf,
    last_json: String,
}

impl SceneStorage {
    pub fn new(dir: PathBuf) -> Self {
        Self {
            path: dir.join("scene-autosave.json"),
            last_json: String::new(),
        }
    }

    pub fn load(&mut self) -> Option<SavedScene> {
        let raw = std::fs::read_to_string(&self.path).ok()?;
        let parsed: SavedScene = serde_json::from_str(&raw).ok()?;
        if parsed.schema == "viewport-3d-scene" {
            self.last_json = raw;
            Some(parsed)
        } else {
            None
        }
    }

    pub fn save(&mut self, scene: &SavedScene) {
        if let Ok(json) = serde_json::to_string_pretty(scene) {
            if json != self.last_json {
                if let Some(parent) = self.path.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                if std::fs::write(&self.path, &json).is_ok() {
                    self.last_json = json;
                }
            }
        }
    }
}
