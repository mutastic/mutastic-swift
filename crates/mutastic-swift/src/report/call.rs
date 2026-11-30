//! A call to a function with mutants in it, as a test writes one: `Pricing().discount(total: 100)`,
//! from the signature the site finder gave ([`crate::build::sites::Signature`]). A suggested test,
//! and the starting point for a function no test reaches, are a call like this and its result.
//!
//! A function is called only when a test can make every value it needs from whole numbers, as
//! every edition suggests: its own parameters are all integer types, and it's at the top level,
//! `static`, or on a type with an initializer whose parameters without a default are all integers
//! too. The values of a call, a suggestion's, are those initializer parameters' first, then the
//! function's own, in order.

use crate::build::sites::{Parameter, Signature, is_whole_number};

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
    /// The call `signature` is made by, when a test can make all it needs from whole numbers.
    pub fn of(signature: &Signature) -> Option<Call> {
        if !signature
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
        let prefix = match (
            signature.effects.iter().any(|effect| effect == "throws"),
            signature.effects.iter().any(|effect| effect == "async"),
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
        })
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
fn arguments(parameters: &[Parameter], values: &[i128]) -> String {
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
            effects: Vec::new(),
            owner,
            body_open: 0,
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
}
