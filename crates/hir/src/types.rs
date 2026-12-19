//! Pure language-specification type classification for [`crate::HirFile`] declarations.
//!
//! Maps raw syntactic type annotations (`ty: Option<String>`) across languages
//! into a uniform, language-neutral [`HirTypeKind`] without any security logic.

/// Language-neutral syntactic classification of a declared type annotation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HirTypeKind {
    /// Fixed-width signed integer (`bits`: 8, 16, 32, 64, or 0 for target-dependent/bigint).
    SignedInt(u8),
    /// Fixed-width unsigned integer (`bits`: 8, 16, 32, 64, or 0 for `size_t`/`usize`).
    UnsignedInt(u8),
    /// IEEE-754 floating-point scalar (`bits`: 32 or 64).
    Float(u8),
    /// Boolean scalar.
    Bool,
    /// Character scalar.
    Char,
    /// Unit / `void` type.
    Void,
    /// Raw pointer or reference (`T *`, `*const T`, `*mut T`).
    Pointer,
    /// Fixed-size array declaration (`T arr[N]`, `[T; N]`).
    FixedArray(Option<usize>),
    /// User-defined struct/class/typedef/generic type.
    Named,
}

impl HirTypeKind {
    /// Returns true iff this type is a primitive scalar (numeric, char, or bool).
    pub const fn is_primitive_scalar(self) -> bool {
        matches!(
            self,
            Self::SignedInt(_) | Self::UnsignedInt(_) | Self::Float(_) | Self::Bool | Self::Char
        )
    }

    /// Returns true iff this type is an explicit fixed-width signed 32-bit integer.
    pub const fn is_signed_int32(self) -> bool {
        matches!(self, Self::SignedInt(32))
    }
}

/// Classifies a raw syntactic type string according to `language`'s specification.
pub fn classify_type(language: &str, raw_ty: &str) -> HirTypeKind {
    let t = raw_ty.trim();
    if t.is_empty() {
        return HirTypeKind::Named;
    }

    // Strip leading qualifiers (`const`, `volatile`, `register`, `restrict`)
    let mut s = t;
    while let Some(rest) = s
        .strip_prefix("const ")
        .or_else(|| s.strip_prefix("volatile "))
        .or_else(|| s.strip_prefix("register "))
        .or_else(|| s.strip_prefix("restrict "))
    {
        s = rest.trim_start();
    }

    // Pointers & C-style arrays
    if s.contains('*') {
        return HirTypeKind::Pointer;
    }
    if let Some(open) = s.find('[')
        && let Some(close) = s[open + 1..].find(']')
    {
        let inner = s[open + 1..open + 1 + close].trim();
        let len = inner
            .split(';')
            .next_back()
            .and_then(|n| n.trim().parse::<usize>().ok());
        return HirTypeKind::FixedArray(len);
    }

    match language {
        "c" | "cpp" => match s {
            "int" | "signed" | "signed int" | "int32_t" => HirTypeKind::SignedInt(32),
            "short" | "short int" | "signed short" | "int16_t" => HirTypeKind::SignedInt(16),
            "signed char" | "int8_t" => HirTypeKind::SignedInt(8),
            "long" | "long int" | "signed long" | "long long" | "long long int" | "int64_t"
            | "ssize_t" | "ptrdiff_t" | "intptr_t" => HirTypeKind::SignedInt(64),
            "unsigned" | "unsigned int" | "uint32_t" => HirTypeKind::UnsignedInt(32),
            "unsigned short" | "uint16_t" => HirTypeKind::UnsignedInt(16),
            "unsigned char" | "uint8_t" => HirTypeKind::UnsignedInt(8),
            "unsigned long" | "unsigned long long" | "uint64_t" => HirTypeKind::UnsignedInt(64),
            "size_t" | "uintptr_t" => HirTypeKind::UnsignedInt(0),
            "float" => HirTypeKind::Float(32),
            "double" | "long double" => HirTypeKind::Float(64),
            "bool" | "_Bool" => HirTypeKind::Bool,
            "char" => HirTypeKind::Char,
            "void" => HirTypeKind::Void,
            _ => HirTypeKind::Named,
        },
        "rust" => match s {
            "i8" => HirTypeKind::SignedInt(8),
            "i16" => HirTypeKind::SignedInt(16),
            "i32" => HirTypeKind::SignedInt(32),
            "i64" | "isize" => HirTypeKind::SignedInt(64),
            "u8" => HirTypeKind::UnsignedInt(8),
            "u16" => HirTypeKind::UnsignedInt(16),
            "u32" => HirTypeKind::UnsignedInt(32),
            "u64" => HirTypeKind::UnsignedInt(64),
            "usize" => HirTypeKind::UnsignedInt(0),
            "f32" => HirTypeKind::Float(32),
            "f64" => HirTypeKind::Float(64),
            "bool" => HirTypeKind::Bool,
            "char" => HirTypeKind::Char,
            "()" => HirTypeKind::Void,
            _ => HirTypeKind::Named,
        },
        "go" => match s {
            "int8" => HirTypeKind::SignedInt(8),
            "int16" => HirTypeKind::SignedInt(16),
            "int32" | "rune" => HirTypeKind::SignedInt(32),
            "int" | "int64" => HirTypeKind::SignedInt(64),
            "uint8" | "byte" => HirTypeKind::UnsignedInt(8),
            "uint16" => HirTypeKind::UnsignedInt(16),
            "uint32" => HirTypeKind::UnsignedInt(32),
            "uint" | "uint64" | "uintptr" => HirTypeKind::UnsignedInt(64),
            "float32" => HirTypeKind::Float(32),
            "float64" => HirTypeKind::Float(64),
            "bool" => HirTypeKind::Bool,
            _ => HirTypeKind::Named,
        },
        "java" | "csharp" | "kotlin" | "swift" => match s {
            "byte" | "sbyte" | "Byte" | "Int8" => HirTypeKind::SignedInt(8),
            "short" | "Short" | "Int16" => HirTypeKind::SignedInt(16),
            "int" | "Int" | "Int32" => HirTypeKind::SignedInt(32),
            "long" | "Long" | "Int64" => HirTypeKind::SignedInt(64),
            "uint" | "UInt32" => HirTypeKind::UnsignedInt(32),
            "ulong" | "UInt64" => HirTypeKind::UnsignedInt(64),
            "float" | "Float" => HirTypeKind::Float(32),
            "double" | "Double" => HirTypeKind::Float(64),
            "bool" | "boolean" | "Boolean" | "Bool" => HirTypeKind::Bool,
            "char" | "Char" | "Character" => HirTypeKind::Char,
            "void" | "Unit" | "Void" => HirTypeKind::Void,
            _ => HirTypeKind::Named,
        },
        "python" => match s {
            "int" => HirTypeKind::SignedInt(0),
            "float" => HirTypeKind::Float(64),
            "bool" => HirTypeKind::Bool,
            "None" => HirTypeKind::Void,
            _ => HirTypeKind::Named,
        },
        _ => HirTypeKind::Named,
    }
}

/// Extracts a compile-time constant fixed array length from a C/C++ declarator line
/// such as `char buf[64];` for variable `var`.
pub fn parse_c_fixed_array_len(decl_text: &str, var: &str) -> Option<usize> {
    let needle = format!("{var}[");
    let pos = decl_text.find(&needle)?;
    let rest = &decl_text[pos + needle.len()..];
    let end = rest.find(']')?;
    rest[..end].trim().parse::<usize>().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_c_rust_go_and_python_types() {
        assert_eq!(classify_type("c", "int"), HirTypeKind::SignedInt(32));
        assert_eq!(
            classify_type("c", "const int32_t"),
            HirTypeKind::SignedInt(32)
        );
        assert_eq!(classify_type("c", "size_t"), HirTypeKind::UnsignedInt(0));
        assert_eq!(classify_type("c", "char *"), HirTypeKind::Pointer);
        assert_eq!(classify_type("c", "double"), HirTypeKind::Float(64));
        assert_eq!(classify_type("c", "va_list"), HirTypeKind::Named);
        assert!(classify_type("c", "int").is_primitive_scalar());
        assert!(!classify_type("c", "va_list").is_primitive_scalar());
        assert!(!classify_type("c", "char *").is_primitive_scalar());
        assert_eq!(classify_type("rust", "i32"), HirTypeKind::SignedInt(32));
        assert_eq!(
            classify_type("rust", "[u8; 16]"),
            HirTypeKind::FixedArray(Some(16))
        );
        assert_eq!(classify_type("go", "int64"), HirTypeKind::SignedInt(64));
        assert_eq!(classify_type("python", "int"), HirTypeKind::SignedInt(0));
        assert_eq!(parse_c_fixed_array_len("char buf[16];", "buf"), Some(16));
        assert_eq!(parse_c_fixed_array_len("char *p;", "p"), None);
    }
}
