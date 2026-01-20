pub mod analyze;
pub mod healing;
mod reports;

use crate::report_fights::ReportFightsReportDataReportFights;
use graphql_client::reqwest::post_graphql;
pub use reports::*;
use reqwest::{Client, redirect};
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone)]
pub struct Fight {
    pub id: i64,
    pub name: String,
    pub encounter_id: i64,
    pub difficulty: i64,
    pub start_time: f64,
    pub end_time: f64,
}

impl PartialEq<Self> for Fight {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

impl Eq for Fight {}

impl PartialOrd<Self> for Fight {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Fight {
    fn cmp(&self, other: &Self) -> Ordering {
        match self.difficulty.cmp(&other.difficulty) {
            Ordering::Equal => match self.encounter_id.cmp(&other.encounter_id) {
                Ordering::Equal => self.id.cmp(&other.id),
                o => o,
            },
            o => o,
        }
    }
}

pub async fn get_fights(code: String) -> (Vec<Fight>, HashMap<i64, String>) {
    let warcraftlogs_token =
        std::env::var("WARCRAFTLOGS_TOKEN").expect("Expected a token in the environment");
    let http_client = reqwest::ClientBuilder::new()
        .redirect(redirect::Policy::none())
        .user_agent("mythic-power/0.0.1")
        .default_headers(
            std::iter::once((
                reqwest::header::AUTHORIZATION,
                reqwest::header::HeaderValue::from_str(&format!("Bearer {}", warcraftlogs_token))
                    .unwrap(),
            ))
            .collect(),
        )
        .build()
        .expect("Failed to build http client");

    let fights_variables = report_fights::Variables { code };

    let fights = post_graphql::<ReportFights, _>(
        &http_client,
        "https://www.warcraftlogs.com/api/v2/client",
        fights_variables,
    )
    .await
    .unwrap()
    .data
    .unwrap()
    .report_data
    .unwrap()
    .report
    .unwrap()
    .fights
    .unwrap()
    .into_iter()
    .flatten()
    .collect::<Vec<_>>();

    let encounter_names = get_encounter_names(&fights, &http_client).await;
    let mut fights = fights
        .into_iter()
        .map(|f| Fight {
            id: f.id,
            name: encounter_names
                .get(&f.encounter_id)
                .cloned()
                .unwrap_or_else(|| "N/A".to_string()),
            encounter_id: f.encounter_id,
            difficulty: f.difficulty.unwrap_or_default(),
            start_time: f.start_time,
            end_time: f.end_time,
        })
        .collect::<Vec<_>>();

    fights.sort_unstable();

    (fights, encounter_names)
}

pub async fn get_encounter_names(
    fights: &[ReportFightsReportDataReportFights],
    client: &Client,
) -> HashMap<i64, String> {
    let mut names = HashMap::new();
    let encounter_ids = fights
        .iter()
        .map(|f| f.encounter_id)
        .collect::<HashSet<i64>>();
    for fight in encounter_ids {
        if !names.contains_key(&fight) {
            if fight == 0 {
                names.insert(fight, "Trash".to_string());
                continue;
            }
            let encounter_variables = encounter_name::Variables { id: fight };
            if let Ok(encounter) = post_graphql::<EncounterName, _>(
                client,
                "https://www.warcraftlogs.com/api/v2/client",
                encounter_variables,
            )
            .await
                && let Some(data) = encounter.data
                && let Some(world_data) = data.world_data
                && let Some(encounter) = world_data.encounter
            {
                names.insert(fight, encounter.name);
            }
        }
    }
    names
}
