use super::{Client, Duration, HashMap, V, json, now, request, sleep, strval};
use std::sync::{Arc, RwLock};
pub type Cache = Arc<RwLock<HashMap<String, V>>>;

fn bps(s: &str) -> Option<f64> {
    let s = s.trim_end_matches("bps");
    let (n, factor) = match s.as_bytes().last()? {
        b'k' | b'K' => (&s[..s.len() - 1], 1e3),
        b'M' => (&s[..s.len() - 1], 1e6),
        b'G' => (&s[..s.len() - 1], 1e9),
        _ => (s, 1.),
    };
    let value = n.parse::<f64>().ok()? * factor;
    (value.is_finite() && value >= 0.).then_some(value)
}
fn summarize(rows: &[V]) -> V {
    let mut groups = HashMap::new();
    let mut skipped = 0;
    for r in rows {
        let src = strval(r, "src-address")
            .split(':')
            .next()
            .unwrap_or_default();
        let mut endpoint = strval(r, "dst-address").split(':');
        let dst = endpoint.next().unwrap_or_default();
        let port = endpoint.next().unwrap_or_else(|| strval(r, "dst-port"));
        let (Some(out), Some(back)) = (bps(strval(r, "orig-rate")), bps(strval(r, "repl-rate")))
        else {
            skipped += 1;
            continue;
        };
        if out + back == 0. || src.is_empty() || dst.is_empty() {
            continue;
        }
        let entry = groups
            .entry((src, dst, port, strval(r, "protocol")))
            .or_insert((0., 0., 0));
        entry.0 += out;
        entry.1 += back;
        entry.2 += 1;
    }
    let mut groups: Vec<_> = groups.into_iter().collect();
    groups.sort_by(|a, b| {
        (b.1.0 + b.1.1)
            .total_cmp(&(a.1.0 + a.1.1))
            .then(a.0.cmp(&b.0))
    });
    let count = groups.len();
    let items:Vec<_>=groups.into_iter().take(100).map(|((src,dst,port,protocol),(out,back,n))|json!({ "src":src,"dst":dst,"port":port,"protocol":protocol,"out":out,"back":back,"n":n})).collect();
    json!({"items":items,"count":count,"skipped":skipped})
}
pub async fn poll(client: Client, target: V, cache: Cache) {
    loop {
        let mut snapshot=match request(&client,&target,"ip/firewall/connection?.proplist=src-address,dst-address,dst-port,protocol,orig-rate,repl-rate").await{
            Ok(V::Array(rows))=>summarize(&rows),
            Ok(_)=>json!({"issue":"format"}),
            Err(issue)=>json!({"issue":issue}),
        };
        snapshot["time"] = json!(now());
        cache
            .write()
            .unwrap()
            .insert(strval(&target, "name").to_owned(), snapshot);
        sleep(Duration::from_secs(10)).await;
    }
}
#[test]
fn groups_connections_by_destination_and_initiator() {
    let snapshot = summarize(&[
        json!({"src-address":"10.0.0.1:42","dst-address":"192.0.2.1:443","protocol":"tcp","orig-rate":"1.5Mbps","repl-rate":"20kbps"}),
        json!({"src-address":"10.0.0.1","dst-address":"192.0.2.1","dst-port":"443","protocol":"tcp","orig-rate":"30","repl-rate":"0"}),
        json!({"src-address":"10.0.0.1","dst-address":"192.0.2.2"}),
    ]);
    assert_eq!(snapshot["count"], 1);
    assert_eq!(snapshot["skipped"], 1);
    assert_eq!(snapshot["items"][0]["out"], 1500030.);
    assert_eq!(snapshot["items"][0]["back"], 20000.);
}
