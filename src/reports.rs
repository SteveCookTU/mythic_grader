use graphql_client::GraphQLQuery;
use serde::Deserialize;

#[derive(GraphQLQuery)]
#[graphql(
    schema_path = "logs_schema.json",
    query_path = "queries/fights_query.graphql",
    normalization = "rust"
)]
pub struct ReportFights;

#[derive(GraphQLQuery)]
#[graphql(
    schema_path = "logs_schema.json",
    query_path = "queries/encounter_query.graphql",
    normalization = "rust"
)]
pub struct EncounterName;

pub type JSON = serde_json::Map<String, serde_json::Value>;

#[derive(GraphQLQuery)]
#[graphql(
    schema_path = "logs_schema.json",
    query_path = "queries/report_queries.graphql"
)]
pub struct ReportTables;

#[derive(Debug, Deserialize)]
pub struct ReportTableData {
    pub entries: Vec<ReportTableDataEntry>,
    #[serde(rename = "totalTime")]
    pub total_time: u64,
}

#[derive(Debug, Deserialize)]
pub struct ReportTableDataEntry {
    pub name: String,
    pub id: i64,
    pub guid: i64,
    #[serde(rename = "type")]
    pub class: String,
    #[serde(rename = "itemLevel")]
    pub item_level: Option<i64>,
    pub total: u64,
}

#[derive(Debug, Deserialize)]
pub struct DeathsTableData {
    pub entries: Vec<DeathsTableDataEntry>,
}

#[derive(Debug, Deserialize)]
pub struct DeathsTableDataEntry {
    pub name: String,
    pub id: i64,
}

#[derive(Debug, Deserialize)]
pub struct PlayerDetailsData {
    #[serde(rename = "playerDetails")]
    pub player_details: PlayerDetails,
}

#[derive(Debug, Deserialize)]
pub struct PlayerDetails {
    pub tanks: Vec<Player>,
    pub healers: Vec<Player>,
    pub dps: Vec<Player>,
}

#[derive(Debug, Deserialize)]
pub struct Player {
    pub name: String,
    #[serde(rename = "type")]
    pub class: String,
    pub id: i64,
}
