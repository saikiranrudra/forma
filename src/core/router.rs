use std::collections::{BTreeMap, BTreeSet};

use crate::engine::ToolSpec;

use super::error::Error;
use super::format::normalize_ext;

#[derive(Debug)]
pub struct Selection<'a> {
    pub spec: &'a ToolSpec,
    pub rank: u8,
}

#[derive(Debug)]
pub struct Route<'a> {
    pub steps: Vec<Selection<'a>>,
}

#[derive(Debug)]
pub struct Group {
    pub id: &'static str,
    pub name: &'static str,
    pub from: Vec<&'static str>,
    pub to: Vec<&'static str>,
}

pub fn select<'a, I>(specs: I, from: &str, to: &str) -> Result<Route<'a>, Error>
where
    I: IntoIterator<Item = &'a ToolSpec>,
{
    let from = normalize_ext(from);
    let to = normalize_ext(to);
    if from.is_empty() || to.is_empty() {
        return Err(Error::Usage("need a file extension".into()));
    }

    let specs: Vec<&'a ToolSpec> = specs.into_iter().collect();
    let mut best: Option<(usize, u8)> = None;
    for (index, spec) in specs.iter().enumerate() {
        for route in spec.routes {
            let matches =
                route.from.iter().any(|ext| *ext == from) && route.to.iter().any(|ext| *ext == to);
            if !matches {
                continue;
            }
            let take = best.is_none_or(|(_, rank)| route.rank > rank);
            if take {
                best = Some((index, route.rank));
            }
        }
    }

    match best {
        Some((index, rank)) => Ok(Route {
            steps: vec![Selection {
                spec: specs[index],
                rank,
            }],
        }),
        None => Err(Error::NoRoute {
            reachable: destinations(&specs, &from),
            from,
            to,
        }),
    }
}

pub fn destinations(specs: &[&ToolSpec], from: &str) -> Vec<String> {
    let from = normalize_ext(from);
    let mut found = BTreeSet::new();
    for spec in specs {
        for route in spec.routes {
            if route.from.iter().any(|ext| *ext == from) {
                found.extend(route.to.iter().map(|ext| (*ext).to_string()));
            }
        }
    }
    found.into_iter().collect()
}

pub fn groups(specs: &[&ToolSpec]) -> Vec<Group> {
    let universe = universe(specs);
    let mut out = Vec::new();
    for spec in specs {
        let mut bucket: BTreeMap<Vec<&str>, BTreeSet<&str>> = BTreeMap::new();
        let mut froms = BTreeSet::new();
        for route in spec.routes {
            froms.extend(route.from.iter().copied());
        }
        for from in froms {
            let mut tos: Vec<&str> = Vec::new();
            for to in &universe {
                let Ok(route) = select(specs.iter().copied(), from, to) else {
                    continue;
                };
                if route
                    .steps
                    .first()
                    .is_some_and(|step| step.spec.id == spec.id)
                {
                    tos.push(*to);
                }
            }
            if tos.is_empty() {
                continue;
            }
            bucket.entry(tos).or_default().insert(from);
        }
        for (to, from) in bucket {
            out.push(Group {
                id: spec.id,
                name: spec.name,
                from: from.into_iter().collect(),
                to,
            });
        }
    }
    out
}

fn universe(specs: &[&ToolSpec]) -> Vec<&'static str> {
    let mut set = BTreeSet::new();
    for spec in specs {
        for route in spec.routes {
            set.extend(route.from.iter().copied());
            set.extend(route.to.iter().copied());
        }
    }
    set.into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::{InstallHint, RouteSpec, ToolSpec};

    static LOW: ToolSpec = ToolSpec {
        id: "low",
        name: "Low",
        bins: &["low"],
        extra_bins: &[],
        install: &[] as &[InstallHint],
        routes: &[RouteSpec {
            from: &["x"],
            to: &["y"],
            rank: 50,
        }],
    };
    static FIRST: ToolSpec = ToolSpec {
        id: "first",
        name: "First",
        bins: &["first"],
        extra_bins: &[],
        install: &[],
        routes: &[RouteSpec {
            from: &["x"],
            to: &["y"],
            rank: 100,
        }],
    };
    static SECOND: ToolSpec = ToolSpec {
        id: "second",
        name: "Second",
        bins: &["second"],
        extra_bins: &[],
        install: &[],
        routes: &[RouteSpec {
            from: &["x"],
            to: &["y"],
            rank: 100,
        }],
    };

    #[test]
    fn higher_rank_wins() {
        let route = select([&LOW, &FIRST], "x", "y").unwrap();
        assert_eq!(route.steps[0].spec.id, "first");
        assert_eq!(route.steps.len(), 1);
    }

    #[test]
    fn tie_keeps_the_earlier_converter() {
        let route = select([&FIRST, &SECOND], "x", "y").unwrap();
        assert_eq!(route.steps[0].spec.id, "first");
    }
}
