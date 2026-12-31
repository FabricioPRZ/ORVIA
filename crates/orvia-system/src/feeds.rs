//! Noticias y resultados para los widgets, sin cuentas ni claves. Las noticias son los titulares RSS de
//! Google Noticias. Los partidos vienen del marcador público de ESPN, que no está documentado y puede
//! cambiar: por eso cada dato que falte se salta en vez de fallar.
use serde::Serialize;
use serde_json::Value;
use std::{io, time::Duration};
use time::{Date, OffsetDateTime};

const NEWS: &str = "https://news.google.com/rss/search";
const SPORTS: &str = "https://site.api.espn.com/apis/site/v2/sports";
const HEADLINES: usize = 5;
/// Cada marcador trae todos los partidos de su liga en esos días.
const MAX_BYTES: u64 = 24 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Headline {
    pub title: String,
    pub source: String,
    /// Fecha tal como llega (RFC 2822).
    pub date: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Club {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Side {
    pub id: String,
    pub name: String,
    pub logo: Option<String>,
    pub score: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum When {
    Before,
    Live,
    Over,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Game {
    /// Fecha ISO 8601.
    pub date: String,
    pub when: When,
    /// Reloj del partido mientras se juega.
    pub clock: String,
    pub home: Side,
    pub away: Side,
}

fn get(url: &str, query: &[(&str, &str)]) -> io::Result<String> {
    let mut request = ureq::get(url).header("User-Agent", "ORVIA");
    for (key, value) in query {
        request = request.query(key, value);
    }
    let request = request.config().timeout_global(Some(Duration::from_secs(20))).build();
    let mut response = request.call().map_err(io::Error::other)?;
    response.body_mut().with_config().limit(MAX_BYTES).read_to_string().map_err(io::Error::other)
}

fn json(url: &str, query: &[(&str, &str)]) -> io::Result<Value> {
    Ok(serde_json::from_str(&get(url, query)?)?)
}

/// Titulares recientes de un tema.
pub fn news(topic: &str) -> io::Result<Vec<Headline>> {
    let recent = format!("{topic} when:3d");
    let query = [("q", recent.as_str()), ("hl", "es-419"), ("gl", "MX"), ("ceid", "MX:es-419")];
    headlines(&get(NEWS, &query)?)
}

fn headlines(rss: &str) -> io::Result<Vec<Headline>> {
    let doc = roxmltree::Document::parse(rss).map_err(io::Error::other)?;
    let items = doc.descendants().filter(|n| n.has_tag_name("item"));
    let read = |item: roxmltree::Node| {
        let text = |name| item.children().find(|n| n.has_tag_name(name)).and_then(|n| n.text()).unwrap_or("").trim();
        let source = text("source");
        // El título repite el medio al final
        let title = text("title").strip_suffix(source).map_or(text("title"), |t| t.trim_end_matches([' ', '-']));
        (!title.is_empty()).then(|| Headline { title: title.into(), source: source.into(), date: text("pubDate").into() })
    };
    Ok(items.filter_map(read).take(HEADLINES).collect())
}

/// Equipos de una liga, por orden alfabético. `league` debe ser una de `orvia_core::LEAGUES`.
pub fn clubs(league: &str) -> io::Result<Vec<Club>> {
    let mut list = read_clubs(&json(&format!("{SPORTS}/{league}/teams"), &[("limit", "1000")])?);
    list.sort_by_key(|c| c.name.to_lowercase());
    Ok(list)
}

fn text(value: &Value) -> Option<String> {
    value.as_str().filter(|t| !t.is_empty()).map(Into::into)
}

fn read_clubs(data: &Value) -> Vec<Club> {
    let teams = data["sports"][0]["leagues"][0]["teams"].as_array();
    let read = |t: &Value| Some(Club { id: text(&t["team"]["id"])?, name: text(&t["team"]["displayName"])? });
    teams.into_iter().flatten().filter_map(read).collect()
}

/// Partidos de una liga alrededor de hoy.
pub fn games(league: &str) -> io::Result<Vec<Game>> {
    let url = format!("{SPORTS}/{league}/scoreboard");
    let mut games = Vec::new();
    for month in months(OffsetDateTime::now_utc().date()) {
        games.extend(read_games(&json(&url, &[("dates", &month), ("limit", "500")])?));
    }
    Ok(games)
}

/// Los meses que cubren desde hace ocho días hasta dentro de diez. El servicio
/// rechaza los rangos de fechas, pero acepta un mes completo.
fn months(today: Date) -> Vec<String> {
    let around = [today.checked_sub(time::Duration::days(8)), Some(today), today.checked_add(time::Duration::days(10))];
    let mut months: Vec<_> =
        around.into_iter().flatten().map(|d| format!("{:04}{:02}", d.year(), u8::from(d.month()))).collect();
    months.dedup();
    months
}

fn read_games(data: &Value) -> Vec<Game> {
    let read = |event: &Value| {
        let match_ = &event["competitions"][0];
        let status = if match_["status"].is_object() { &match_["status"] } else { &event["status"] };
        let when = match status["type"]["state"].as_str()? {
            "pre" => When::Before,
            "in" => When::Live,
            _ => When::Over,
        };
        let side = |place: &str| {
            let c = match_["competitors"].as_array()?.iter().find(|c| c["homeAway"] == place)?;
            let team = &c["team"];
            Some(Side {
                id: text(&team["id"])?,
                name: text(&team["shortDisplayName"]).or_else(|| text(&team["displayName"]))?,
                logo: text(&team["logo"]).filter(|l| l.starts_with("https://")),
                score: text(&c["score"]).filter(|_| when != When::Before),
            })
        };
        Some(Game {
            date: text(&event["date"])?,
            when,
            clock: text(&status["type"]["shortDetail"]).or_else(|| text(&status["displayClock"])).unwrap_or_default(),
            home: side("home")?,
            away: side("away")?,
        })
    };
    data["events"].as_array().into_iter().flatten().filter_map(read).collect()
}

/// Lo que interesa de un equipo: si está jugando, ese partido; si no, el último y el siguiente.
pub fn of_team(games: &[Game], id: &str) -> Vec<Game> {
    let mut mine: Vec<_> = games.iter().filter(|g| g.home.id == id || g.away.id == id).collect();
    mine.sort_by(|a, b| a.date.cmp(&b.date));
    if let Some(live) = mine.iter().find(|g| g.when == When::Live) {
        return vec![(*live).clone()];
    }
    let last = mine.iter().rfind(|g| g.when == When::Over);
    let next = mine.iter().find(|g| g.when == When::Before);
    last.into_iter().chain(next).map(|g| (*g).clone()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn reads_headlines() {
        let rss = r#"<?xml version="1.0"?><rss><channel><title>x</title>
            <item><title>Gana el A &amp; B - El Diario</title><pubDate>Thu, 31 Dec 2026 10:00:00 GMT</pubDate>
            <source url="https://e.com">El Diario</source></item>
            <item><title></title></item><item><title>Sin medio</title></item></channel></rss>"#;
        let list = headlines(rss).unwrap();
        assert_eq!((list[0].title.as_str(), list[0].source.as_str()), ("Gana el A & B", "El Diario"));
        assert_eq!((list.len(), list[1].title.as_str()), (2, "Sin medio"));
        assert!(headlines("<html>").is_err());
    }

    fn event(day: u8, state: &str, home: &str, away: &str) -> Value {
        let side = |place, id| json!({ "homeAway": place, "score": "2", "team": { "id": id, "displayName": id, "logo": "https://e.com/a.png" } });
        json!({
            "date": format!("2026-12-{day:02}T01:00Z"),
            "competitions": [{
                "competitors": [side("away", away), side("home", home)],
                "status": { "type": { "state": state, "shortDetail": "45'" } }
            }]
        })
    }

    #[test]
    fn picks_the_games_of_a_team() {
        let events = [event(9, "pre", "1", "2"), event(3, "post", "2", "1"), event(5, "post", "1", "3"),
            event(20, "pre", "1", "4"), event(6, "in", "8", "9"), json!({ "date": "x" })];
        let games = read_games(&json!({ "events": events }));
        assert_eq!(games.len(), 5);
        let mine = of_team(&games, "1");
        let days: Vec<_> = mine.iter().map(|g| &g.date[8..10]).collect();
        assert_eq!(days, ["05", "09"]);
        assert_eq!((mine[0].home.score.as_deref(), mine[1].home.score.as_deref()), (Some("2"), None));
        assert_eq!(of_team(&games, "9")[0].when, When::Live);
        assert!(of_team(&games, "77").is_empty() && read_games(&json!({})).is_empty());
    }

    #[test]
    fn asks_for_whole_months() {
        let on = |month, day| months(Date::from_calendar_date(2026, month, day).unwrap());
        assert_eq!(on(time::Month::December, 31), ["202612", "202701"]);
        assert_eq!(on(time::Month::July, 15), ["202607"]);
        assert_eq!(on(time::Month::March, 2), ["202602", "202603"]);
    }

    #[test]
    fn reads_clubs() {
        let team = json!({ "team": { "id": "227", "displayName": "América" } });
        let data = json!({ "sports": [{ "leagues": [{ "teams": [team, {}] }] }] });
        assert_eq!(super::read_clubs(&data), [Club { id: "227".into(), name: "América".into() }]);
    }

    /// Con los servicios de verdad: `cargo test -- --ignored`.
    #[test]
    #[ignore = "necesita internet"]
    fn asks_the_real_services() {
        assert!(!news("tecnología").unwrap().is_empty());
        for (league, ..) in orvia_core::LEAGUES {
            let (clubs, games) = (clubs(league), games(league));
            println!("{league}: {:?} equipos, {:?} partidos", clubs.as_ref().map(Vec::len), games.as_ref().map(Vec::len));
            assert!(!clubs.unwrap().is_empty() && games.is_ok());
        }
    }
}
