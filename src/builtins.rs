macro_rules! builtins {
    ($($variant:ident => $name:literal),+ $(,)?) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub(crate) enum Builtin { $($variant),+ }

        /// Names of functions provided by the interpreter.
        pub const BUILTIN_FUNCTIONS: &[&str] = &[$($name),+];

        impl Builtin {
            pub(crate) fn from_name(name: &str) -> Option<Self> {
                match name {
                    $($name => Some(Self::$variant),)+
                    _ => None,
                }
            }
        }
    };
}

builtins! {
    Print => "imprima",
    Read => "leia",
    Absolute => "absoluto",
    Round => "arredonda",
    Power => "potencia",
    SquareRoot => "raiz_quadrada",
}

impl Builtin {
    pub(crate) fn numeric_arity(self) -> Option<usize> {
        match self {
            Self::Absolute | Self::Round | Self::SquareRoot => Some(1),
            Self::Power => Some(2),
            Self::Print | Self::Read => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{BUILTIN_FUNCTIONS, Builtin};

    #[test]
    fn catalog_names_resolve_to_distinct_builtins() {
        let names = BUILTIN_FUNCTIONS
            .iter()
            .collect::<std::collections::HashSet<_>>();
        assert_eq!(names.len(), BUILTIN_FUNCTIONS.len());
        assert!(
            BUILTIN_FUNCTIONS
                .iter()
                .all(|name| Builtin::from_name(name).is_some())
        );
        assert_eq!(
            Builtin::from_name("potencia").and_then(Builtin::numeric_arity),
            Some(2)
        );
    }
}
