//! Named parameters of `tree.json` (spec section 3): names, portable grammar, units, order,
//! cycles, and evaluation through `solidcraft_doc::expr`.

use std::collections::{BTreeMap, HashMap};
use std::fmt;

use solidcraft_doc::expr::{self, Defaults, Kind, Value};

use crate::{AngleUnit, FeatureTree, LengthUnit, ParamKind};

/// Error from parameter validation or evaluation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParamError {
    message: String,
}

impl ParamError {
    fn new(message: impl Into<String>) -> Self {
        Self { message: message.into() }
    }

    /// The error text.
    pub fn message(&self) -> &str {
        &self.message
    }
}

impl fmt::Display for ParamError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for ParamError {}

/// Evaluated parameter values, in `solidcraft_doc::expr` internal units: lengths in mm, angles in radians,
/// counts and ratios unit-less.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ParamValues {
    values: BTreeMap<String, Value>,
}

impl ParamValues {
    /// The value of the parameter named `name`, if it exists.
    pub fn get(&self, name: &str) -> Option<Value> {
        self.values.get(name).copied()
    }

    /// The number of evaluated parameters.
    pub fn len(&self) -> usize {
        self.values.len()
    }

    /// Whether there are no parameters.
    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }
}

const RESERVED_NAMES: [&str; 3] = ["pi", "e", "PI"];
const PORTABLE_UNITS: [&str; 6] = ["mm", "cm", "m", "in", "deg", "rad"];
const PORTABLE_FUNCTIONS: [&str; 7] = ["sqrt", "abs", "min", "max", "sin", "cos", "tan"];
const MAX_COUNT: f64 = 1_000_000.0;

/// Evaluate all named parameters of `tree`.
///
/// Checks every name (shape, uniqueness, reserved words), the portable grammar of every
/// expression, that a parameter names only earlier parameters, and that there are no cycles.
pub fn evaluate_params(tree: &FeatureTree) -> Result<ParamValues, ParamError> {
    let mut seen: HashMap<&str, usize> = HashMap::with_capacity(tree.params.len());
    for (i, param) in tree.params.iter().enumerate() {
        check_name(&param.name)?;
        if seen.insert(param.name.as_str(), i).is_some() {
            return Err(ParamError::new(format!("parameter name `{}` is a duplicate", param.name)));
        }
    }

    for param in &tree.params {
        if let Some(problem) = portable_problem(&param.expr) {
            return Err(ParamError::new(format!("parameter `{}`: {problem}", param.name)));
        }
    }

    let refs: Vec<Vec<String>> = tree.params.iter().map(|param| expr::references(&param.expr)).collect();
    let mut edges: Vec<Vec<usize>> = vec![Vec::new(); tree.params.len()];
    for (i, names) in refs.iter().enumerate() {
        for name in names {
            let Some(&to) = seen.get(name.as_str()) else {
                return Err(ParamError::new(format!("parameter `{}` names unknown parameter `{name}`", tree.params[i].name)));
            };
            edges[i].push(to);
        }
    }

    find_cycle(&edges, &tree.params)?;

    for (i, targets) in edges.iter().enumerate() {
        for &to in targets {
            if to >= i {
                return Err(ParamError::new(format!(
                    "parameter `{}` names later parameter `{}`; a parameter may name only earlier parameters",
                    tree.params[i].name, tree.params[to].name
                )));
            }
        }
    }

    let defaults = tree_defaults(tree);
    let mut values: BTreeMap<String, Value> = BTreeMap::new();
    for param in &tree.params {
        let lookup = |name: &str| match values.get(name) {
            Some(value) => Ok(*value),
            None => Err(solidcraft_doc::DocError::Expr(format!("unknown parameter `{name}`"))),
        };
        let value = eval_value(&param.expr, param.kind, defaults, &lookup)
            .map_err(|error| ParamError::new(format!("parameter `{}`: {error}", param.name)))?;
        values.insert(param.name.clone(), value);
    }
    Ok(ParamValues { values })
}

/// Evaluate one expression (for example a feature field) against evaluated parameters.
///
/// Bare numbers take the tree's default unit for the slot's `kind`; the result is in `solidcraft_doc::expr`
/// units (lengths in mm, angles in radians, counts and ratios unit-less).
pub fn evaluate_expr(tree: &FeatureTree, values: &ParamValues, expression: &str, kind: ParamKind) -> Result<Value, ParamError> {
    if let Some(problem) = portable_problem(expression) {
        return Err(ParamError::new(format!("expression `{expression}`: {problem}")));
    }
    let defaults = tree_defaults(tree);
    let lookup = |name: &str| match values.get(name) {
        Some(value) => Ok(value),
        None => Err(solidcraft_doc::DocError::Expr(format!("unknown parameter `{name}`"))),
    };
    eval_value(expression, kind, defaults, &lookup).map_err(|error| ParamError::new(format!("expression `{expression}`: {error}")))
}

fn eval_value(
    expression: &str,
    kind: ParamKind,
    defaults: Defaults,
    lookup: &dyn Fn(&str) -> Result<Value, solidcraft_doc::DocError>,
) -> Result<Value, ParamError> {
    let doc_kind = doc_kind(kind);
    let raw = expr::eval_with_defaults(expression, lookup, defaults).map_err(|error| ParamError::new(error.to_string()))?;
    let number = raw.to_kind_in(doc_kind, defaults).map_err(|error| ParamError::new(error.to_string()))?;
    let value = Value::of_kind(doc_kind, number);
    if kind == ParamKind::Count {
        return check_count(value);
    }
    Ok(value)
}

fn doc_kind(kind: ParamKind) -> Kind {
    match kind {
        ParamKind::Length => Kind::Length,
        ParamKind::Angle => Kind::Angle,
        ParamKind::Count | ParamKind::Ratio => Kind::Unitless,
    }
}

fn check_name(name: &str) -> Result<(), ParamError> {
    let mut bytes = name.bytes();
    let first_ok = matches!(bytes.next(), Some(b) if b.is_ascii_alphabetic() || b == b'_');
    let rest_ok = bytes.all(|b| b.is_ascii_alphanumeric() || b == b'_');
    if !first_ok || !rest_ok {
        return Err(ParamError::new(format!("parameter name `{name}` is not a valid name: expected [A-Za-z_][A-Za-z0-9_]*")));
    }
    if RESERVED_NAMES.contains(&name) || expr::is_reserved(name) {
        return Err(ParamError::new(format!("parameter name `{name}` is a reserved name")));
    }
    Ok(())
}

fn check_count(value: Value) -> Result<Value, ParamError> {
    let n = value.v;
    if !n.is_finite() || (n - n.round()).abs() > 1e-9 {
        return Err(ParamError::new(format!("a count must be a whole number, got {n}")));
    }
    let rounded = n.round();
    if rounded < 0.0 {
        return Err(ParamError::new(format!("a count must not be negative, got {n}")));
    }
    if rounded > MAX_COUNT {
        return Err(ParamError::new(format!("a count must be at most {MAX_COUNT}, got {n}")));
    }
    Ok(Value::num(rounded))
}

fn tree_defaults(tree: &FeatureTree) -> Defaults {
    let doc_len = length_in_mm(tree.units.length);
    let mut defaults = Defaults::for_unit(length_unit_str(tree.units.length), doc_len);
    defaults.ang = angle_in_rad(tree.units.angle);
    defaults
}

fn length_unit_str(unit: LengthUnit) -> &'static str {
    match unit {
        LengthUnit::Mm => "mm",
        LengthUnit::Cm => "cm",
        LengthUnit::M => "m",
        LengthUnit::In => "in",
    }
}

fn angle_in_rad(unit: AngleUnit) -> f64 {
    match unit {
        AngleUnit::Deg => std::f64::consts::PI / 180.0,
        AngleUnit::Rad => 1.0,
    }
}

fn length_in_mm(unit: LengthUnit) -> f64 {
    match unit {
        LengthUnit::Mm => 1.0,
        LengthUnit::Cm => 10.0,
        LengthUnit::M => 1000.0,
        LengthUnit::In => 25.4,
    }
}

/// Find a cycle in the parameter reference graph and return an error naming its path.
fn find_cycle(edges: &[Vec<usize>], params: &[crate::Param]) -> Result<(), ParamError> {
    let mut state = vec![0u8; edges.len()];
    for start in 0..edges.len() {
        if state[start] != 0 {
            continue;
        }
        state[start] = 1;
        let mut stack: Vec<(usize, usize)> = vec![(start, 0)];
        let mut path: Vec<usize> = vec![start];
        while let Some(&(node, next)) = stack.last() {
            if next < edges[node].len() {
                if let Some(top) = stack.last_mut() {
                    top.1 += 1;
                }
                let to = edges[node][next];
                match state[to] {
                    0 => {
                        state[to] = 1;
                        stack.push((to, 0));
                        path.push(to);
                    }
                    1 => {
                        let Some(at) = path.iter().position(|&item| item == to) else {
                            continue;
                        };
                        let mut names: Vec<&str> = path[at..].iter().map(|&item| params[item].name.as_str()).collect();
                        names.push(params[to].name.as_str());
                        return Err(ParamError::new(format!("parameter `{}`: cycle {}", params[to].name, names.join(" -> "))));
                    }
                    _ => {}
                }
            } else {
                state[node] = 2;
                stack.pop();
                path.pop();
            }
        }
    }
    Ok(())
}

/// The portable grammar of spec section 3: numbers, units, names, `+ - * /`, `^`, parentheses,
/// unary minus, and `sqrt abs min max sin cos tan`. Returns why `expression` is outside it.
fn portable_problem(expression: &str) -> Option<String> {
    if let Some(bad) = expression.chars().find(|c| !c.is_ascii()) {
        return Some(format!("character `{bad}` is outside the portable grammar"));
    }
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Prev {
        Start,
        Number,
        Operand,
        Op,
        Open,
        Comma,
    }
    let bytes = expression.as_bytes();
    let len = bytes.len();
    let mut i = 0;
    let mut prev = Prev::Start;
    let mut parens: Vec<bool> = Vec::new();

    while i < len {
        let b = bytes[i];
        if b.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if b.is_ascii_digit() || b == b'.' {
            if matches!(prev, Prev::Number | Prev::Operand) {
                return Some("implicit multiplication is outside the portable grammar".to_owned());
            }
            i += 1;
            while i < len && (bytes[i].is_ascii_digit() || bytes[i] == b'.') {
                i += 1;
            }
            if i < len && (bytes[i] == b'e' || bytes[i] == b'E') {
                let mut j = i + 1;
                if j < len && (bytes[j] == b'+' || bytes[j] == b'-') {
                    j += 1;
                }
                if j < len && bytes[j].is_ascii_digit() {
                    j += 1;
                    while j < len && bytes[j].is_ascii_digit() {
                        j += 1;
                    }
                    i = j;
                }
            }
            prev = Prev::Number;
            continue;
        }
        if b.is_ascii_alphabetic() || b == b'_' {
            let start = i;
            i += 1;
            while i < len && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            let word = expression.get(start..i).unwrap_or_default();
            let mut after = i;
            while after < len && bytes[after].is_ascii_whitespace() {
                after += 1;
            }
            if after < len && bytes[after] == b'(' {
                if !PORTABLE_FUNCTIONS.contains(&word) {
                    return Some(format!("function `{word}` is outside the portable grammar"));
                }
                if matches!(prev, Prev::Number | Prev::Operand) {
                    return Some(format!("function `{word}` cannot follow a value without an operator"));
                }
                i = after + 1;
                parens.push(true);
                prev = Prev::Open;
                continue;
            }
            if PORTABLE_UNITS.contains(&word) {
                if prev != Prev::Number {
                    return Some(format!("unit `{word}` must follow a number"));
                }
                prev = Prev::Operand;
                continue;
            }
            if expr::UNITS.iter().any(|(name, _, _)| *name == word) {
                return Some(format!("unit `{word}` is outside the portable grammar"));
            }
            if word == "pi" || word == "PI" {
                if matches!(prev, Prev::Number | Prev::Operand) {
                    return Some("implicit multiplication is outside the portable grammar".to_owned());
                }
                prev = Prev::Operand;
                continue;
            }
            if matches!(prev, Prev::Number | Prev::Operand) {
                return Some(format!("missing operator before `{word}`"));
            }
            prev = Prev::Operand;
            continue;
        }
        if matches!(b, b'+' | b'-' | b'*' | b'/' | b'^') {
            prev = Prev::Op;
            i += 1;
            continue;
        }
        if b == b'(' {
            if matches!(prev, Prev::Number | Prev::Operand) {
                return Some("implicit multiplication is outside the portable grammar".to_owned());
            }
            parens.push(false);
            prev = Prev::Open;
            i += 1;
            continue;
        }
        if b == b')' {
            if parens.pop().is_none() {
                return Some("unmatched `)`".to_owned());
            }
            prev = Prev::Operand;
            i += 1;
            continue;
        }
        if b == b',' {
            if parens.last() != Some(&true) {
                return Some("`,` outside a function call is outside the portable grammar".to_owned());
            }
            prev = Prev::Comma;
            i += 1;
            continue;
        }
        if b == b'%' {
            return Some("operator `%` is outside the portable grammar".to_owned());
        }
        return Some(format!("character `{}` is outside the portable grammar", b as char));
    }
    if !parens.is_empty() {
        return Some("missing `)`".to_owned());
    }
    None
}
