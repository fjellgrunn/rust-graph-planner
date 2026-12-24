//! Storage-aware planning and batched execution for Fjell Graph requests.
use fjell_schema::{Domain, identity, item, key, parent, snapshot};
use serde_json::{Value as V, json};
use std::collections::{BTreeMap, HashMap, HashSet};
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    Config,
    Query,
    Budget,
    Unsupported,
    Reader,
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&format!("{self:?}").to_uppercase())
    }
}
impl std::error::Error for Error {}
pub type Result<T> = std::result::Result<T, Error>;
/// Policies and callbacks must be fixed for the duration of one request.
pub trait Reader {
    fn allow(&self, key: &V) -> bool;
    fn read(&mut self, request: &V) -> Result<Vec<V>>;
}
fn check(ok: bool, e: Error) -> Result<()> {
    if ok { Ok(()) } else { Err(e) }
}
fn name(x: &str) -> bool {
    (1..=64).contains(&x.len())
        && x.as_bytes()[0].is_ascii_alphabetic()
        && x.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        && !matches!(
            x,
            "constructor"
                | "prototype"
                | "valueOf"
                | "isPrototypeOf"
                | "propertyIsEnumerable"
                | "toLocaleString"
                | "toString"
                | "hasOwnProperty"
        )
}
fn names(x: &V) -> bool {
    let mut seen = HashSet::new();
    x.as_array().is_some_and(|a| {
        a.iter()
            .all(|v| v.as_str().is_some_and(|s| name(s) && seen.insert(s)))
    })
}
fn numeric(x: &V, low: usize, high: usize) -> Option<usize> {
    let n = x.as_f64()?;
    (n.fract() == 0.0 && (low as f64..=high as f64).contains(&n)).then_some(n as usize)
}
fn scalar(x: &V, bounded: bool) -> bool {
    x.is_null()
        || x.is_boolean()
        || x.as_f64()
            .is_some_and(|n| n.fract() == 0.0 && n.abs() <= 9_007_199_254_740_991.0)
        || x.as_str().is_some_and(|s| {
            !s.contains('\0') && (!bounded || (!s.is_empty() && s.chars().count() <= 256))
        })
}
fn text(v: &V) -> Result<&str> {
    v.as_str().ok_or(Error::Config)
}
fn matches(r: &V, page: &V) -> bool {
    page["where"].as_object().is_some_and(|o| {
        o.iter()
            .all(|(k, v)| r[k] == *v || (v.is_number() && r[k].as_f64() == v.as_f64()))
    })
}
fn id(k: &V) -> Result<String> {
    identity(k).map_err(|_| Error::Reader)
}
fn subset(a: &V, b: &V) -> bool {
    a.as_array().is_some_and(|a| {
        b.as_array()
            .is_some_and(|b| a.iter().all(|f| b.contains(f)))
    })
}
struct Branch {
    step: V,
    page: V,
    select: Vec<String>,
    edges: BTreeMap<String, Branch>,
    reference: String,
}
struct Planner<'a> {
    domain: &'a Domain,
    config: &'a V,
    bounded: bool,
    depth: usize,
    rows: usize,
    calls: usize,
    max_depth: usize,
    max_rows: usize,
    max_calls: usize,
    steps: Vec<V>,
}
impl Planner<'_> {
    fn visit(
        &mut self,
        kt: &str,
        x: &V,
        path: &str,
        via: &str,
        width: usize,
        level: usize,
    ) -> Result<Branch> {
        check(level <= self.depth, Error::Budget)?;
        let source = &self.config["sources"][kt];
        let adapter = &self.config["adapters"][kt];
        let kind = self.domain.kind(kt).map_err(|_| Error::Config)?;
        let fields = &source["fields"];
        check(
            names(fields)
                && fields.as_array().is_some_and(|fs| {
                    fs.iter()
                        .all(|f| f.as_str().is_some_and(|f| kind["fields"].get(f).is_some()))
                })
                && source["parents"] == kind["parents"],
            Error::Config,
        )?;
        let empty = json!({});
        let none = json!([]);
        let filters = source.get("filters").unwrap_or(&none);
        let links = source.get("edges").unwrap_or(&empty);
        check(
            names(filters) && subset(filters, fields) && links.is_object(),
            Error::Config,
        )?;
        let engine = text(&adapter["engine"])?;
        let mode = text(&adapter["page"])?;
        let mut batch = numeric(&adapter["batch"], 1, 1000).ok_or(Error::Config)?;
        check(
            matches!(engine, "sql" | "document" | "object" | "memory")
                && matches!(mode, "partition" | "each" | "none"),
            Error::Config,
        )?;
        let many = via == "children";
        if many {
            check(mode != "none", Error::Unsupported)?;
            if mode == "each" {
                batch = 1;
            }
        }
        check(
            x.as_object().is_some_and(|o| {
                o.keys().all(|k| {
                    matches!(k.as_str(), "select" | "expand")
                        || (many && matches!(k.as_str(), "limit" | "offset" | "where"))
                        || (level == 0 && k == "root")
                })
            }) && names(&x["select"])
                && subset(&x["select"], fields),
            Error::Query,
        )?;
        let limit = numeric(x.get("limit").unwrap_or(&json!(10)), 1, 50).ok_or(Error::Query)?;
        let offset =
            numeric(x.get("offset").unwrap_or(&json!(0)), 0, 1_000_000).ok_or(Error::Query)?;
        let where_ = x.get("where").unwrap_or(&empty);
        check(
            where_.as_object().is_some_and(|o| {
                o.iter().all(|(k, v)| {
                    scalar(v, self.bounded)
                        && filters.as_array().is_some_and(|a| a.contains(&json!(k)))
                })
            }),
            Error::Query,
        )?;
        let expand = x
            .get("expand")
            .unwrap_or(&empty)
            .as_object()
            .ok_or(Error::Query)?;
        let rows = width * if many { limit + 1 } else { 1 };
        let calls = width.div_ceil(batch);
        let step = json!({"path":path,"kind":kt,"via":via,"strategy":format!("{engine}/{}",if many{mode}else{"keys"}),"batch":batch,"inputs":width,"rows":rows,"calls":calls});
        self.max_rows += rows;
        self.max_calls += calls;
        self.max_depth = self.max_depth.max(level);
        check(
            self.max_rows <= self.rows && self.max_calls <= self.calls,
            Error::Budget,
        )?;
        self.steps.push(step.clone());
        let mut edges = BTreeMap::new();
        let mut labels = expand.keys().collect::<Vec<_>>();
        labels.sort();
        for label in labels {
            check(name(label) && links.get(label).is_some(), Error::Query)?;
            let link = &links[label];
            let target = text(&link["target"])?;
            let target_kind = self.domain.kind(target).map_err(|_| Error::Config)?;
            let edge = text(&link["kind"])?;
            let reference = link["ref"].as_str().unwrap_or_default();
            check(
                match edge {
                    "children" => target_kind["parents"][0] == kt,
                    "parent" => kind["parents"][0] == target,
                    "ref" => name(reference) && kind["refs"][reference] == target,
                    _ => false,
                },
                Error::Config,
            )?;
            let mut next = self.visit(
                target,
                &expand[label],
                &format!("{path}.{label}"),
                edge,
                width * if many { limit } else { 1 },
                level + 1,
            )?;
            if edge == "ref" {
                next.reference = reference.to_owned();
            }
            edges.insert(label.to_owned(), next);
        }
        let select = x["select"]
            .as_array()
            .ok_or(Error::Query)?
            .iter()
            .map(|v| text(v).map(str::to_owned))
            .collect::<Result<_>>()?;
        Ok(Branch {
            step,
            select,
            edges,
            page: json!({"limit":limit+1,"offset":offset,"where":where_}),
            reference: String::new(),
        })
    }
}
fn build(d: &Domain, config: &V, q: &V, limits: &V) -> Result<(V, Branch, V)> {
    check(
        config["sources"].is_object()
            && config["adapters"].is_object()
            && limits.as_object().is_some_and(|o| {
                o.keys()
                    .all(|k| matches!(k.as_str(), "calls" | "depth" | "rows" | "literals"))
            }),
        Error::Config,
    )?;
    let rows = numeric(limits.get("rows").unwrap_or(&json!(500)), 1, 10000).ok_or(Error::Config)?;
    let calls =
        numeric(limits.get("calls").unwrap_or(&json!(32)), 1, 10000).ok_or(Error::Config)?;
    let depth = numeric(limits.get("depth").unwrap_or(&json!(5)), 0, 10).ok_or(Error::Config)?;
    let root = key(d, &q["root"]).map_err(|_| Error::Query)?;
    let bounded = match limits.get("literals") {
        None => false,
        Some(v) if v == "field" => false,
        Some(v) if v == "graph" => true,
        _ => return Err(Error::Config),
    };
    let mut planner = Planner {
        bounded,
        domain: d,
        config,
        depth,
        rows,
        calls,
        max_rows: 0,
        max_calls: 0,
        max_depth: 0,
        steps: vec![],
    };
    let tree = planner.visit(text(&root["kt"])?, q, "$", "root", 1, 0)?;
    Ok((
        root,
        tree,
        json!({"maxRows":planner.max_rows,"maxCalls":planner.max_calls,"maxDepth":planner.max_depth,"steps":planner.steps}),
    ))
}
/// Compile the worst-case plan, with no I/O or policy callbacks.
pub fn explain(d: &Domain, config: &V, q: &V, limits: &V) -> Result<V> {
    Ok(build(d, config, q, limits)?.2)
}

struct Engine<'a, R> {
    d: &'a Domain,
    reader: &'a mut R,
    max_calls: usize,
    calls: usize,
    rows: usize,
    reused: usize,
    memo: HashMap<String, Vec<V>>,
}
impl<R: Reader> Engine<'_, R> {
    fn load(&mut self, branch: &Branch, keys: &[V]) -> Result<HashMap<String, Vec<V>>> {
        let step = &branch.step;
        let many = step["via"] == "children";
        let mut result = HashMap::new();
        let mut todo = vec![];
        let mut seen = HashSet::new();
        for k in keys {
            if !self.reader.allow(k) {
                continue;
            }
            let t = id(k)?;
            if !seen.insert(t.clone()) {
                self.reused += 1;
                continue;
            }
            if !many && let Some(cached) = self.memo.get(&t) {
                result.insert(t, cached.clone());
                self.reused += 1;
                continue;
            }
            todo.push(k.clone());
        }
        let batch = numeric(&step["batch"], 1, 1000).ok_or(Error::Config)?;
        let cap = if many {
            numeric(&branch.page["limit"], 2, 51).ok_or(Error::Config)?
        } else {
            1
        };
        for group in todo.chunks(batch) {
            let wanted = group.iter().map(id).collect::<Result<HashSet<_>>>()?;
            self.calls += 1;
            check(self.calls <= self.max_calls, Error::Budget)?;
            let raw = self.reader.read(
                &json!({"keys":group,"step":step,"page":if many{&branch.page}else{&V::Null}}),
            )?;
            check(raw.len() <= cap * group.len(), Error::Reader)?;
            let mut seen = HashSet::new();
            for x in raw {
                let r = item(self.d, &x).map_err(|_| Error::Reader)?;
                let k = &r["key"];
                let owner = if many {
                    parent(k).map_err(|_| Error::Reader)?.ok_or(Error::Reader)?
                } else {
                    k.clone()
                };
                let bucket = id(&owner)?;
                let token = id(k)?;
                check(
                    k["kt"] == step["kind"]
                        && wanted.contains(&bucket)
                        && seen.insert(token.clone())
                        && self.reader.allow(k)
                        && (!many || matches(&r, &branch.page)),
                    Error::Reader,
                )?;
                let rows = result.entry(bucket).or_default();
                check(rows.len() < cap, Error::Reader)?;
                // A page may revisit a known key, but never with a different version.
                if let Some(old) = self.memo.get(&token) {
                    check(old.first() == Some(&r), Error::Reader)?;
                } else {
                    self.memo.insert(token, vec![r.clone()]);
                }
                rows.push(r);
                self.rows += 1;
            }
            if !many {
                for token in wanted {
                    self.memo.insert(
                        token.clone(),
                        result.get(&token).cloned().unwrap_or_default(),
                    );
                }
            }
        }
        Ok(result)
    }
    fn walk(&mut self, branch: &Branch, rows: &[V]) -> Result<Vec<V>> {
        let mut nodes = rows
            .iter()
            .map(|r| {
                let mut fields = json!({});
                for f in &branch.select {
                    fields[f] = r[f].clone();
                }
                json!({"key":r["key"],"fields":fields,"edges":{}})
            })
            .collect::<Vec<_>>();
        for (label, ch) in &branch.edges {
            let via = text(&ch.step["via"])?;
            let mut keys = vec![];
            for row in rows {
                keys.push(match via {
                    "children" => row["key"].clone(),
                    "parent" => parent(&row["key"])
                        .map_err(|_| Error::Reader)?
                        .ok_or(Error::Reader)?,
                    _ => row["refs"][&ch.reference]["key"].clone(),
                });
            }
            let found = self.load(ch, &keys)?;
            let take = if via == "children" {
                numeric(&ch.page["limit"], 2, 51).ok_or(Error::Reader)? - 1
            } else {
                1
            };
            let mut flat = vec![];
            let mut segments = vec![];
            for k in keys {
                let vals = found.get(&id(&k)?).map(Vec::as_slice).unwrap_or_default();
                let count = vals.len().min(take);
                let next = if vals.len() > take {
                    let offset =
                        numeric(&ch.page["offset"], 0, 1_000_000).ok_or(Error::Reader)? + take;
                    check(offset <= 1_000_000, Error::Budget)?;
                    json!(offset)
                } else {
                    V::Null
                };
                segments.push((flat.len(), count, next));
                flat.extend_from_slice(&vals[..count]);
            }
            let sub = self.walk(ch, &flat)?;
            for (node, (cursor, len, next)) in nodes.iter_mut().zip(segments) {
                node["edges"][label] = json!({"nodes":&sub[cursor..cursor+len],"nextOffset":next});
            }
        }
        Ok(nodes)
    }
}
/// Run with one fresh request-local identity map.
pub fn execute(d: &Domain, config: &V, q: &V, reader: &mut impl Reader, limits: &V) -> Result<V> {
    let (root, tree, plan) = build(d, config, q, limits)?;
    let mut engine = Engine {
        d,
        reader,
        max_calls: numeric(&plan["maxCalls"], 1, 10000).ok_or(Error::Config)?,
        calls: 0,
        rows: 0,
        reused: 0,
        memo: HashMap::new(),
    };
    let rows = engine
        .load(&tree, std::slice::from_ref(&root))?
        .remove(&id(&root)?)
        .unwrap_or_default();
    let data = engine.walk(&tree, &rows)?.pop().unwrap_or(V::Null);
    Ok(
        json!({"plan":plan,"data":data,"stats":{"calls":engine.calls,"rows":engine.rows,"reused":engine.reused}}),
    )
}
pub struct Memory<F> {
    allow: F,
    index: HashMap<String, V>,
    buckets: HashMap<String, Vec<String>>,
}
/// A fixture reader in fixed source order.
pub fn memory<F: Fn(&V) -> bool>(d: &Domain, raw: &V, allow: F) -> Result<Memory<F>> {
    let mut index = HashMap::new();
    let mut buckets: HashMap<String, Vec<String>> = HashMap::new();
    for r in snapshot(d, raw).map_err(|_| Error::Reader)? {
        let t = id(&r["key"])?;
        if let Some(p) = parent(&r["key"]).map_err(|_| Error::Reader)? {
            buckets.entry(id(&p)?).or_default().push(t.clone());
        }
        index.insert(t, r);
    }
    Ok(Memory {
        index,
        buckets,
        allow,
    })
}
impl<F: Fn(&V) -> bool> Reader for Memory<F> {
    fn allow(&self, k: &V) -> bool {
        (self.allow)(k)
    }
    fn read(&mut self, request: &V) -> Result<Vec<V>> {
        let page = &request["page"];
        let mut out = vec![];
        for k in request["keys"].as_array().ok_or(Error::Reader)? {
            let t = id(k)?;
            if page.is_null() {
                if self.allow(k)
                    && let Some(r) = self.index.get(&t)
                {
                    out.push(r.clone());
                }
            } else if let Some(tokens) = self.buckets.get(&t) {
                let offset = numeric(&page["offset"], 0, 1_000_000).ok_or(Error::Reader)?;
                let limit = numeric(&page["limit"], 2, 51).ok_or(Error::Reader)?;
                out.extend(
                    tokens
                        .iter()
                        .filter_map(|t| self.index.get(t))
                        .filter(|r| {
                            r["key"]["kt"] == request["step"]["kind"]
                                && self.allow(&r["key"])
                                && matches(r, page)
                        })
                        .skip(offset)
                        .take(limit)
                        .cloned(),
                );
            }
        }
        Ok(out)
    }
}
