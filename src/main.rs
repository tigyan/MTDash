mod flows;
use axum::{
    Json, Router,
    extract::{Query, State},
    http::{HeaderMap, StatusCode, Uri},
    response::{IntoResponse, Response},
    routing::get,
};
use reqwest::Client;
use serde_json::{Value as V, json};
use sqlx::{Row, SqlitePool};
use std::{
    collections::HashMap,
    env,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::{
    net::TcpStream,
    time::{Instant, sleep, timeout},
};
#[derive(rust_embed::RustEmbed)]
#[folder = "ui/dist/"]
struct Assets;
async fn asset(uri: Uri) -> Response {
    let path = uri.path().trim_start_matches('/');
    let path = if path.is_empty() { "index.html" } else { path };
    match Assets::get(path) {
        Some(f) => (
            [(
                "content-type",
                mime_guess::from_path(path)
                    .first_or_octet_stream()
                    .to_string(),
            )],
            f.data.into_owned(),
        )
            .into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}
fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64
}
fn strval<'a>(v: &'a V, k: &str) -> &'a str {
    v[k].as_str().unwrap_or_default()
}
fn number(v: &V, k: &str) -> u64 {
    strval(v, k).parse().unwrap_or_default()
}
async fn read(c: &Client, t: &V, path: &str) -> Option<V> {
    request(c, t, path).await.ok().filter(V::is_array)
}
fn failure(e: reqwest::Error) -> &'static str {
    match e.status().map(|s| s.as_u16()) {
        Some(401 | 403) => "auth",
        Some(404) => "path",
        Some(_) => "http",
        None if e.is_timeout() => "timeout",
        None if e.is_decode() => "format",
        _ => "connect",
    }
}
async fn request(c: &Client, t: &V, path: &str) -> Result<V, &'static str> {
    let url = format!("https://{}/rest/{path}", strval(t, "host"));
    c.get(url)
        .basic_auth(
            strval(t, "user"),
            Some(env::var(strval(t, "password_env")).map_err(|_| "auth")?),
        )
        .send()
        .await
        .map_err(failure)?
        .error_for_status()
        .map_err(failure)?
        .json()
        .await
        .map_err(failure)
}
fn rate(prev: u64, next: u64, dt: f64) -> Option<f64> {
    next.checked_sub(prev)
        .filter(|_| dt > 0.)
        .map(|n| n as f64 * 8. / dt / 1e6)
}
#[derive(Default)]
struct Monitor {
    down: bool,
    count: u32,
    previous: Option<(Instant, u64, u64)>,
    clients: V,
}
impl Monitor {
    fn transition(&mut self, ok: bool) -> bool {
        if ok != self.down {
            self.count = 0;
            return false;
        }
        self.count += 1;
        if self.count >= if ok { 2 } else { 3 } {
            self.down = !ok;
            self.count = 0;
            return true;
        }
        false
    }
    async fn sample(&mut self, c: &Client, t: &V, tick: u64) -> Option<V> {
        let start = Instant::now();
        let host = strval(t, "host");
        let mut v = json!({});
        match strval(t, "kind") {
            "router" => {
                let r = match request(c, t, "system/resource").await {
                    Ok(r) => r,
                    Err(issue) => return Some(json!({"issue":issue})),
                };
                let r = r.get(0).unwrap_or(&r);
                if !r["version"].is_string() {
                    return Some(json!({"issue":"format"}));
                }
                v = json!({"model":r["board-name"],"version":r["version"],"cpu":r["cpu-load"],"uptime":r["uptime"],"free":r["free-memory"],"ms":start.elapsed().as_secs_f64()*1000.});
                let extra = async {
                    let interfaces = read(
                        c,
                        t,
                        "interface?.proplist=name,running,rx-byte,tx-byte,rx-error,tx-error",
                    );
                    let clients = async {
                        if !tick.is_multiple_of(6) {
                            return None;
                        }
                        let (leases, arp, wifi) = tokio::join!(
                            read(
                                c,
                                t,
                                "ip/dhcp-server/lease?.proplist=address,mac-address,host-name,status"
                            ),
                            read(c, t, "ip/arp?.proplist=address,mac-address,interface"),
                            read(
                                c,
                                t,
                                "interface/wifi/registration-table?.proplist=mac-address,signal,interface"
                            )
                        );
                        Some(json!({"DHCP":leases,"ARP":arp,"Wi-Fi":wifi}))
                    };
                    tokio::join!(interfaces, clients)
                };
                // Slow optional tables must not turn a successful resource probe into an outage.
                let (list, clients) =
                    tokio::time::timeout_at(start + Duration::from_millis(4500), extra)
                        .await
                        .unwrap_or_default();
                if let Some(clients) = clients {
                    self.clients = clients;
                }
                if let Some(list) = list {
                    if let Some(w) = list.as_array()?.iter().find(|i| i["name"] == t["wan"]) {
                        let (rx, tx) = (number(w, "rx-byte"), number(w, "tx-byte"));
                        let at = Instant::now();
                        if let Some((last, a, b)) = self.previous.replace((at, rx, tx)) {
                            let dt = (at - last).as_secs_f64();
                            v["rx"] = json!(rate(a, rx, dt));
                            v["tx"] = json!(rate(b, tx, dt));
                        }
                    } else {
                        v["issue"] = json!("wan");
                    }
                    v["interfaces"] = list;
                } else {
                    v["issue"] = json!("interfaces");
                }
                v["clients"] = self.clients.clone();
                return Some(v);
            }
            "dns" => {
                tokio::net::lookup_host((host, 443)).await.ok()?.next()?;
            }
            "https" => {
                c.get(format!("https://{host}"))
                    .send()
                    .await
                    .ok()?
                    .error_for_status()
                    .ok()?;
            }
            "tcp" => {
                TcpStream::connect(host).await.ok()?;
            }
            _ => return None,
        }
        v["ms"] = json!(start.elapsed().as_secs_f64() * 1000.);
        Some(v)
    }
}
async fn watch(db: SqlitePool, c: Client, t: V) -> sqlx::Result<()> {
    let name = strval(&t, "name");
    let down = sqlx::query_scalar::<_, bool>(
        "select exists(select 1 from incidents where name=? and finish is null)",
    )
    .bind(name)
    .fetch_one(&db)
    .await?;
    let mut m = Monitor {
        down,
        ..Default::default()
    };
    let interval = t["seconds"].as_u64().unwrap_or(5).clamp(5, 3600);
    let mut timer = tokio::time::interval(Duration::from_secs(interval));
    timer.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let mut first = 0;
    for tick in 0u64.. {
        timer.tick().await;
        let at = now();
        let result = timeout(Duration::from_secs(5), m.sample(&c, &t, tick))
            .await
            .unwrap_or_else(|_| Some(json!({"issue":"timeout"})));
        let mut data = result.unwrap_or(json!({}));
        let ok = data["ms"].is_number();
        let clients = data["clients"].take();
        if m.count == 0 {
            first = at
        }
        let changed = m.transition(ok);
        let mut tx = db.begin().await?;
        sqlx::query("insert into samples values(?,?,?,?,?)")
            .bind(name)
            .bind(at)
            .bind(data["ms"].as_f64())
            .bind(data["rx"].as_f64())
            .bind(data["tx"].as_f64())
            .execute(&mut *tx)
            .await?;
        data["clients"] = clients;
        data["time"] = json!(at);
        data["down"] = json!(m.down);
        data["kind"] = t["kind"].clone();
        data["seconds"] = json!(interval);
        sqlx::query("insert or replace into latest values(?,?)")
            .bind(name)
            .bind(data.to_string())
            .execute(&mut *tx)
            .await?;
        if changed {
            let sql = if m.down {
                "insert into incidents(start,name) values(?,?)"
            } else {
                "update incidents set finish=? where name=? and finish is null"
            };
            sqlx::query(sql)
                .bind(first)
                .bind(name)
                .execute(&mut *tx)
                .await?;
            if env::var("BOT_TOKEN").is_ok() {
                let message = format!(
                    "MTDash · {} · {} · {} UTC",
                    name,
                    if ok {
                        "🟢 Восстановлено"
                    } else {
                        "🔴 Недоступно"
                    },
                    sqlx::query_scalar::<_, String>("select datetime(?,'unixepoch')")
                        .bind(first)
                        .fetch_one(&mut *tx)
                        .await?
                );
                sqlx::query("insert into queue values(?)")
                    .bind(message)
                    .execute(&mut *tx)
                    .await?;
            }
        }
        tx.commit().await?;
    }
    Ok(())
}
async fn notify(db: SqlitePool, c: Client, token: String, chat: String) -> sqlx::Result<()> {
    loop {
        sleep(Duration::from_secs(5)).await;
        if let Some(row) = sqlx::query("select rowid,msg from queue order by rowid limit 1")
            .fetch_optional(&db)
            .await?
        {
            let res = c
                .post(format!("https://api.telegram.org/bot{token}/sendMessage"))
                .json(&json!({"chat_id":chat,"text":row.get::<String,_>(1)}))
                .send()
                .await;
            if res.is_ok_and(|r| r.status().is_success()) {
                sqlx::query("delete from queue where rowid=?")
                    .bind(row.get::<i64, _>(0))
                    .execute(&db)
                    .await?;
            } else {
                sleep(Duration::from_secs(55)).await;
            }
        }
    }
}
#[derive(Clone)]
struct App {
    flows: flows::Cache,
    db: SqlitePool,
    key: Option<String>,
}
async fn dashboard(
    State(app): State<App>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> Result<Json<V>, StatusCode> {
    if let Some(key) = app.key {
        if headers.get("authorization").and_then(|v| v.to_str().ok())
            != Some(&format!("Bearer {key}"))
        {
            return Err(StatusCode::UNAUTHORIZED);
        }
    } else {
        return Ok(Json(json!({"demo":true})));
    }
    if q.contains_key("flows") {
        return Ok(Json(json!({"flows":*app.flows.read().unwrap()})));
    }
    fetch(&app.db, q)
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}
async fn fetch(db: &SqlitePool, q: HashMap<String, String>) -> sqlx::Result<V> {
    let span = q
        .get("span")
        .and_then(|v| v.parse::<i64>().ok())
        .unwrap_or(3600)
        .clamp(300, 2592000);
    let end = q
        .get("end")
        .and_then(|v| v.parse::<i64>().ok())
        .unwrap_or_else(now)
        .clamp(0, now());
    let mut nodes = serde_json::Map::new();
    for r in sqlx::query("select name,data from latest order by name")
        .fetch_all(db)
        .await?
    {
        nodes.insert(r.get(0), serde_json::from_str(r.get(1)).unwrap_or_default());
    }
    let name = q
        .get("name")
        .filter(|s| !s.is_empty())
        .cloned()
        .or_else(|| nodes.keys().next().cloned())
        .unwrap_or_default();
    let history:Vec<_>=sqlx::query("select min(at),avg(ms),avg(rx),avg(tx),count(ms),count(*) from samples where name=? and at between ? and ? group by at/? order by 1").bind(&name).bind(end-span).bind(end).bind((span/720).max(1)).fetch_all(db).await?.iter().map(|r|json!([r.get::<i64,_>(0),r.get::<Option<f64>,_>(1),r.get::<Option<f64>,_>(2),r.get::<Option<f64>,_>(3),r.get::<i64,_>(4),r.get::<i64,_>(5)])).collect();
    let events: Vec<_> =
        sqlx::query("select name,start,finish from incidents order by start desc limit 200")
            .fetch_all(db)
            .await?
            .iter()
            .map(|r| {
                json!([
                    r.get::<String, _>(0),
                    r.get::<i64, _>(1),
                    r.get::<Option<i64>, _>(2)
                ])
            })
            .collect();
    let mut evidence = serde_json::Map::new();
    if let Some(at) = q
        .get("at")
        .and_then(|v| v.parse::<i64>().ok())
        .filter(|v| *v > 0 && *v <= now())
    {
        for target in nodes.keys() {
            evidence.insert(target.clone(), window(db, target, at).await?);
        }
    }
    Ok(json!({"evidence":evidence,"nodes":nodes,"name":name,"history":history,"events":events}))
}
// Three one-minute windows relative to the first failed measurement.
async fn window(db: &SqlitePool, name: &str, at: i64) -> sqlx::Result<V> {
    let mut bins = json!([null, null, null]);
    let rows = sqlx::query(
        "SELECT (at-?)/60 AS bucket, count(ms), count(*), avg(ms)
 FROM samples WHERE name=? AND at>=? AND at<? GROUP BY bucket",
    )
    .bind(at - 60)
    .bind(name)
    .bind(at - 60)
    .bind(at + 120)
    .fetch_all(db)
    .await?;
    for r in rows {
        bins[r.get::<i64, _>(0) as usize] = json!({"ok":r.get::<i64,_>(1),"total":r.get::<i64,_>(2),"ms":r.get::<Option<f64>,_>(3)});
    }
    Ok(bins)
}
#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let cfg = env::var("MT_CONFIG").ok();
    let key = cfg
        .as_ref()
        .map(|_| env::var("MT_KEY").expect("MT_KEY required"));
    if let Some(k) = &key {
        assert!(k.len() >= 32, "MT_KEY requires 32+ characters")
    }
    let db =
        SqlitePool::connect(&env::var("DATABASE_URL").unwrap_or("sqlite://mt.db?mode=rwc".into()))
            .await?;
    sqlx::raw_sql("create table if not exists samples(name text,at integer,ms real,rx real,tx real);create index if not exists timeline on samples(name,at);create table if not exists latest(name text primary key,data text);create table if not exists incidents(name text,start integer,finish integer);create table if not exists queue(msg text);").execute(&db).await?;
    let flows = flows::Cache::default();
    if let Some(file) = cfg {
        let targets: Vec<V> = serde_json::from_slice(&std::fs::read(file)?)?;
        let mut builder = Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(3));
        if let Ok(path) = env::var("MT_CA") {
            builder =
                builder.add_root_certificate(reqwest::Certificate::from_pem(&std::fs::read(path)?)?)
        }
        let c = builder.build()?;
        let mut names = std::collections::HashSet::new();
        for t in targets {
            let name = strval(&t, "name");
            assert!(
                !name.is_empty() && names.insert(name.to_owned()) && !strval(&t, "host").is_empty()
            );
            match strval(&t, "kind") {
                "router" => {
                    env::var(strval(&t, "password_env"))?;
                    if t["flows"] == true {
                        tokio::spawn(flows::poll(c.clone(), t.clone(), flows.clone()));
                    }
                }
                "tcp" | "dns" | "https" => {}
                _ => panic!("invalid kind"),
            }
            let (pool, client) = (db.clone(), c.clone());
            tokio::spawn(async move {
                loop {
                    if let Err(e) = watch(pool.clone(), client.clone(), t.clone()).await {
                        eprintln!("monitor: {e}");
                        sleep(Duration::from_secs(10)).await
                    }
                }
            });
        }
        if let Ok(token) = env::var("BOT_TOKEN") {
            tokio::spawn(notify(
                db.clone(),
                Client::new(),
                token,
                env::var("CHAT_ID")?,
            ));
        }
        let pool = db.clone();
        tokio::spawn(async move {
            loop {
                for sql in [
                    "delete from samples where at < unixepoch()-2592000",
                    "delete from incidents where finish < unixepoch()-31536000",
                ] {
                    if let Err(e) = sqlx::query(sql).execute(&pool).await {
                        eprintln!("{e}")
                    }
                }
                sleep(Duration::from_secs(86400)).await;
            }
        });
    }
    let socket =
        tokio::net::TcpListener::bind(env::var("MT_BIND").unwrap_or("127.0.0.1:8787".into()))
            .await?;
    println!("MTDash http://{}", socket.local_addr()?);
    axum::serve(
        socket,
        Router::new()
            .route("/api/dashboard", get(dashboard))
            .fallback(asset)
            .with_state(App { db, key, flows }),
    )
    .await?;
    Ok(())
}
#[cfg(test)]
mod tests {
    #[tokio::test]
    async fn incident_windows_distinguish_gaps_from_failures() -> sqlx::Result<()> {
        let db = SqlitePool::connect("sqlite::memory:").await?;
        sqlx::raw_sql("create table samples(name text,at integer,ms real);
insert into samples values ('a',40,4),('a',99,6),('a',100,null),('a',159,10),('a',220,8),('b',160,10);").execute(&db).await?;
        let bins = window(&db, "a", 100).await?;
        assert_eq!(
            bins,
            json!([{"ok":2,"total":2,"ms":5.0},{"ok":1,"total":2,"ms":10.0},null])
        );
        Ok(())
    }
    use super::*;
    #[test]
    fn reset() {
        assert_eq!(rate(99, 0, 5.), None);
        assert_eq!(rate(0, 625000, 5.), Some(1.))
    }
    #[test]
    fn debounce() {
        let mut m = Monitor::default();
        for ok in [false, false, true, false, false] {
            assert!(!m.transition(ok))
        }
        assert!(m.transition(false));
        assert!(m.down);
        assert!(!m.transition(true));
        assert!(m.transition(true));
        assert!(!m.down)
    }
}
