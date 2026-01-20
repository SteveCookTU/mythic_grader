use graphql_client::GraphQLQuery;
use serde::Deserialize;

pub type JSON = serde_json::Value;

#[derive(GraphQLQuery)]
#[graphql(
    schema_path = "logs_schema.json",
    query_path = "queries/healing_event_query.graphql"
)]
pub struct HealingEvents;

#[derive(Debug, Deserialize)]
pub struct HealingEvent {
    #[serde(rename = "targetID")]
    pub target_id: i64,
    pub amount: i64,
    pub overheal: Option<i64>,
}
