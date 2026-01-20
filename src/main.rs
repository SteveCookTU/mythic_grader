use dotenv::dotenv;
use iced::widget::{button, center, column, container, grid, row, scrollable, text, text_input};
use iced::{Center, Element, Fill, Shrink, Task};
use itertools::Itertools;
use mythic_grader::analyze::{Scores, analyze};
use mythic_grader::{Fight, get_fights};
use std::collections::{HashMap, HashSet};

pub fn main() -> iced::Result {
    dotenv().ok();
    iced::application(MythicGrader::new, MythicGrader::update, MythicGrader::view)
        .title("Mythic Grader")
        .run()
}

enum MythicGrader {
    EnterCode(String),
    LoadingFights(String),
    SelectFights {
        code: String,
        fights: Vec<Fight>,
        names: HashMap<i64, String>,
        selected: HashSet<i64>,
    },
    LoadingAnalysis,
    Analysis {
        tab: AnalysisTab,
        scores: Box<Scores>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnalysisTab {
    Totals,
    DamageTaken,
    DamageDone,
    HealingDone,
    HealingConsumes,
}

#[derive(Debug, Clone)]
pub enum Message {
    CodeChanged(String),
    CodeEntered,
    FightsLoaded {
        code: String,
        fights: Vec<Fight>,
        names: HashMap<i64, String>,
    },
    SelectedFight(i64),
    SelectAll(i64, i64),
    FightsSelected {
        code: String,
        selected: Vec<Fight>,
    },
    AnalysisComplete {
        scores: Box<Scores>,
    },
    Home,
    TabChanged(AnalysisTab),
}

impl MythicGrader {
    fn new() -> Self {
        Self::EnterCode(String::new())
    }

    fn update(&mut self, msg: Message) -> Task<Message> {
        match msg {
            Message::Home => {
                *self = MythicGrader::new();
                Task::none()
            }
            Message::CodeChanged(code) => match self {
                MythicGrader::EnterCode(c2) => {
                    *c2 = code;
                    Task::none()
                }
                _ => unreachable!(),
            },
            Message::CodeEntered => {
                let code = match self {
                    MythicGrader::EnterCode(c) => c.clone(),
                    _ => unreachable!(),
                };
                *self = MythicGrader::LoadingFights(code.clone());
                Task::perform(get_fights(code.clone()), |f| Message::FightsLoaded {
                    code,
                    fights: f.0,
                    names: f.1,
                })
            }
            Message::FightsLoaded {
                code,
                fights,
                names,
            } => {
                *self = MythicGrader::SelectFights {
                    code,
                    fights,
                    names,
                    selected: HashSet::new(),
                };
                Task::none()
            }
            Message::SelectedFight(f) => match self {
                MythicGrader::SelectFights { selected, .. } => {
                    if !selected.insert(f) {
                        selected.remove(&f);
                    }
                    Task::none()
                }
                _ => unreachable!(),
            },
            Message::SelectAll(enc, diff) => match self {
                MythicGrader::SelectFights {
                    fights, selected, ..
                } => {
                    selected.extend(
                        fights
                            .iter()
                            .filter(|f| f.encounter_id == enc && f.difficulty == diff)
                            .map(|f| f.id),
                    );
                    Task::none()
                }
                _ => unreachable!(),
            },
            Message::FightsSelected { code, selected } => {
                *self = MythicGrader::LoadingAnalysis;
                Task::perform(analyze(code.clone(), selected), |f| {
                    Message::AnalysisComplete {
                        scores: Box::new(f),
                    }
                })
            }
            Message::AnalysisComplete { scores } => {
                *self = MythicGrader::Analysis {
                    scores,
                    tab: AnalysisTab::Totals,
                };
                Task::none()
            }
            Message::TabChanged(new_t) => match self {
                MythicGrader::Analysis { tab, .. } => {
                    *tab = new_t;
                    Task::none()
                }
                _ => unreachable!(),
            },
        }
    }

    fn view(&self) -> Element<'_, Message> {
        match self {
            MythicGrader::EnterCode(code) => {
                let input = text_input("Report Code", code)
                    .id("code_input")
                    .on_input(Message::CodeChanged)
                    .on_submit(Message::CodeEntered)
                    .padding(10)
                    .align_x(Center);
                center(input).padding(50).into()
            }
            MythicGrader::LoadingFights(code) => {
                center(text(format!("Loading fights for {}", code)))
                    .padding(10)
                    .into()
            }
            MythicGrader::SelectFights {
                fights,
                names,
                selected,
                code,
            } => {
                let mut col = column![];
                for (diff, fights) in &fights.iter().chunk_by(|f| f.difficulty) {
                    for (enc, fights) in &fights.chunk_by(|f| f.encounter_id) {
                        col = col.push(
                            text(format!(
                                "Diff {} - Encounter: {}",
                                diff,
                                names.get(&enc).cloned().unwrap_or("N/A".to_string())
                            ))
                            .size(40),
                        );
                        col = col.push(
                            button(text("Select All").width(Fill).center())
                                .on_press(Message::SelectAll(enc, diff)),
                        );
                        let fights = fights.map(|f| {
                            let mut contents = button(text(format!("Fight {}", f.id)))
                                .style(button::secondary)
                                .height(Shrink)
                                .width(Shrink)
                                .on_press(Message::SelectedFight(f.id))
                                .padding(10);

                            if selected.contains(&f.id) {
                                contents = contents.style(button::success)
                            }

                            contents.into()
                        });
                        col = col.push(grid(fights).height(Shrink).spacing(10).columns(5));
                    }
                }

                col = col.push(
                    button(text("Submit").width(Fill).center()).on_press(Message::FightsSelected {
                        code: code.clone(),
                        selected: fights
                            .iter()
                            .filter(|f| selected.contains(&f.id))
                            .cloned()
                            .collect::<Vec<_>>(),
                    }),
                );
                col = col.push(button(text("Home").width(Fill).center()).on_press(Message::Home));

                scrollable(col.padding(20).spacing(10)).into()
            }
            MythicGrader::LoadingAnalysis => center(text("Loading analysis")).padding(10).into(),
            MythicGrader::Analysis { scores, tab } => {
                let totals = match tab {
                    AnalysisTab::Totals => &scores.totals,
                    AnalysisTab::DamageTaken => &scores.damage_taken,
                    AnalysisTab::DamageDone => &scores.damage_done,
                    AnalysisTab::HealingDone => &scores.healing_done,
                    AnalysisTab::HealingConsumes => &scores.consumables,
                };

                let tanks = column(totals.tanks.iter().map(|(name, score)| {
                    text(format!(
                        "{}: {:.2} ({:.3})",
                        name,
                        score,
                        totals.totals.get(name).unwrap()
                    ))
                    .into()
                }));
                let healers = column(totals.heals.iter().map(|(name, score)| {
                    text(format!(
                        "{}: {:.2} ({:.3})",
                        name,
                        score,
                        totals.totals.get(name).unwrap()
                    ))
                    .into()
                }));
                let dps = column(totals.dps.iter().map(|(name, score)| {
                    text(format!(
                        "{}: {:.2} ({:.3})",
                        name,
                        score,
                        totals.totals.get(name).unwrap()
                    ))
                    .into()
                }));
                let tabs = container(
                    row![
                        button(text("Total").width(150).center())
                            .on_press(Message::TabChanged(AnalysisTab::Totals))
                            .style(move |t, s| if tab == &AnalysisTab::Totals {
                                button::primary(t, s)
                            } else {
                                button::secondary(t, s)
                            }),
                        button(text("Damage Done").width(150).center())
                            .on_press(Message::TabChanged(AnalysisTab::DamageDone))
                            .style(move |t, s| if tab == &AnalysisTab::DamageDone {
                                button::primary(t, s)
                            } else {
                                button::secondary(t, s)
                            }),
                        button(text("Healing Done").width(150).center())
                            .on_press(Message::TabChanged(AnalysisTab::HealingDone))
                            .style(move |t, s| if tab == &AnalysisTab::HealingDone {
                                button::primary(t, s)
                            } else {
                                button::secondary(t, s)
                            }),
                        button(text("Damage Taken").width(150).center())
                            .on_press(Message::TabChanged(AnalysisTab::DamageTaken))
                            .style(move |t, s| if tab == &AnalysisTab::DamageTaken {
                                button::primary(t, s)
                            } else {
                                button::secondary(t, s)
                            }),
                        button(text("Consumables").width(150).center())
                            .on_press(Message::TabChanged(AnalysisTab::HealingConsumes))
                            .style(move |t, s| if tab == &AnalysisTab::HealingConsumes {
                                button::primary(t, s)
                            } else {
                                button::secondary(t, s)
                            }),
                    ]
                    .spacing(50),
                )
                .align_x(Center)
                .width(Fill);
                container(
                    column![
                        tabs,
                        container(row![tanks, healers, dps].spacing(50)).center_x(Fill),
                        button(text("Home").width(Fill).center())
                            .on_press(Message::Home)
                            .width(Fill)
                    ]
                    .spacing(10),
                )
                .padding(10)
                .into()
            }
        }
    }
}
