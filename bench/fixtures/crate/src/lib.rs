//! Compile-time load for `make bench`: generated items that exercise type checking, trait
//! resolution, monomorphization and codegen, with no dependencies.

use std::collections::{BTreeMap, HashMap};
use std::fmt;

macro_rules! shape {
    ($($name:ident),* $(,)?) => {$(
        #[derive(Debug, Clone, PartialEq, PartialOrd, Default, Hash)]
        pub struct $name {
            pub id: u64,
            pub label: String,
            pub weights: Vec<i64>,
            pub tags: BTreeMap<String, u32>,
        }

        impl $name {
            pub fn new(id: u64) -> Self {
                let mut tags = BTreeMap::new();
                tags.insert(format!("{}-{id}", stringify!($name)), id as u32);
                Self { id, label: stringify!($name).to_lowercase(), weights: (0..id as i64 % 17).collect(), tags }
            }
            pub fn score(&self) -> i64 {
                self.weights.iter().enumerate().map(|(i, w)| w * i as i64).sum::<i64>()
                    + self.tags.values().map(|v| i64::from(*v)).sum::<i64>()
            }
            pub fn merge(&mut self, other: &Self) {
                self.weights.extend(other.weights.iter().map(|w| w ^ 0x5a));
                for (k, v) in &other.tags {
                    *self.tags.entry(k.clone()).or_default() += v;
                }
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "{}#{}[{}]", self.label, self.id, self.score())
            }
        }

        impl Scored for $name {
            fn key(&self) -> u64 { self.id }
            fn value(&self) -> i64 { self.score() }
        }
    )*};
}

pub trait Scored {
    fn key(&self) -> u64;
    fn value(&self) -> i64;
}

/// Generic over every shape: instantiated once per type below.
pub fn rank<T: Scored + Clone + fmt::Display>(items: &[T]) -> Vec<(u64, String)> {
    let mut by: HashMap<u64, Vec<T>> = HashMap::new();
    for it in items {
        by.entry(it.key() % 7).or_default().push(it.clone());
    }
    let mut out: Vec<(u64, String)> = by
        .into_iter()
        .flat_map(|(k, v)| v.into_iter().map(move |x| (k + x.value().unsigned_abs(), x.to_string())))
        .collect();
    out.sort();
    out
}

shape!(
    Alder, Birch, Cedar, Dogwood, Elm, Fir, Ginkgo, Hazel, Ilex, Juniper, Kapok, Larch, Maple,
    Nutmeg, Oak, Pine, Quince, Redwood, Spruce, Teak, Ulmus, Viburnum, Willow, Xylosma, Yew,
    Zelkova, Acacia, Banyan, Cypress, Date, Ebony, Fig, Guava, Hemlock, Ironwood, Jacaranda,
    Kauri, Linden, Mahogany, Neem, Olive, Palm, Quassia, Rowan, Sassafras, Tamarind, Upas,
    Vitex, Walnut, Yucca,
);

macro_rules! all_ranks {
    ($($name:ident),* $(,)?) => {
        /// One call per shape, so every generic instance is compiled.
        pub fn all_ranks(n: u64) -> usize {
            let mut total = 0;
            $(
                let mut items: Vec<$name> = (0..n).map($name::new).collect();
                if let Some(first) = items.first().cloned() {
                    for it in items.iter_mut() { it.merge(&first); }
                }
                total += rank(&items).len();
            )*
            total
        }
    };
}

all_ranks!(
    Alder, Birch, Cedar, Dogwood, Elm, Fir, Ginkgo, Hazel, Ilex, Juniper, Kapok, Larch, Maple,
    Nutmeg, Oak, Pine, Quince, Redwood, Spruce, Teak, Ulmus, Viburnum, Willow, Xylosma, Yew,
    Zelkova, Acacia, Banyan, Cypress, Date, Ebony, Fig, Guava, Hemlock, Ironwood, Jacaranda,
    Kauri, Linden, Mahogany, Neem, Olive, Palm, Quassia, Rowan, Sassafras, Tamarind, Upas,
    Vitex, Walnut, Yucca,
);

#[cfg(test)]
mod tests {
    #[test]
    fn ranks_every_shape() {
        assert_eq!(super::all_ranks(3), 150);
    }
}
