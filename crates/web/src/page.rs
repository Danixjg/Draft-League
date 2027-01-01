//! One open page: the data, the draft, and an answer to every request.

use crate::SiteData;
use champions::Champions;
use core_model::{GameRecord, Role, Side};
use draft_engine::DraftModel;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use views::models::{ModelStatus, Models};
use views::sandbox::Sandbox;
use views::scout::{self, GamesStatus, ScoutFilter};
use views::team_view::TeamRef;
use views::{icons, metrics, replay, saved_draft};

/// The desktop app's commands, as its interface sends them (`ui/src/lib/bindings.ts`),
/// and `restore`.
#[derive(Deserialize)]
#[serde(
    tag = "command",
    content = "args",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
enum Command {
    AppInfo {},
    IconIndex {},
    IconSheets {},
    ModelStatus {},
    ReplayIndex {},
    ReplaySeries {
        series: String,
        team: String,
    },
    ScoutIndex {},
    ScoutTeam {
        team: String,
        filter: ScoutFilter,
    },
    DraftSuggest {
        role: Option<Role>,
    },
    DraftApply {
        champion: String,
    },
    DraftSkipBan {},
    DraftUndo {},
    DraftArrange {
        our_side: Side,
        we_draft_first: bool,
    },
    DraftReset {},
    DraftSeriesStart {
        best_of: u8,
        scrim: bool,
    },
    DraftSeriesNext {
        we_won: Option<bool>,
    },
    DraftSeriesEnd {},
    DraftSetUs {
        team: TeamRef,
    },
    DraftSetOpponent {
        team: Option<TeamRef>,
    },
    /// Go on with the draft an earlier visit kept.
    Restore {
        saved: String,
    },
}

#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
enum Reply {
    Ok(Value),
    Error(String),
}

#[derive(Serialize)]
struct Message {
    #[serde(flatten)]
    reply: Reply,
    /// The draft, when it changed, for the browser to keep.
    #[serde(skip_serializing_if = "Option::is_none")]
    saved: Option<String>,
}

impl Message {
    fn json(result: Result<Value, String>, saved: Option<String>) -> Vec<u8> {
        let reply = result.map_or_else(Reply::Error, Reply::Ok);
        serde_json::to_vec(&Self { reply, saved }).unwrap_or_default()
    }
}

/// Empty until [`Page::open`].
#[derive(Default)]
pub struct Page {
    open: Option<Open>,
}

impl Page {
    /// Load the site's data file. The reply is JSON, `{"ok": null}` or `{"error": "…"}`.
    pub fn open(&mut self, site: &[u8]) -> Vec<u8> {
        let opened = SiteData::from_bytes(site).and_then(Open::new);
        let result = opened.map(|open| {
            self.open = Some(open);
            Value::Null
        });
        Message::json(result, None)
    }

    /// Answer a request, `{"command": "draft_apply", "args": {"champion": "Ahri"}}`. The
    /// reply is `{"ok": …}` or `{"error": "…"}`, with `"saved"` when the draft changed.
    pub fn respond(&mut self, request: &[u8]) -> Vec<u8> {
        let Some(open) = &mut self.open else {
            return Message::json(Err("the match data isn't loaded".into()), None);
        };
        let command = match serde_json::from_slice(request) {
            Ok(command) => command,
            Err(e) => return Message::json(Err(e.to_string()), None),
        };
        let before = open.sandbox.clone();
        let result = open.run(command);
        let changed = open.sandbox != before;
        let saved = changed.then(|| saved_draft::to_json(&open.sandbox).ok());
        Message::json(result, saved.flatten())
    }
}

struct Open {
    champions: Champions,
    models: Models,
    model_status: ModelStatus,
    games: Vec<GameRecord>,
    games_status: GamesStatus,
    sandbox: Sandbox,
}

impl Open {
    fn new(site: SiteData) -> Result<Self, String> {
        let champions = Champions::load_bundled().map_err(|e| e.to_string())?;
        let model = DraftModel::from_bytes(&site.model).map_err(|e| e.to_string())?;
        let sandbox = Sandbox {
            // A new page prepares against the team they played last.
            opponent: scout::last_opponent(&site.matches.games, scout::HOME_TEAM),
            ..Sandbox::default()
        };
        Ok(Self {
            champions,
            models: Models::trained(model),
            model_status: ModelStatus {
                path: None,
                problem: None,
                results: metrics::results(&site.metrics),
            },
            // Setup stops at a series it can't read, so none is missing here.
            games_status: site.matches.status(&[]),
            games: site.matches.games,
            sandbox,
        })
    }

    fn run(&mut self, command: Command) -> Result<Value, String> {
        let champions = &self.champions;
        let draft = &mut self.sandbox;
        let mut role = None;
        match command {
            Command::AppInfo {} => return json(&views::app_info(champions)),
            Command::IconIndex {} => return json(&icons::icon_index(champions)),
            Command::IconSheets {} => return json(&icons::online_sheets(champions)),
            Command::ModelStatus {} => return json(&self.model_status),
            Command::ReplayIndex {} => {
                let status = self.games_status.clone();
                return json(&replay::replay_index(&self.games, status, champions));
            }
            Command::ReplaySeries { series, team } => {
                let models = &self.models;
                let shown = replay::replay(&self.games, models, champions, &series, &team);
                return json(&shown?);
            }
            Command::ScoutIndex {} => {
                let status = self.games_status.clone();
                let us = draft.our_team(&self.games);
                let opponent = draft.opponent.as_ref();
                return json(&scout::scout_index(&self.games, status, us, opponent));
            }
            Command::ScoutTeam { team, filter } => {
                return json(&scout::scout_view(&self.games, &team, &filter, champions));
            }
            Command::DraftSuggest { role: only } => role = only,
            Command::DraftApply { champion } => draft.apply(champions, &champion)?,
            Command::DraftSkipBan {} => draft.skip_ban()?,
            Command::DraftUndo {} => {
                draft.undo();
            }
            Command::DraftArrange {
                our_side,
                we_draft_first,
            } => draft.arrange(our_side, we_draft_first)?,
            Command::DraftReset {} => draft.reset(),
            Command::DraftSeriesStart { best_of, scrim } => {
                if scrim {
                    draft.start_scrim(best_of)?;
                } else {
                    draft.start_series(best_of)?;
                }
            }
            Command::DraftSeriesNext { we_won } => draft.next_game(we_won)?,
            Command::DraftSeriesEnd {} => draft.end_series(),
            Command::DraftSetUs { team } => draft.set_us(team)?,
            Command::DraftSetOpponent { team } => draft.set_opponent(team)?,
            Command::Restore { saved } => *draft = saved_draft::from_json(&saved, champions)?,
        }
        let status = &self.games_status;
        json(&draft.view(&self.models, &self.games, status, champions, role))
    }
}

fn json(view: &impl Serialize) -> Result<Value, String> {
    serde_json::to_value(view).map_err(|e| e.to_string())
}
