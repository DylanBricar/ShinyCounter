use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum CaptureSource {
    Monitor {
        index: usize,
        /// OS name of the monitor, to find it again when the order changes.
        /// Empty in configs saved before it was recorded.
        #[serde(default)]
        name: String,
    },
    Window {
        id: u32,
        title: String,
        app: String,
    },
}

impl Default for CaptureSource {
    fn default() -> Self {
        CaptureSource::Monitor {
            index: 0,
            name: String::new(),
        }
    }
}

impl CaptureSource {
    pub fn same_as(&self, other: &Self) -> bool {
        match (self, other) {
            (
                Self::Monitor { index, name },
                Self::Monitor {
                    index: other_index,
                    name: other_name,
                },
            ) => {
                index == other_index
                    && (name == other_name || name.is_empty() || other_name.is_empty())
            }
            (
                Self::Window { id, title, app },
                Self::Window {
                    id: other_id,
                    title: other_title,
                    app: other_app,
                },
            ) => id == other_id && (title == other_title || app == other_app),
            _ => false,
        }
    }
}
