use crate::healing::{HealingEvent, HealingEvents, healing_events};
use crate::{
    Fight, PlayerDetails, PlayerDetailsData, ReportTableData, ReportTableDataEntry, ReportTables,
    report_tables,
};
use futures::future;
use graphql_client::reqwest::post_graphql;
use reqwest::redirect;
use std::collections::HashMap;

#[derive(Debug, Clone)]
pub struct Scores {
    pub totals: Totals,
    pub damage_taken: Totals,
    pub damage_done: Totals,
    pub healing_done: Totals,
    pub consumables: Totals,
}

#[derive(Debug, Clone)]
pub struct Totals {
    pub dps: Vec<(String, f64)>,
    pub heals: Vec<(String, f64)>,
    pub tanks: Vec<(String, f64)>,
    pub totals: HashMap<String, f64>,
}

static HEALING_ABILITIES: [f64; 3] = [452930.0, 1238009.0, 6262.0];

pub async fn analyze(code: String, fights: Vec<Fight>) -> Scores {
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

    let fights_ids = fights.iter().map(|f| f.id).collect::<Vec<_>>();

    let report_table_vars = report_tables::Variables {
        code: code.clone(),
        fights: fights_ids.clone(),
        wipe_cutoff: 0,
    };

    let report_table_response = post_graphql::<ReportTables, _>(
        &http_client,
        "https://www.warcraftlogs.com/api/v2/client",
        report_table_vars,
    )
    .await
    .unwrap()
    .data
    .unwrap();

    let tables = report_table_response.report_data.unwrap();

    let damage_done_entries = serde_json::from_value::<ReportTableData>(
        tables
            .damage_done
            .unwrap()
            .table
            .unwrap()
            .remove("data")
            .unwrap(),
    )
    .unwrap();
    let damage_taken_entries = serde_json::from_value::<ReportTableData>(
        tables
            .damage_taken
            .unwrap()
            .table
            .unwrap()
            .remove("data")
            .unwrap(),
    )
    .unwrap();
    let healing_done_entries = serde_json::from_value::<ReportTableData>(
        tables
            .healing_done
            .unwrap()
            .table
            .unwrap()
            .remove("data")
            .unwrap(),
    )
    .unwrap();

    // let deaths_entries = serde_json::from_value::<ReportTableData>(
    //     tables
    //         .deaths
    //         .unwrap()
    //         .table
    //         .unwrap()
    //         .remove("data")
    //         .unwrap(),
    // )
    // .unwrap();

    let player_details = serde_json::from_value::<PlayerDetailsData>(
        tables
            .players
            .unwrap()
            .player_details
            .unwrap()
            .remove("data")
            .unwrap(),
    )
    .unwrap();

    let max_consumables = calculate_consumable_count(&fights);
    let max_warlock_consumables = calculate_warlock_consumable_count(&fights);

    let healing_events = HEALING_ABILITIES
        .into_iter()
        .map(|ability| {
            let healing_event_options = healing_events::Variables {
                code: code.clone(),
                ability,
                fight_i_ds: fights_ids.clone(),
            };
            post_graphql::<HealingEvents, _>(
                &http_client,
                "https://www.warcraftlogs.com/api/v2/client",
                healing_event_options,
            )
        })
        .collect::<Vec<_>>();

    let healing_events = future::join_all(healing_events)
        .await
        .into_iter()
        .flat_map(|result| {
            serde_json::from_value::<Vec<HealingEvent>>(
                result
                    .unwrap()
                    .data
                    .unwrap()
                    .report_data
                    .unwrap()
                    .report
                    .unwrap()
                    .events
                    .unwrap()
                    .data
                    .unwrap(),
            )
            .unwrap()
        })
        .collect::<Vec<_>>();

    let details = &player_details.player_details;
    let mut consumables = details
        .tanks
        .iter()
        .chain(details.dps.iter())
        .chain(details.healers.iter())
        .map(|p| {
            (
                p.name.clone(),
                if p.class == "Warlock" {
                    max_warlock_consumables as f64
                } else {
                    max_consumables as f64
                },
            )
        })
        .collect::<HashMap<_, _>>();

    get_consumable_scores(
        &healing_events,
        &player_details.player_details,
        max_consumables,
        max_warlock_consumables,
        &mut consumables,
    );

    let mut damage_done = HashMap::new();
    let mut damage_taken = HashMap::new();
    let mut healing_done = HashMap::new();

    get_damage_done_scores(
        &damage_done_entries.entries,
        &player_details.player_details,
        &mut damage_done,
    );
    get_damage_taken_scores(
        &damage_taken_entries.entries,
        &player_details.player_details,
        &mut damage_taken,
    );
    get_healing_done_scores(
        &healing_done_entries.entries,
        &player_details.player_details,
        &mut healing_done,
    );

    let scores = damage_done
        .iter()
        .chain(damage_taken.iter())
        .chain(healing_done.iter())
        .chain(consumables.iter())
        .fold(HashMap::new(), |mut acc, (name, score)| {
            *acc.entry(name.clone()).or_insert(0.0) += score;
            acc
        });

    let totals = generate_totals(scores, &player_details);
    let damage_taken = generate_totals(damage_taken, &player_details);
    let damage_done = generate_totals(damage_done, &player_details);
    let healing_done = generate_totals(healing_done, &player_details);
    let consumables = generate_totals(consumables, &player_details);

    Scores {
        totals,
        damage_taken,
        damage_done,
        healing_done,
        consumables,
    }
}

fn generate_totals(scores: HashMap<String, f64>, player_details: &PlayerDetailsData) -> Totals {
    let mut dps_scores = normalize_scores(&scores, player_details, Role::Dps)
        .into_iter()
        .collect::<Vec<_>>();
    dps_scores.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());

    let mut healer_scores = normalize_scores(&scores, player_details, Role::Healer)
        .into_iter()
        .collect::<Vec<_>>();
    healer_scores.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());

    let mut tank_scores = normalize_scores(&scores, player_details, Role::Tank)
        .into_iter()
        .collect::<Vec<_>>();
    tank_scores.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());

    Totals {
        dps: dps_scores,
        heals: healer_scores,
        tanks: tank_scores,
        totals: scores,
    }
}

struct Weights {
    healer: WeightValues,
    dps: WeightValues,
    tank: WeightValues,
}

struct WeightValues {
    damage_done: f64,
    healing_done: f64,
    damage_taken: f64,
}

const HEALER_WEIGHTS: WeightValues = WeightValues {
    damage_done: 0.10,
    healing_done: 0.70,
    damage_taken: 0.20,
};

const DPS_WEIGHTS: WeightValues = WeightValues {
    damage_done: 0.70,
    healing_done: 0.10,
    damage_taken: 0.20,
};

const TANK_WEIGHTS: WeightValues = WeightValues {
    damage_done: 0.30,
    healing_done: 0.30,
    damage_taken: 0.40,
};

const WEIGHTS: Weights = Weights {
    healer: HEALER_WEIGHTS,
    dps: DPS_WEIGHTS,
    tank: TANK_WEIGHTS,
};

fn get_damage_done_scores(
    entries: &[ReportTableDataEntry],
    players: &PlayerDetails,
    scores: &mut HashMap<String, f64>,
) {
    let total = entries.iter().map(|e| e.total).sum::<u64>();

    for entry in entries {
        let weight = if players.tanks.iter().any(|p| p.id == entry.id) {
            WEIGHTS.tank.damage_done
        } else if players.dps.iter().any(|p| p.id == entry.id) {
            WEIGHTS.dps.damage_done
        } else if players.healers.iter().any(|p| p.id == entry.id) {
            WEIGHTS.healer.damage_done
        } else {
            0.0
        };
        *scores.entry(entry.name.clone()).or_insert(0.0) +=
            ((entry.total as f64 * 100.0) / total as f64) * weight;
    }
}

fn get_healing_done_scores(
    entries: &[ReportTableDataEntry],
    players: &PlayerDetails,
    scores: &mut HashMap<String, f64>,
) {
    let total = entries.iter().map(|e| e.total).sum::<u64>();

    for entry in entries {
        let weight = if players.tanks.iter().any(|p| p.id == entry.id) {
            WEIGHTS.tank.healing_done
        } else if players.dps.iter().any(|p| p.id == entry.id) {
            WEIGHTS.dps.healing_done
        } else if players.healers.iter().any(|p| p.id == entry.id) {
            WEIGHTS.healer.healing_done
        } else {
            0.0
        };
        *scores.entry(entry.name.clone()).or_insert(0.0) +=
            ((entry.total as f64 * 100.0) / total as f64) * weight;
    }
}

fn get_damage_taken_scores(
    entries: &[ReportTableDataEntry],
    players: &PlayerDetails,
    scores: &mut HashMap<String, f64>,
) {
    let total = entries.iter().map(|e| e.total).sum::<u64>();

    for entry in entries {
        let weight = if players.tanks.iter().any(|p| p.id == entry.id) {
            WEIGHTS.tank.damage_taken
        } else if players.dps.iter().any(|p| p.id == entry.id) {
            WEIGHTS.dps.damage_taken
        } else if players.healers.iter().any(|p| p.id == entry.id) {
            WEIGHTS.healer.damage_taken
        } else {
            0.0
        };
        *scores.entry(entry.name.clone()).or_insert(0.0) +=
            (100.0 - ((entry.total as f64 * 100.0) / total as f64)) * weight;
    }
}

fn get_consumable_scores(
    entries: &[HealingEvent],
    players: &PlayerDetails,
    max_consumables: usize,
    max_warlock_consumables: usize,
    scores: &mut HashMap<String, f64>,
) {
    for entry in entries {
        let player = players
            .tanks
            .iter()
            .chain(players.dps.iter())
            .chain(players.healers.iter())
            .find(|p| p.id == entry.target_id)
            .unwrap();
        let amount = entry.amount as f64;
        let overheal = entry.overheal.unwrap_or(0) as f64;
        let total = amount + overheal;
        *scores.entry(player.name.clone()).or_insert(0.0) -= amount / total;
    }

    scores.iter_mut().for_each(|(name, score)| {
        let count = if players
            .dps
            .iter()
            .find(|p| &p.name == name)
            .map(|p| p.class == "Warlock")
            .unwrap_or_default()
        {
            max_warlock_consumables as f64
        } else {
            max_consumables as f64
        };
        *score = (count - *score) / count;
    })
}

enum Role {
    Healer,
    Dps,
    Tank,
}

fn normalize_scores(
    scores: &HashMap<String, f64>,
    players: &PlayerDetailsData,
    role: Role,
) -> HashMap<String, f64> {
    let scores = match role {
        Role::Healer => scores
            .clone()
            .into_iter()
            .filter(|(name, _)| {
                players
                    .player_details
                    .healers
                    .iter()
                    .any(|p| &p.name == name)
            })
            .collect::<Vec<_>>(),
        Role::Dps => scores
            .clone()
            .into_iter()
            .filter(|(name, _)| players.player_details.dps.iter().any(|p| &p.name == name))
            .collect::<Vec<_>>(),
        Role::Tank => scores
            .clone()
            .into_iter()
            .filter(|(name, _)| players.player_details.tanks.iter().any(|p| &p.name == name))
            .collect::<Vec<_>>(),
    };

    let max = scores
        .iter()
        .max_by(|a, b| a.1.partial_cmp(&b.1).unwrap())
        .unwrap()
        .1
        .max(f64::EPSILON);

    scores
        .into_iter()
        .map(|(name, score)| (name, score / max * 100.0))
        .collect::<HashMap<String, f64>>()
}

fn calculate_consumable_count(fights: &[Fight]) -> usize {
    fights.iter().fold(0, |acc, f| {
        let minutes = ((f.end_time - f.start_time) / 1000.0 / 60.0).floor() as usize;
        acc + 1 + (minutes / 5 + 1)
    })
}

fn calculate_warlock_consumable_count(fights: &[Fight]) -> usize {
    fights.iter().fold(0, |acc, f| {
        let minutes = ((f.end_time - f.start_time) / 1000.0 / 60.0).floor() as usize;
        acc + (minutes / 5 + 1) + minutes
    })
}
