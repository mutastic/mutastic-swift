//! A call to a function with mutants in it, as a test writes one: `Pricing().discount(total: 100)`,
//! from the signature the site finder gave ([`crate::build::sites::Signature`]). A suggested test,
//! and the starting point for a function no test reaches, are a call like this and its result.
//!
//! A function is called only when a test can reach it with `@testable import`: it isn't
//! `private` or `fileprivate`, nor in a type that is, nor inside another function. And only when
//! a test can make every value it needs from whole numbers, as every edition suggests: its own
//! parameters are all integer types, and it's at the top level, `static`, or on a type with an
//! initializer whose parameters without a default are all integers too. The values of a call, a
//! suggestion's, are those initializer parameters' first, then the function's own, in order.

use crate::build::sites::{Isolation, Parameter, Signature, is_whole_number};

/// How a test calls a function: on what, by which name, with which parameters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Call {
    /// What the call is made on: a value of the type, made by `init` with `parameters`, or the
    /// type itself for a `static` function, or nothing at the top level.
    pub on: On,
    /// The function's name, `discount`.
    pub name: String,
    /// Its parameters, all whole numbers.
    pub parameters: Vec<Parameter>,
    /// `try `, `await `, or both: what a call needs before it, as Swift writes them.
    pub prefix: &'static str,
    /// The type it gives back, as written; none for `Void`.
    pub returns: Option<String>,
    /// Whether a test makes it on the main actor, `@MainActor @Test`.
    pub on_main_actor: bool,
}

/// What a call is made on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum On {
    /// A function at the top level: `fee(days: 7)`.
    Nothing,
    /// A `static` or `class` function: `Rates.fee(days: 7)`.
    Type(String),
    /// A method: `Pricing(freeShippingFrom: 40).shipping(total: 39)`, made by the initializer
    /// whose parameters without a default are these.
    Value {
        type_name: String,
        parameters: Vec<Parameter>,
    },
}

impl Call {
    /// The call `signature` is made by, when a test can reach it and make all it needs from
    /// whole numbers. A probe of one it can't reach fails to build, and takes its target's others
    /// with it.
    pub fn of(signature: &Signature) -> Option<Call> {
        if signature.is_hidden
            || !signature
                .parameters
                .iter()
                .all(|parameter| is_whole_number(&parameter.type_name))
        {
            return None;
        }
        let on = match &signature.owner {
            None => On::Nothing,
            Some(owner) if signature.is_static => On::Type(owner.name.clone()),
            Some(owner) => On::Value {
                type_name: owner.name.clone(),
                parameters: made_by(&owner.initializers)?,
            },
        };
        // A test waits for an actor's turn, unless the function says it needs none.
        let on_its_actor = !signature.is_static
            && signature.isolation == Isolation::Unsaid
            && signature
                .owner
                .as_ref()
                .is_some_and(|owner| owner.kind == "actor");
        let prefix = match (
            signature.effects.iter().any(|effect| effect == "throws"),
            on_its_actor || signature.effects.iter().any(|effect| effect == "async"),
        ) {
            (true, true) => "try await ",
            (true, false) => "try ",
            (false, true) => "await ",
            (false, false) => "",
        };
        Some(Call {
            on,
            name: signature.base.clone(),
            parameters: signature.parameters.clone(),
            prefix,
            returns: signature.returns.clone(),
            on_main_actor: signature.isolation == Isolation::MainActor,
        })
    }

    /// What marks a test that makes it, a probe or a suggested one: a probe is written as its
    /// suggested test will be, so that one that builds says the other does.
    pub fn marks(&self) -> &'static str {
        if self.on_main_actor {
            "@MainActor @Test"
        } else {
            "@Test"
        }
    }

    /// Whether a probe can call it and write its result back as Swift: it isn't `async`, and it
    /// gives back a whole number or a `Bool`, which a test compares with a literal.
    pub fn probed(&self) -> bool {
        !self.prefix.contains("await")
            && self
                .returns
                .as_deref()
                .is_some_and(|returns| returns == "Bool" || is_whole_number(returns))
    }

    /// Every parameter the call passes, the receiver's first, each with its type.
    pub fn passed(&self) -> Vec<&Parameter> {
        let receiver = match &self.on {
            On::Value { parameters, .. } => parameters.iter().collect(),
            _ => Vec::new(),
        };
        receiver.into_iter().chain(&self.parameters).collect()
    }

    /// The names of the values a call takes, in order: the receiver's, then the function's own.
    pub fn names(&self) -> (Vec<String>, Vec<String>) {
        let receiver = match &self.on {
            On::Value { parameters, .. } => named(parameters),
            _ => Vec::new(),
        };
        (receiver, named(&self.parameters))
    }

    /// The call with `values`, the receiver's first: `Pricing(freeShippingFrom: 40).shipping(total:
    /// 39)`, its prefix before it.
    pub fn with(&self, values: &[i128]) -> String {
        let written: Vec<String> = values.iter().map(i128::to_string).collect();
        self.with_written(&written)
    }

    /// The call with each value written as given, `Int(values[0])!`: the receiver's first.
    pub fn with_written(&self, values: &[String]) -> String {
        let (receiver, own) = match &self.on {
            On::Value { parameters, .. } => values.split_at(parameters.len().min(values.len())),
            _ => (&[][..], values),
        };
        let on = match &self.on {
            On::Nothing => String::new(),
            On::Type(name) => format!("{name}."),
            On::Value {
                type_name,
                parameters,
            } => format!("{type_name}({}).", arguments(parameters, receiver)),
        };
        format!(
            "{}{on}{}({})",
            self.prefix,
            self.name,
            arguments(&self.parameters, own)
        )
    }
}

/// The first initializer whose parameters without a default are all whole numbers: those
/// parameters, which a call passes.
fn made_by(initializers: &[Vec<Parameter>]) -> Option<Vec<Parameter>> {
    initializers.iter().find_map(|parameters| {
        let needed: Vec<Parameter> = parameters
            .iter()
            .filter(|parameter| !parameter.has_default)
            .cloned()
            .collect();
        needed
            .iter()
            .all(|parameter| is_whole_number(&parameter.type_name))
            .then_some(needed)
    })
}

fn named(parameters: &[Parameter]) -> Vec<String> {
    parameters
        .iter()
        .map(|parameter| parameter.name.trim_matches('`').to_owned())
        .collect()
}

/// `total: 100, 7`: each value after its parameter's label, if it has one.
fn arguments(parameters: &[Parameter], values: &[String]) -> String {
    parameters
        .iter()
        .zip(values)
        .map(|(parameter, value)| match &parameter.label {
            Some(label) => format!("{label}: {value}"),
            None => value.to_string(),
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// The check a test makes of a call's result, as Swift Testing writes it: `#expect(call == 10)`,
/// or `#expect(call)` and `#expect(!call)` for a `Bool`.
pub fn expectation(call: &str, today: &str) -> String {
    match today {
        "true" => format!("#expect({call})"),
        "false" => format!("#expect(!({call}))"),
        today => format!("#expect({call} == {today})"),
    }
}

/// The suggested test's name, as the Java and Rust editions name one, in Swift's case: by where
/// a call of one argument sits, `discountAtTheTotalEdge`, `discountWhenTotalIsZero`; else by its
/// values, `shippingWithTotal39ForFreeShippingFrom40`.
pub fn test_name(
    call: &Call,
    values: &[i128],
    edge: Option<&mutastic_core::suggest::Edge>,
) -> String {
    where_it_sits(call, values, edge).unwrap_or_else(|| by_values(call, values))
}

fn where_it_sits(
    call: &Call,
    values: &[i128],
    edge: Option<&mutastic_core::suggest::Edge>,
) -> Option<String> {
    let (receiver, own) = call.names();
    let ([value], [parameter]) = (&values[receiver.len().min(values.len())..], &own[..]) else {
        return None;
    };
    if !receiver.is_empty() {
        return None;
    }
    let name = &call.name;
    let parameter = capitalized(parameter);
    if *value <= 0 {
        let class = if *value == 0 { "Zero" } else { "Negative" };
        return Some(format!("{name}When{parameter}Is{class}"));
    }
    let edge = edge.filter(|edge| capitalized(&edge.parameter) == parameter)?;
    let side = match *value - edge.value {
        0 => "At",
        -1 => "JustBelow",
        1 => "JustAbove",
        _ => return None,
    };
    Some(format!("{name}{side}The{parameter}Edge"))
}

fn by_values(call: &Call, values: &[i128]) -> String {
    let (receiver, own) = call.names();
    let (made, passed) = values.split_at(receiver.len().min(values.len()));
    let each = |names: &[String], values: &[i128]| -> String {
        names
            .iter()
            .zip(values)
            .map(|(name, value)| format!("{}{}", capitalized(name), number(*value)))
            .collect::<Vec<_>>()
            .join("And")
    };
    let mut name = call.name.clone();
    if passed.is_empty() {
        name.push_str("Result");
    } else {
        name.push_str(&format!("With{}", each(&own, passed)));
    }
    if !made.is_empty() {
        name.push_str(&format!("For{}", each(&receiver, made)));
    }
    name
}

fn capitalized(name: &str) -> String {
    let mut chars = name.chars();
    chars
        .next()
        .map(|first| first.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

fn number(value: i128) -> String {
    if value < 0 {
        format!("Minus{}", value.unsigned_abs())
    } else {
        value.to_string()
    }
}

/// `name`, or `name2`, `name3`… if `existing`, a test file, already has a function called that.
pub fn free_name(name: &str, existing: &str) -> String {
    let taken = |candidate: &str| existing.contains(&format!("func {candidate}("));
    let mut free = name.to_owned();
    let mut count = 2;
    while taken(&free) {
        free = format!("{name}{count}");
        count += 1;
    }
    free
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::build::sites::Owner;

    fn parameter(label: Option<&str>, name: &str, type_name: &str, has_default: bool) -> Parameter {
        Parameter {
            label: label.map(str::to_owned),
            name: name.to_owned(),
            type_name: type_name.to_owned(),
            has_default,
        }
    }

    fn signature(parameters: Vec<Parameter>, owner: Option<Owner>) -> Signature {
        Signature {
            name: "Pricing.shipping(total:)".to_owned(),
            base: "shipping".to_owned(),
            parameters,
            returns: Some("Int".to_owned()),
            is_static: false,
            is_public: true,
            is_hidden: false,
            effects: Vec::new(),
            owner,
            body_open: 0,
            returns_at: None,
            isolation: Isolation::Unsaid,
            inputs: Vec::new(),
        }
    }

    fn pricing(initializers: Vec<Vec<Parameter>>) -> Option<Owner> {
        Some(Owner {
            kind: "struct".to_owned(),
            name: "Pricing".to_owned(),
            initializers,
        })
    }

    #[test]
    fn a_method_is_called_on_a_value_its_initializer_makes() {
        let total = parameter(Some("total"), "total", "Int", false);
        let free = parameter(Some("freeShippingFrom"), "freeShippingFrom", "Int", true);
        let defaulted = Call::of(&signature(vec![total.clone()], pricing(vec![vec![free]])))
            .unwrap_or_else(|| panic!("no call"));
        assert_eq!(defaulted.with(&[100]), "Pricing().shipping(total: 100)");
        let needed = parameter(Some("freeShippingFrom"), "free", "Int", false);
        let made = Call::of(&signature(vec![total], pricing(vec![vec![needed]])))
            .unwrap_or_else(|| panic!("no call"));
        assert_eq!(
            made.with(&[40, 39]),
            "Pricing(freeShippingFrom: 40).shipping(total: 39)"
        );
        assert_eq!(
            made.names(),
            (vec!["free".to_owned()], vec!["total".to_owned()])
        );
    }

    #[test]
    fn a_method_of_a_nested_type_is_called_on_its_full_name() {
        let items = parameter(Some("items"), "items", "Int", false);
        let mut fees = signature(vec![items], pricing(vec![Vec::new()]));
        fees.base = "fee".to_owned();
        if let Some(owner) = fees.owner.as_mut() {
            owner.name = "Pricing.Fees".to_owned();
        }
        let call = Call::of(&fees).unwrap_or_else(|| panic!("no call"));
        assert_eq!(call.with(&[4]), "Pricing.Fees().fee(items: 4)");
    }

    #[test]
    fn a_static_or_top_level_function_and_its_effects() {
        let days = parameter(None, "days", "Int64", false);
        let mut fee = signature(vec![days], pricing(Vec::new()));
        fee.is_static = true;
        fee.effects = vec!["async".to_owned(), "throws".to_owned()];
        let call = Call::of(&fee).unwrap_or_else(|| panic!("no call"));
        assert_eq!(call.with(&[-1]), "try await Pricing.shipping(-1)");
        fee.owner = None;
        fee.effects.clear();
        let top = Call::of(&fee).unwrap_or_else(|| panic!("no call"));
        assert_eq!(top.with(&[7]), "shipping(7)");
    }

    #[test]
    fn a_function_a_test_cant_reach_has_no_call() {
        let total = parameter(Some("total"), "total", "Int", false);
        let mut hidden = signature(vec![total], pricing(vec![Vec::new()]));
        assert!(Call::of(&hidden).is_some());
        hidden.is_hidden = true;
        assert_eq!(Call::of(&hidden), None);
    }

    #[test]
    fn a_call_needing_more_than_whole_numbers_is_none() {
        let name = parameter(Some("name"), "name", "String", false);
        assert_eq!(Call::of(&signature(vec![name.clone()], None)), None);
        let total = parameter(Some("total"), "total", "Int", false);
        assert_eq!(
            Call::of(&signature(vec![total], pricing(vec![vec![name]]))),
            None
        );
        assert_eq!(expectation("f(1)", "true"), "#expect(f(1))");
        assert_eq!(expectation("f(1)", "false"), "#expect(!(f(1)))");
        assert_eq!(expectation("f(1)", "10"), "#expect(f(1) == 10)");
    }

    #[test]
    fn a_test_is_named_by_where_its_value_sits_or_by_its_values() {
        let total = parameter(Some("total"), "total", "Int", false);
        let free = parameter(Some("freeShippingFrom"), "freeShippingFrom", "Int", true);
        let call = Call::of(&signature(vec![total.clone()], pricing(vec![vec![free]])))
            .unwrap_or_else(|| panic!("no call"));
        let edge = mutastic_core::suggest::Edge {
            parameter: "total".to_owned(),
            value: 100,
        };
        assert_eq!(
            test_name(&call, &[100], Some(&edge)),
            "shippingAtTheTotalEdge"
        );
        assert_eq!(
            test_name(&call, &[99], Some(&edge)),
            "shippingJustBelowTheTotalEdge"
        );
        assert_eq!(test_name(&call, &[0], None), "shippingWhenTotalIsZero");
        assert_eq!(test_name(&call, &[7], None), "shippingWithTotal7");
        let needed = parameter(Some("freeShippingFrom"), "freeShippingFrom", "Int", false);
        let made = Call::of(&signature(vec![total], pricing(vec![vec![needed]])))
            .unwrap_or_else(|| panic!("no call"));
        assert_eq!(
            test_name(&made, &[40, 39], None),
            "shippingWithTotal39ForFreeShippingFrom40"
        );
        assert_eq!(
            free_name("shippingWithTotal7", "@Test func shippingWithTotal7() {}"),
            "shippingWithTotal72"
        );
    }

    /// A test waits for an actor's turn, and calls what's on the main actor from there.
    #[test]
    fn a_call_is_made_from_the_actor_its_function_runs_on() {
        let on = |kind: &str, isolation| {
            let owner = Owner {
                kind: kind.to_owned(),
                name: "Bank".to_owned(),
                initializers: vec![Vec::new()],
            };
            let days = parameter(Some("days"), "days", "Int", false);
            let mut signature = signature(vec![days], Some(owner));
            signature.isolation = isolation;
            let call = Call::of(&signature).unwrap_or_else(|| panic!("no call"));
            (call.with(&[3]), call.on_main_actor)
        };
        let plain = "Bank().shipping(days: 3)".to_owned();
        let waits = format!("await {plain}");
        assert_eq!(on("actor", Isolation::Unsaid), (waits, false));
        assert_eq!(on("actor", Isolation::None), (plain.clone(), false));
        assert_eq!(on("struct", Isolation::Unsaid), (plain.clone(), false));
        assert_eq!(on("struct", Isolation::MainActor), (plain, true));
    }
}
