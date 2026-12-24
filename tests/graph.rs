use fjell_graph_api::Graph;
use fjell_graph_planner::{Error, Reader, Result, execute, explain, memory};
use fjell_schema::domain;
use fjell_types::Item;
use serde_json::{Value as V, json};
fn load(n: &str) -> V {
    serde_json::from_str(&std::fs::read_to_string(format!("fixtures/{n}.json")).unwrap()).unwrap()
}
#[test]
fn matches_graph_api() {
    for name in ["ledger", "cup"] {
        let d = domain(&load(name)).unwrap();
        let rows = load(&format!("{name}-items"));
        let config = load(&format!("{name}-readers"));
        let q = load(&format!("{name}-query"));
        let items = rows
            .as_array()
            .unwrap()
            .iter()
            .map(|r| Item::new(r.clone()).unwrap());
        let reference = Graph::new(&config["sources"], items)
            .unwrap()
            .query(&q, |_| true)
            .unwrap();
        let mut reader = memory(&d, &rows, |_| true).unwrap();
        let data = execute(&d, &config, &q, &mut reader, &json!({})).unwrap();
        assert_eq!(data["data"], reference);
        assert_eq!(data["data"], load(&format!("{name}-expected")));
        assert_eq!(data["plan"], explain(&d, &config, &q, &json!({})).unwrap());
        if name == "ledger" {
            assert_eq!(data["stats"], json!({"calls":4,"rows":5,"reused":1}));
            assert_eq!(data["plan"]["maxRows"], 26);
            assert_eq!(data["plan"]["steps"][3]["strategy"], "document/keys");
        }
    }
}
struct NoRead;
impl Reader for NoRead {
    fn allow(&self, _: &V) -> bool {
        panic!("preflight must reject")
    }
    fn read(&mut self, _: &V) -> Result<Vec<V>> {
        panic!("no reads")
    }
}
#[test]
fn preflight() {
    let d = domain(&load("ledger")).unwrap();
    let mut c = load("ledger-readers");
    let q = load("ledger-query");
    let mut reader = NoRead;
    for limits in [json!({"rows":25}), json!({"depth":2}), json!({"calls":3})] {
        assert_eq!(
            execute(&d, &c, &q, &mut reader, &limits),
            Err(Error::Budget)
        );
    }
    c["adapters"]["entry"]["page"] = json!("none");
    assert_eq!(
        execute(&d, &c, &q, &mut reader, &json!({})),
        Err(Error::Unsupported)
    );
    c["adapters"]["entry"]["page"] = json!("each");
    assert_eq!(explain(&d, &c, &q, &json!({})).unwrap()["maxCalls"], 5);
    c["adapters"]["merchant"]["batch"] = json!(1);
    assert_eq!(explain(&d, &c, &q, &json!({})).unwrap()["maxCalls"], 14);
    c["sources"]["entry"]["edges"]["merchant"]["target"] = json!("account");
    assert_eq!(explain(&d, &c, &q, &json!({})), Err(Error::Config));
}
#[test]
fn policy_and_paging() {
    let d = domain(&load("ledger")).unwrap();
    let c = load("ledger-readers");
    let mut q = load("ledger-query");
    let rows = load("ledger-items");
    q["expand"]["statements"]["expand"]["entries"]["limit"] = json!(1);
    let mut r = memory(&d, &rows, |k| {
        k["kt"] != "merchant" && !(k["kt"] == "entry" && k["pk"] == 0)
    })
    .unwrap();
    let page = &execute(&d, &c, &q, &mut r, &json!({})).unwrap()["data"]["edges"]["statements"]["nodes"]
        [0]["edges"]["entries"];
    assert_eq!(page["nodes"][0]["key"]["pk"], 1);
    assert!(page["nextOffset"].is_null());
    assert_eq!(page["nodes"][0]["edges"]["merchant"]["nodes"], json!([]));
    let mut denied = memory(&d, &rows, |_| false).unwrap();
    let res = execute(&d, &c, &q, &mut denied, &json!({})).unwrap();
    assert!(res["data"].is_null());
    assert_eq!(res["stats"]["calls"], 0);
    let mut extra = rows.as_array().unwrap()[1..4].to_vec();
    extra[0]["key"]["pk"] = json!("next");
    for e in &mut extra[1..] {
        e["key"]["loc"][0]["lk"] = json!("next");
    }
    let mut data = rows.clone();
    data.as_array_mut().unwrap().extend(extra);
    let mut r = memory(&d, &data, |_| true).unwrap();
    let out = execute(&d, &c, &q, &mut r, &json!({})).unwrap();
    let pages = out["data"]["edges"]["statements"]["nodes"]
        .as_array()
        .unwrap();
    assert_eq!(pages.len(), 2);
    for (page, owner) in pages.iter().zip(["2026-11", "next"]) {
        let e = &page["edges"]["entries"];
        assert_eq!(e["nextOffset"], 1);
        assert_eq!(e["nodes"][0]["key"]["loc"][0]["lk"], owner);
    }
    q["expand"]["statements"]["expand"]["entries"]["where"] = json!({"category":"maps"});
    assert_eq!(
        execute(&d, &c, &q, &mut r, &json!({})).unwrap()["data"]["edges"]["statements"]["nodes"][0]
            ["edges"]["entries"]["nodes"][0]["key"]["pk"],
        1
    );
}
struct Wrong(Vec<V>);
impl Reader for Wrong {
    fn allow(&self, _: &V) -> bool {
        true
    }
    fn read(&mut self, _: &V) -> Result<Vec<V>> {
        Ok(self.0.clone())
    }
}
#[test]
fn reject_bad_reader_and_query() {
    let d = domain(&load("ledger")).unwrap();
    let c = load("ledger-readers");
    let mut q = load("ledger-query");
    let rows = load("ledger-items");
    for bad in [
        vec![rows[1].clone()],
        vec![rows[0].clone(); 2],
        vec![json!({})],
    ] {
        assert_eq!(
            execute(&d, &c, &q, &mut Wrong(bad), &json!({})),
            Err(Error::Reader)
        );
    }
    q["select"] = json!(["label", "label"]);
    assert_eq!(explain(&d, &c, &q, &json!({})), Err(Error::Query));
}
#[test]
fn field_literal_and_graph_mode() {
    let d = domain(&load("ledger")).unwrap();
    let c = load("ledger-readers");
    for value in [String::new(), "a".repeat(257), "😀".repeat(256)] {
        let mut q = load("ledger-query");
        let mut rows = load("ledger-items");
        rows[2]["category"] = json!(value);
        q["expand"]["statements"]["expand"]["entries"]["where"] = json!({"category":value});
        let mut reader = memory(&d, &rows, |_| true).unwrap();
        let out = execute(&d, &c, &q, &mut reader, &json!({})).unwrap();
        let page = &out["data"]["edges"]["statements"]["nodes"][0]["edges"]["entries"]["nodes"];
        assert_eq!(page.as_array().unwrap().len(), 1);
        assert_eq!(page[0]["key"]["pk"], 0);
        let legacy = explain(&d, &c, &q, &json!({"literals":"graph"}));
        if value.chars().count() == 256 {
            assert!(legacy.is_ok());
        } else {
            assert_eq!(legacy, Err(Error::Query));
        }
    }
}

#[test]
fn one_snapshot_per_query() {
    struct Changing<R>(R);
    impl<R: Reader> Reader for Changing<R> {
        fn allow(&self, k: &V) -> bool {
            self.0.allow(k)
        }
        fn read(&mut self, req: &V) -> Result<Vec<V>> {
            let mut rows = self.0.read(req)?;
            if req["step"]["path"] == "$.statements" {
                rows[0]["status"] = json!("closed");
            }
            Ok(rows)
        }
    }
    let d = domain(&load("ledger")).unwrap();
    let mut c = load("ledger-readers");
    let mut q = load("ledger-query");
    c["sources"]["account"]["edges"]["recent"] =
        c["sources"]["account"]["edges"]["statements"].clone();
    let edge = json!({"select":["status"],"limit":1});
    q["expand"] = json!({"recent":edge,"statements":edge});
    let mut reader = memory(&d, &load("ledger-items"), |_| true).unwrap();
    let ok = execute(&d, &c, &q, &mut reader, &json!({})).unwrap();
    assert_eq!(
        ok["data"]["edges"]["recent"],
        ok["data"]["edges"]["statements"]
    );
    assert!(matches!(
        execute(&d, &c, &q, &mut Changing(reader), &json!({})),
        Err(Error::Reader)
    ));
}
#[test]
fn page_reuses_parent() {
    let d = domain(&load("ledger")).unwrap();
    let mut query = load("ledger-query");
    query["expand"]["statements"]["expand"]["entries"]["expand"] =
        json!({"statement":{"select":["status"]}});
    let mut reader = memory(&d, &load("ledger-items"), |_| true).unwrap();
    let out = execute(&d, &load("ledger-readers"), &query, &mut reader, &json!({})).unwrap();
    assert_eq!(out["stats"]["calls"], 3);
    assert_eq!(out["stats"]["reused"], 2);
    assert_eq!(
        out["data"]["edges"]["statements"]["nodes"][0]["edges"]["entries"]["nodes"][1]["edges"]["statement"]
            ["nodes"][0]["fields"]["status"],
        "open"
    );
}
