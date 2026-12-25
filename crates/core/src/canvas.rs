use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Saved position and expansion state of a table node on the Schema Canvas.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CanvasNodeLayout {
    pub id: String,
    pub schema: String,
    pub table: String,
    pub x: f64,
    pub y: f64,
    pub collapsed: bool,
    pub width: Option<f64>,
    pub height: Option<f64>,
}

fn default_join_type() -> String {
    "inner".to_string()
}

/// User-defined relationship between two table columns when no FK exists in the DB.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ManualRelation {
    pub id: String,
    pub source_schema: String,
    pub source_table: String,
    pub source_column: String,
    pub target_schema: String,
    pub target_table: String,
    pub target_column: String,
    #[serde(default = "default_join_type")]
    pub join_type: String,
}

/// Persisted Schema Canvas state per connection.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CanvasLayout {
    pub connection_id: Uuid,
    pub nodes: Vec<CanvasNodeLayout>,
    pub manual_relations: Vec<ManualRelation>,
}
