//! Maven-style ordering, deliberately separate from SemVer and Minecraft compatibility.
use std::cmp::Ordering;

use serde::{Deserialize, Serialize};

/// Inclusive Maven ordering bounds and optional literal prefix/stability filters.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct VersionFilter {
    pub stable_only: bool,
    pub prefix: Option<String>,
    pub minimum: Option<String>,
    pub maximum: Option<String>,
}

/// Compare using Maven ComparableVersion-style nested lists and qualifier ordering.
///
/// Numeric components have no integer-size limit. Aliases and qualifiers are ASCII
/// case-insensitive; unknown qualifiers sort lexically after `sp`. Arbitrary input
/// remains sortable, but ordering does not imply that an unknown format is stable.
pub fn compare_versions(a: &str, b: &str) -> Ordering {
    ParsedVersion::parse(a).cmp(&ParsedVersion::parse(b))
}

/// Sort ascending, with a lexical tie-break for semantically equal versions.
/// Tokenization happens once per version, never inside repeated comparisons.
pub fn sort_versions(versions: &mut [String]) {
    sort_by_version(versions, |version| version.as_str());
}

/// Sort arbitrary records by their Maven version without cloning the records or
/// original strings. Parsed keys are cached once; a lexical tie-break preserves
/// distinct spellings deterministically. Exact duplicates keep their input order.
pub fn sort_by_version<T>(values: &mut [T], version: impl Fn(&T) -> &str) {
    let mut keys: Vec<_> = values
        .iter()
        .enumerate()
        .map(|(index, value)| (ParsedVersion::parse(version(value)), index))
        .collect();
    keys.sort_unstable_by(|(a, a_index), (b, b_index)| {
        a.cmp(b)
            .then_with(|| version(&values[*a_index]).cmp(version(&values[*b_index])))
            .then_with(|| a_index.cmp(b_index))
    });
    // Convert sorted source indices to destinations, then apply permutation
    // cycles in place. No unsafe code or temporary copies of values are needed.
    let mut destinations = vec![0; values.len()];
    for (destination, (_, source)) in keys.into_iter().enumerate() {
        destinations[source] = destination;
    }
    for index in 0..values.len() {
        while destinations[index] != index {
            let destination = destinations[index];
            values.swap(index, destination);
            destinations.swap(index, destination);
        }
    }
}

/// Filter without changing input order. Bounds are inclusive and parsed once.
pub fn filter_versions(versions: &[String], filter: &VersionFilter) -> Vec<String> {
    let minimum = filter.minimum.as_deref().map(ParsedVersion::parse);
    let maximum = filter.maximum.as_deref().map(ParsedVersion::parse);
    versions
        .iter()
        .filter(|version| {
            if filter.stable_only && !is_stable(version) {
                return false;
            }
            if filter
                .prefix
                .as_deref()
                .is_some_and(|prefix| !version.starts_with(prefix))
            {
                return false;
            }
            if minimum.is_none() && maximum.is_none() {
                return true;
            }
            let parsed = ParsedVersion::parse(version);
            minimum
                .as_ref()
                .is_none_or(|bound| parsed.cmp(bound) != Ordering::Less)
                && maximum
                    .as_ref()
                    .is_none_or(|bound| parsed.cmp(bound) != Ordering::Greater)
        })
        .cloned()
        .collect()
}

/// Conservatively recognize dotted numeric releases and `ga`, `final`, `release`,
/// or `sp` qualifiers (optionally numbered for `sp`). Unknown/custom formats,
/// build metadata, snapshots, and all prerelease qualifiers are not stable.
pub fn is_stable(version: &str) -> bool {
    let qualifier_start = version.bytes().position(|byte| byte.is_ascii_alphabetic());
    let Some(start) = qualifier_start else {
        return numeric_components(version);
    };
    let base = version[..start]
        .strip_suffix(['-', '.'])
        .unwrap_or(&version[..start]);
    if !numeric_components(base) {
        return false;
    }
    let qualifier = &version[start..];
    if ["ga", "final", "release"]
        .iter()
        .any(|known| qualifier.eq_ignore_ascii_case(known))
    {
        return true;
    }
    if qualifier
        .get(..2)
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case("sp"))
    {
        let number = &qualifier[2..];
        return number.is_empty() || digits(number.strip_prefix(['-', '.']).unwrap_or(number));
    }
    false
}

fn digits(value: &str) -> bool {
    !value.is_empty() && value.bytes().all(|byte| byte.is_ascii_digit())
}

fn numeric_components(value: &str) -> bool {
    !value.is_empty() && value.split('.').all(digits)
}

#[derive(Debug)]
struct ParsedVersion(Vec<Item>);

#[derive(Debug)]
enum Item {
    Number(String),
    Qualifier(String),
    List(Vec<Item>, Ordering),
}

impl ParsedVersion {
    fn parse(version: &str) -> Self {
        let version = version.to_ascii_lowercase();
        // Each new list is the last child of its parent. Finalizing in reverse
        // builds the nested tree without recursion during tokenization.
        let mut stack: Vec<Vec<Item>> = vec![Vec::new()];
        let mut start = 0;
        let mut is_digit = false;
        for (index, character) in version.char_indices() {
            match character {
                '.' | '-' => {
                    let item = if index == start {
                        Item::Number(String::new())
                    } else {
                        Item::parse(&version[start..index], is_digit, false)
                    };
                    stack.last_mut().unwrap().push(item);
                    start = index + 1;
                    if character == '-' {
                        stack.push(Vec::new());
                    }
                }
                character if character.is_ascii_digit() => {
                    if !is_digit && index > start {
                        if !stack.last().unwrap().is_empty() {
                            stack.push(Vec::new());
                        }
                        stack.last_mut().unwrap().push(Item::parse(
                            &version[start..index],
                            false,
                            true,
                        ));
                        start = index;
                        stack.push(Vec::new());
                    }
                    is_digit = true;
                }
                _ => {
                    if is_digit && index > start {
                        stack.last_mut().unwrap().push(Item::parse(
                            &version[start..index],
                            true,
                            false,
                        ));
                        start = index;
                        stack.push(Vec::new());
                    }
                    is_digit = false;
                }
            }
        }
        if start < version.len() {
            if !is_digit && !stack.last().unwrap().is_empty() {
                stack.push(Vec::new());
            }
            stack
                .last_mut()
                .unwrap()
                .push(Item::parse(&version[start..], is_digit, false));
        }
        while stack.len() > 1 {
            let mut list = stack.pop().unwrap();
            normalize(&mut list);
            let sign = list_sign(&list);
            stack.last_mut().unwrap().push(Item::List(list, sign));
        }
        let mut items = stack.pop().unwrap();
        normalize(&mut items);
        Self(items)
    }
}

impl Item {
    fn parse(value: &str, is_digit: bool, followed_by_digit: bool) -> Self {
        if is_digit {
            return Self::Number(value.trim_start_matches('0').to_owned());
        }
        let qualifier = match value {
            "a" if followed_by_digit => "alpha",
            "b" if followed_by_digit => "beta",
            "m" if followed_by_digit => "milestone",
            "ga" | "final" | "release" => "",
            "cr" => "rc",
            _ => value,
        };
        Self::Qualifier(qualifier.to_owned())
    }

    fn is_null(&self) -> bool {
        match self {
            Self::Number(value) | Self::Qualifier(value) => value.is_empty(),
            Self::List(items, _) => items.is_empty(),
        }
    }

    fn compare_absent(&self) -> Ordering {
        match self {
            Self::Number(value) => (!value.is_empty()).cmp(&false),
            Self::Qualifier(value) => qualifier_rank(value).cmp(&5),
            Self::List(_, sign) => *sign,
        }
    }

    fn compare(&self, other: &Self) -> Ordering {
        match (self, other) {
            (Self::Number(a), Self::Number(b)) => a.len().cmp(&b.len()).then_with(|| a.cmp(b)),
            (Self::Qualifier(a), Self::Qualifier(b)) => qualifier_rank(a)
                .cmp(&qualifier_rank(b))
                .then_with(|| a.cmp(b)),
            (Self::List(a, _), Self::List(b, _)) => compare_lists(a, b),
            // A scalar qualifier and its singleton list share one ordering.
            (Self::List(a, _), Self::Qualifier(_)) => compare_lists(a, std::slice::from_ref(other)),
            (Self::Qualifier(_), Self::List(b, _)) => compare_lists(std::slice::from_ref(self), b),
            (Self::Number(_), _) => Ordering::Greater,
            (Self::Qualifier(_) | Self::List(..), Self::Number(_)) => Ordering::Less,
        }
    }
}

fn qualifier_rank(value: &str) -> u8 {
    match value {
        "alpha" => 0,
        "beta" => 1,
        "milestone" => 2,
        "rc" => 3,
        "snapshot" => 4,
        "" => 5,
        "sp" => 6,
        _ => 7,
    }
}

fn normalize(items: &mut Vec<Item>) {
    let mut index = items.len();
    while index > 0 {
        index -= 1;
        if items[index].is_null() {
            items.remove(index);
        } else if !matches!(items[index], Item::List(..)) {
            break;
        }
    }
    // Removing a zero prefix can leave an otherwise meaningless extra list
    // layer, e.g. 1-0.alpha -> [1, [[alpha]]]. Canonicalize that wrapper so the
    // qualifier has the same order against releases, service packs and numbers
    // as 1-alpha. Children have already been normalized bottom-up.
    if matches!(items.as_slice(), [Item::List(..)]) {
        let Item::List(child, _) = items.pop().unwrap() else {
            unreachable!()
        };
        *items = child;
    }
}

fn non_neutral(item: &Item) -> Option<Ordering> {
    let sign = item.compare_absent();
    (sign != Ordering::Equal).then_some(sign)
}

fn list_sign(items: &[Item]) -> Ordering {
    items
        .iter()
        .find_map(non_neutral)
        .unwrap_or(Ordering::Equal)
}

/// Pair each item with the sign of its remaining suffix, looking ahead once.
fn signed_items(items: &[Item]) -> impl Iterator<Item = (Ordering, &Item)> {
    let mut signs = items
        .iter()
        .enumerate()
        .filter_map(|(index, item)| non_neutral(item).map(|sign| (index, sign)))
        .peekable();
    items.iter().enumerate().map(move |(index, item)| {
        let Some((next, sign)) = signs.peek().copied() else {
            return (Ordering::Equal, item);
        };
        if next == index {
            signs.next();
        }
        (sign, item)
    })
}

fn compare_lists(a: &[Item], b: &[Item]) -> Ordering {
    let mut a = signed_items(a);
    let mut b = signed_items(b);
    loop {
        // Compare the suffix as prerelease, release or postrelease before
        // applying item precedence. A leading zero can hide a prerelease.
        let order = match (a.next(), b.next()) {
            (Some((asign, a)), Some((bsign, b))) => asign.cmp(&bsign).then_with(|| a.compare(b)),
            (Some((sign, _)), None) => return sign,
            (None, Some((sign, _))) => return sign.reverse(),
            (None, None) => return Ordering::Equal,
        };
        if order != Ordering::Equal {
            return order;
        }
    }
}

impl Ord for ParsedVersion {
    fn cmp(&self, other: &Self) -> Ordering {
        compare_lists(&self.0, &other.0)
    }
}

impl PartialOrd for ParsedVersion {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for ParsedVersion {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for ParsedVersion {}
