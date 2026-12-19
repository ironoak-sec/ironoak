//! Pure language-specification type classification and arithmetic semantics
//! for [`crate::HirFile`] declarations.
//!
//! Maps raw syntactic type annotations (`ty: Option<String>`) across languages
//! into a uniform, language-neutral [`HirType`] / [`HirTypeKind`] and exposes
//! host-language [`LanguageSemantics`] without any domain-specific analysis logic.

/// Language-neutral syntactic classification of a declared type annotation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HirTypeKind {
    /// Fixed-width signed integer (`bits`: 8, 16, 32, 64, 128, or 0 for target-dependent/bigint).
    SignedInt(u8),
    /// Fixed-width unsigned integer (`bits`: 8, 16, 32, 64, 128, or 0 for `size_t`/`usize`).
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

    /// Returns the bit width for fixed-width numeric/bool/char types when statically known.
    pub const fn bit_width(self) -> Option<u8> {
        match self {
            Self::SignedInt(b) | Self::UnsignedInt(b) | Self::Float(b) if b > 0 => Some(b),
            Self::Bool | Self::Char => Some(8),
            _ => None,
        }
    }

    /// Returns `Some(true)` for signed ints, `Some(false)` for unsigned ints, `None` otherwise.
    pub const fn is_signed_int(self) -> Option<bool> {
        match self {
            Self::SignedInt(_) => Some(true),
            Self::UnsignedInt(_) => Some(false),
            _ => None,
        }
    }
}

/// Structured, language-neutral representation parsed from a raw syntactic type string.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct HirType {
    /// Raw source type text as written.
    pub raw: String,
    /// Underlying element/pointee/scalar kind.
    pub kind: HirTypeKind,
    /// Pointer indirection depth (`char *` => 1, `char **` => 2, `int` => 0).
    pub pointer_depth: u8,
    /// Array dimensions from outer to inner (`char[64]` => `[Some(64)]`, `int[4][8]` => `[Some(4), Some(8)]`, `[]byte` => `[None]`).
    pub array_dims: Vec<Option<usize>>,
    /// Explicitly nullable (`T?`, `?T`, `Option<T>`, `T | null`, `T | undefined`, or raw pointer).
    pub is_nullable: bool,
    /// Explicit `const` / `readonly` qualifier.
    pub is_const: bool,
    /// Reference/borrow type (`T&`, `&T`, `&mut T`, `inout T`, `ref T`).
    pub is_reference: bool,
    /// Mutable reference or mutable raw pointer (`&mut T`, `*mut T`, non-const `T&`, `inout T`, `ref T`).
    pub is_mutable_ref: bool,
}

impl HirType {
    /// Returns true iff this type is a raw pointer (`pointer_depth > 0`).
    pub const fn is_pointer(&self) -> bool {
        self.pointer_depth > 0
    }

    /// Returns true iff this type has at least one array/slice dimension.
    pub fn is_array(&self) -> bool {
        !self.array_dims.is_empty()
    }

    /// Returns the outermost fixed compile-time array length when known.
    pub fn fixed_array_len(&self) -> Option<usize> {
        self.array_dims.first().copied().flatten()
    }

    /// Returns the scalar bit width if this is a non-pointer, non-array fixed-width scalar.
    pub fn bit_width(&self) -> Option<u8> {
        if self.pointer_depth > 0 || !self.array_dims.is_empty() {
            return None;
        }
        self.kind.bit_width()
    }

    /// Returns `Some(true)` for signed integer, `Some(false)` for unsigned integer, `None` otherwise.
    pub fn is_signed_int(&self) -> Option<bool> {
        if self.pointer_depth > 0 || !self.array_dims.is_empty() {
            return None;
        }
        self.kind.is_signed_int()
    }

    /// Returns true iff this is a direct (non-pointer, non-array) primitive scalar.
    pub fn is_primitive_scalar(&self) -> bool {
        self.pointer_depth == 0 && self.array_dims.is_empty() && self.kind.is_primitive_scalar()
    }

    /// Returns the canonical byte size of the element/scalar on 64-bit LP64/LLP64 targets when known.
    pub fn element_byte_size(&self) -> Option<usize> {
        if self.pointer_depth > 0 {
            return Some(8);
        }
        match self.kind {
            HirTypeKind::SignedInt(b) | HirTypeKind::UnsignedInt(b) | HirTypeKind::Float(b)
                if b > 0 =>
            {
                Some((b / 8) as usize)
            }
            HirTypeKind::SignedInt(0) | HirTypeKind::UnsignedInt(0) => None,
            HirTypeKind::Bool | HirTypeKind::Char => Some(1),
            HirTypeKind::Pointer => Some(8),
            _ => None,
        }
    }
}

/// Host-language integer overflow semantics according to the language specification.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum IntOverflowBehavior {
    /// Signed integer overflow is Undefined Behavior (C, C++).
    UndefinedBehavior,
    /// Two's-complement wraparound (unsigned C/C++, Go, Java, unchecked C#, PHP bit-ops).
    Wrap,
    /// Traps/panics on overflow (Swift default, Rust debug/checked).
    Trap,
    /// Arbitrary-precision integer — cannot overflow (Python, Ruby).
    ArbitraryPrecision,
    /// IEEE-754 float64 number — loses integer precision past 2^53 (JS, TS).
    Float64,
}

/// Pure language-specification execution semantics for value/bounds and lifecycle reasoning.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct LanguageSemantics {
    pub signed_int_overflow: IntOverflowBehavior,
    pub unsigned_int_overflow: IntOverflowBehavior,
    /// Bit width of the language's default `int` type (`None` for arbitrary-precision or float64).
    pub default_int_bits: Option<u8>,
    /// Whether the language exposes manual heap deallocation (`free`, `delete`).
    pub has_manual_memory: bool,
    /// Whether raw/reference values can be null by default.
    pub has_null_pointers: bool,
    /// Whether array/slice indexing is bounds-checked by the runtime.
    pub bounds_checked_indexing: bool,
    /// Whether local values run deterministic destructors (`Drop` / C++ RAII) on scope exit.
    pub raii_scope_drop: bool,
}

/// Returns the specification-defined [`LanguageSemantics`] for an Ironoak language mode.
pub const fn language_semantics(language: &str) -> LanguageSemantics {
    match language.as_bytes() {
        b"c" => LanguageSemantics {
            signed_int_overflow: IntOverflowBehavior::UndefinedBehavior,
            unsigned_int_overflow: IntOverflowBehavior::Wrap,
            default_int_bits: Some(32),
            has_manual_memory: true,
            has_null_pointers: true,
            bounds_checked_indexing: false,
            raii_scope_drop: false,
        },
        b"cpp" => LanguageSemantics {
            signed_int_overflow: IntOverflowBehavior::UndefinedBehavior,
            unsigned_int_overflow: IntOverflowBehavior::Wrap,
            default_int_bits: Some(32),
            has_manual_memory: true,
            has_null_pointers: true,
            bounds_checked_indexing: false,
            raii_scope_drop: true,
        },
        b"rust" => LanguageSemantics {
            signed_int_overflow: IntOverflowBehavior::Trap,
            unsigned_int_overflow: IntOverflowBehavior::Trap,
            default_int_bits: Some(32),
            has_manual_memory: false,
            has_null_pointers: false,
            bounds_checked_indexing: true,
            raii_scope_drop: true,
        },
        b"go" => LanguageSemantics {
            signed_int_overflow: IntOverflowBehavior::Wrap,
            unsigned_int_overflow: IntOverflowBehavior::Wrap,
            default_int_bits: Some(64),
            has_manual_memory: false,
            has_null_pointers: true,
            bounds_checked_indexing: true,
            raii_scope_drop: false,
        },
        b"java" | b"csharp" => LanguageSemantics {
            signed_int_overflow: IntOverflowBehavior::Wrap,
            unsigned_int_overflow: IntOverflowBehavior::Wrap,
            default_int_bits: Some(32),
            has_manual_memory: false,
            has_null_pointers: true,
            bounds_checked_indexing: true,
            raii_scope_drop: false,
        },
        b"kotlin" => LanguageSemantics {
            signed_int_overflow: IntOverflowBehavior::Wrap,
            unsigned_int_overflow: IntOverflowBehavior::Wrap,
            default_int_bits: Some(32),
            has_manual_memory: false,
            has_null_pointers: false,
            bounds_checked_indexing: true,
            raii_scope_drop: false,
        },
        b"swift" => LanguageSemantics {
            signed_int_overflow: IntOverflowBehavior::Trap,
            unsigned_int_overflow: IntOverflowBehavior::Trap,
            default_int_bits: Some(64),
            has_manual_memory: false,
            has_null_pointers: false,
            bounds_checked_indexing: true,
            raii_scope_drop: true,
        },
        b"python" | b"ruby" => LanguageSemantics {
            signed_int_overflow: IntOverflowBehavior::ArbitraryPrecision,
            unsigned_int_overflow: IntOverflowBehavior::ArbitraryPrecision,
            default_int_bits: None,
            has_manual_memory: false,
            has_null_pointers: true,
            bounds_checked_indexing: true,
            raii_scope_drop: false,
        },
        b"javascript" | b"typescript" => LanguageSemantics {
            signed_int_overflow: IntOverflowBehavior::Float64,
            unsigned_int_overflow: IntOverflowBehavior::Float64,
            default_int_bits: None,
            has_manual_memory: false,
            has_null_pointers: true,
            bounds_checked_indexing: false,
            raii_scope_drop: false,
        },
        b"php" | b"php_only" => LanguageSemantics {
            signed_int_overflow: IntOverflowBehavior::Float64,
            unsigned_int_overflow: IntOverflowBehavior::Float64,
            default_int_bits: Some(64),
            has_manual_memory: false,
            has_null_pointers: true,
            bounds_checked_indexing: true,
            raii_scope_drop: false,
        },
        _ => LanguageSemantics {
            signed_int_overflow: IntOverflowBehavior::Wrap,
            unsigned_int_overflow: IntOverflowBehavior::Wrap,
            default_int_bits: Some(64),
            has_manual_memory: false,
            has_null_pointers: true,
            bounds_checked_indexing: true,
            raii_scope_drop: false,
        },
    }
}

/// Classifies a raw syntactic type string according to `language`'s specification.
pub fn classify_type(language: &str, raw_ty: &str) -> HirTypeKind {
    let parsed = parse_type(language, raw_ty);
    if parsed.pointer_depth > 0 {
        return HirTypeKind::Pointer;
    }
    if !parsed.array_dims.is_empty() {
        return HirTypeKind::FixedArray(parsed.array_dims[0]);
    }
    parsed.kind
}

use std::collections::VecDeque;

const MAX_ARRAY_DIMS: usize = 256;

/// Parses a raw syntactic type string into a structured [`HirType`].
pub fn parse_type(language: &str, raw_ty: &str) -> HirType {
    let raw_trimmed = raw_ty.trim();
    let mut out = HirType {
        raw: raw_trimmed.to_string(),
        kind: HirTypeKind::Named,
        pointer_depth: 0,
        array_dims: Vec::new(),
        is_nullable: false,
        is_const: false,
        is_reference: false,
        is_mutable_ref: false,
    };
    if raw_trimmed.is_empty() {
        return out;
    }

    let mut s = raw_trimmed;

    // Handle TypeScript / Python / PHP nullable unions: `T | null`, `T | undefined`, `T | None`
    if s.contains('|') {
        let mut single_non_null = None;
        let mut multiple = false;
        for part in s.split('|') {
            let p = part.trim();
            if matches!(p, "null" | "undefined" | "None" | "nil") {
                out.is_nullable = true;
            } else if !p.is_empty() {
                if single_non_null.is_some() {
                    multiple = true;
                } else {
                    single_non_null = Some(p);
                }
            }
        }
        if !multiple && let Some(only) = single_non_null {
            s = only;
        }
    }

    // Strip leading PHP/Swift/Kotlin/C# nullable `?T` or trailing `T?`
    if let Some(rest) = s.strip_prefix('?') {
        out.is_nullable = true;
        s = rest.trim();
    }
    while let Some(rest) = s.strip_suffix('?') {
        out.is_nullable = true;
        s = rest.trim();
    }

    // Unwrap `Option<T>`, `Optional[T]`, `Optional<T>`, `std::optional<T>`
    if let Some(inner) = unwrap_optional_wrapper(s) {
        out.is_nullable = true;
        s = inner;
    }

    // Leading parameter/type qualifiers (`const`, `readonly`, `volatile`, `register`, `restrict`, `final`, `inout`, `ref`, `out`, `in`)
    loop {
        let trimmed = s.trim_start();
        if let Some(rest) = strip_kw_prefix(trimmed, "const")
            .or_else(|| strip_kw_prefix(trimmed, "readonly"))
            .or_else(|| strip_kw_prefix(trimmed, "final"))
        {
            out.is_const = true;
            s = rest;
        } else if let Some(rest) = strip_kw_prefix(trimmed, "volatile")
            .or_else(|| strip_kw_prefix(trimmed, "register"))
            .or_else(|| strip_kw_prefix(trimmed, "restrict"))
        {
            s = rest;
        } else if let Some(rest) =
            strip_kw_prefix(trimmed, "inout").or_else(|| strip_kw_prefix(trimmed, "ref"))
        {
            out.is_reference = true;
            out.is_mutable_ref = true;
            s = rest;
        } else if let Some(rest) = strip_kw_prefix(trimmed, "out") {
            out.is_reference = true;
            out.is_mutable_ref = true;
            s = rest;
        } else if let Some(rest) = strip_kw_prefix(trimmed, "in") {
            out.is_reference = true;
            s = rest;
        } else {
            break;
        }
    }

    // Leading Rust references (`&mut T`, `&'a mut T`, `&T`) and raw pointers (`*mut T`, `*const T`)
    loop {
        let trimmed = s.trim_start();
        if let Some(rest) = trimmed.strip_prefix("&mut ") {
            out.is_reference = true;
            out.is_mutable_ref = true;
            s = rest.trim_start();
        } else if let Some(rest) = trimmed.strip_prefix('&') {
            out.is_reference = true;
            let mut r = rest.trim_start();
            // Skip Rust lifetime `'a`
            if r.starts_with('\'') {
                r = r
                    .split_once(char::is_whitespace)
                    .map(|(_, tail)| tail.trim_start())
                    .unwrap_or("");
            }
            if let Some(after_mut) = strip_kw_prefix(r, "mut") {
                out.is_mutable_ref = true;
                s = after_mut;
            } else {
                s = r;
            }
        } else if let Some(rest) = trimmed.strip_prefix("*mut ") {
            out.pointer_depth = out.pointer_depth.saturating_add(1);
            out.is_nullable = true;
            out.is_mutable_ref = true;
            s = rest.trim_start();
        } else if let Some(rest) = trimmed.strip_prefix("*const ") {
            out.pointer_depth = out.pointer_depth.saturating_add(1);
            out.is_nullable = true;
            out.is_const = true;
            s = rest.trim_start();
        } else if let Some(rest) = trimmed.strip_prefix('*') {
            // Go `*T` or prefix pointer
            out.pointer_depth = out.pointer_depth.saturating_add(1);
            out.is_nullable = true;
            s = rest.trim_start();
        } else {
            break;
        }
    }

    // Rust `[T; N]` or `[T]` array/slice
    if language == "rust" && s.starts_with('[') && s.ends_with(']') {
        let inner = &s[1..s.len() - 1];
        if let Some((elem, len_s)) = inner.rsplit_once(';') {
            out.array_dims.push(parse_array_len(len_s));
            s = elem.trim();
        } else {
            out.array_dims.push(None);
            s = inner.trim();
        }
    }

    // Go leading `[N]T` or `[]T`
    if language == "go" {
        while s.starts_with('[') {
            if let Some(close) = s.find(']') {
                let inside = s[1..close].trim();
                let len = if inside.is_empty() {
                    None
                } else {
                    parse_array_len(inside)
                };
                if out.array_dims.len() < MAX_ARRAY_DIMS {
                    out.array_dims.push(len);
                }
                s = s[close + 1..].trim();
            } else {
                break;
            }
        }
    }

    // Trailing C/C++/Java/C#/TS array brackets `T[64]`, `T[4][8]`, `T[]`
    // Scan backward stopping at `]` or `[` so nested/malformed brackets stay O(N).
    let mut trailing_dims = VecDeque::new();
    loop {
        let trimmed = s.trim_end();
        let Some(without_close) = trimmed.strip_suffix(']') else {
            break;
        };
        let mut open = None;
        for (idx, b) in without_close.bytes().enumerate().rev() {
            if b == b'[' {
                open = Some(idx);
                break;
            }
            if b == b']' {
                break;
            }
        }
        let Some(open) = open else {
            break;
        };
        let inside = without_close[open + 1..].trim();
        let len = if inside.is_empty() {
            None
        } else {
            inside.split(';').next_back().and_then(parse_array_len)
        };
        if trailing_dims.len() == MAX_ARRAY_DIMS {
            trailing_dims.pop_front();
        }
        trailing_dims.push_back(len);
        s = without_close[..open].trim_end();
    }
    let remaining_dims = MAX_ARRAY_DIMS.saturating_sub(out.array_dims.len());
    out.array_dims
        .extend(trailing_dims.into_iter().rev().take(remaining_dims));

    // Trailing C/C++ references (`&&`, `&`), pointers (`*`, `* const`), and `const`
    loop {
        let trimmed = s.trim_end();
        if let Some(rest) = trimmed.strip_suffix("&&") {
            out.is_reference = true;
            out.is_mutable_ref = !out.is_const;
            s = rest.trim_end();
        } else if let Some(rest) = trimmed.strip_suffix('&') {
            out.is_reference = true;
            out.is_mutable_ref = !out.is_const;
            s = rest.trim_end();
        } else if let Some(rest) = trimmed.strip_suffix('*') {
            out.pointer_depth = out.pointer_depth.saturating_add(1);
            out.is_nullable = true;
            s = rest.trim_end();
        } else if let Some(rest) = strip_kw_suffix(trimmed, "const") {
            out.is_const = true;
            s = rest;
        } else if let Some(rest) =
            strip_kw_suffix(trimmed, "restrict").or_else(|| strip_kw_suffix(trimmed, "volatile"))
        {
            s = rest;
        } else {
            break;
        }
    }

    // Final nullable `?` check after stripping array/ref wrappers
    if let Some(rest) = s.strip_suffix('?') {
        out.is_nullable = true;
        s = rest.trim();
    }

    out.kind = classify_base_scalar(language, s.trim());
    out
}

fn unwrap_optional_wrapper(s: &str) -> Option<&str> {
    for (open, close) in [
        ("Option<", ">"),
        ("Optional<", ">"),
        ("Optional[", "]"),
        ("std::optional<", ">"),
        ("optional<", ">"),
        ("Nullable<", ">"),
    ] {
        if let Some(rest) = s.strip_prefix(open)
            && let Some(inner) = rest.strip_suffix(close)
        {
            return Some(inner.trim());
        }
    }
    None
}

fn strip_kw_prefix<'a>(s: &'a str, kw: &str) -> Option<&'a str> {
    let rest = s.strip_prefix(kw)?;
    let first = rest.chars().next()?;
    if first.is_ascii_whitespace() {
        Some(rest.trim_start())
    } else {
        None
    }
}

fn strip_kw_suffix<'a>(s: &'a str, kw: &str) -> Option<&'a str> {
    let rest = s.strip_suffix(kw)?;
    let last = rest.chars().next_back()?;
    if last.is_ascii_whitespace() || last == '*' {
        Some(rest.trim_end())
    } else {
        None
    }
}

fn parse_array_len(raw: &str) -> Option<usize> {
    let s = raw.trim();
    if s.is_empty() {
        return None;
    }
    let mut val = 0usize;
    let mut saw_digit = false;
    for b in s.bytes() {
        if b == b'_' {
            continue;
        }
        if !b.is_ascii_digit() {
            return None;
        }
        saw_digit = true;
        val = val.checked_mul(10)?.checked_add((b - b'0') as usize)?;
    }
    saw_digit.then_some(val)
}

fn classify_base_scalar(language: &str, s: &str) -> HirTypeKind {
    // Normalize repeated whitespace for multi-word C/C++ types like `unsigned   long long`
    // without heap allocation; all known scalar spellings fit in 32 bytes.
    let mut norm_buf = [0u8; 32];
    let s = if s.contains("  ") {
        let mut len = 0usize;
        for (i, w) in s.split_whitespace().enumerate() {
            if i > 0 {
                if len >= norm_buf.len() {
                    return HirTypeKind::Named;
                }
                norm_buf[len] = b' ';
                len += 1;
            }
            if len + w.len() > norm_buf.len() || !w.is_ascii() {
                return HirTypeKind::Named;
            }
            norm_buf[len..len + w.len()].copy_from_slice(w.as_bytes());
            len += w.len();
        }
        std::str::from_utf8(&norm_buf[..len]).unwrap_or(s)
    } else {
        s
    };

    match language {
        "c" | "cpp" => match s {
            "int" | "signed" | "signed int" | "int32_t" | "int_fast32_t" | "int_least32_t" => {
                HirTypeKind::SignedInt(32)
            }
            "short" | "short int" | "signed short" | "signed short int" | "int16_t"
            | "int_fast16_t" | "int_least16_t" => HirTypeKind::SignedInt(16),
            "signed char" | "int8_t" | "int_fast8_t" | "int_least8_t" => HirTypeKind::SignedInt(8),
            "long"
            | "long int"
            | "signed long"
            | "signed long int"
            | "long long"
            | "long long int"
            | "signed long long"
            | "signed long long int"
            | "int64_t"
            | "intmax_t"
            | "ssize_t"
            | "ptrdiff_t"
            | "intptr_t"
            | "off_t" => HirTypeKind::SignedInt(64),
            "__int128" | "__int128_t" => HirTypeKind::SignedInt(128),
            "unsigned" | "unsigned int" | "uint32_t" | "uint_fast32_t" | "uint_least32_t"
            | "char32_t" => HirTypeKind::UnsignedInt(32),
            "unsigned short" | "unsigned short int" | "uint16_t" | "uint_fast16_t"
            | "uint_least16_t" | "char16_t" => HirTypeKind::UnsignedInt(16),
            "unsigned char" | "uint8_t" | "uint_fast8_t" | "uint_least8_t" => {
                HirTypeKind::UnsignedInt(8)
            }
            "unsigned long"
            | "unsigned long int"
            | "unsigned long long"
            | "unsigned long long int"
            | "uint64_t"
            | "uintmax_t" => HirTypeKind::UnsignedInt(64),
            "unsigned __int128" | "__uint128_t" => HirTypeKind::UnsignedInt(128),
            "size_t" | "uintptr_t" => HirTypeKind::UnsignedInt(0),
            "float" => HirTypeKind::Float(32),
            "double" | "long double" => HirTypeKind::Float(64),
            "bool" | "_Bool" => HirTypeKind::Bool,
            "char" | "wchar_t" => HirTypeKind::Char,
            "void" => HirTypeKind::Void,
            _ => HirTypeKind::Named,
        },
        "rust" => match s {
            "i8" => HirTypeKind::SignedInt(8),
            "i16" => HirTypeKind::SignedInt(16),
            "i32" => HirTypeKind::SignedInt(32),
            "i64" | "isize" => HirTypeKind::SignedInt(64),
            "i128" => HirTypeKind::SignedInt(128),
            "u8" => HirTypeKind::UnsignedInt(8),
            "u16" => HirTypeKind::UnsignedInt(16),
            "u32" => HirTypeKind::UnsignedInt(32),
            "u64" => HirTypeKind::UnsignedInt(64),
            "u128" => HirTypeKind::UnsignedInt(128),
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
            "int" | "Int" | "Int32" | "Integer" => HirTypeKind::SignedInt(32),
            "long" | "Long" | "Int64" => HirTypeKind::SignedInt(64),
            "UByte" | "UInt8" => HirTypeKind::UnsignedInt(8),
            "ushort" | "UShort" | "UInt16" => HirTypeKind::UnsignedInt(16),
            "uint" | "UInt" | "UInt32" => HirTypeKind::UnsignedInt(32),
            "ulong" | "ULong" | "UInt64" => HirTypeKind::UnsignedInt(64),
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
        "javascript" | "typescript" => match s {
            "number" => HirTypeKind::Float(64),
            "bigint" => HirTypeKind::SignedInt(0),
            "boolean" => HirTypeKind::Bool,
            "void" | "undefined" | "null" | "never" => HirTypeKind::Void,
            _ => HirTypeKind::Named,
        },
        "php" | "php_only" => match s {
            "int" | "integer" => HirTypeKind::SignedInt(64),
            "float" | "double" => HirTypeKind::Float(64),
            "bool" | "boolean" => HirTypeKind::Bool,
            "void" | "null" | "never" => HirTypeKind::Void,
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

    #[test]
    fn parses_structured_pointers_arrays_refs_and_nullability() {
        let p = parse_type("c", "const char **");
        assert_eq!(p.kind, HirTypeKind::Char);
        assert_eq!(p.pointer_depth, 2);
        assert!(p.is_const);
        assert!(p.is_nullable);
        assert!(p.is_pointer());

        let arr = parse_type("c", "int[4][8]");
        assert_eq!(arr.kind, HirTypeKind::SignedInt(32));
        assert_eq!(arr.array_dims, vec![Some(4), Some(8)]);
        assert_eq!(arr.fixed_array_len(), Some(4));

        let r_mut = parse_type("rust", "&mut u32");
        assert_eq!(r_mut.kind, HirTypeKind::UnsignedInt(32));
        assert!(r_mut.is_reference);
        assert!(r_mut.is_mutable_ref);

        let r_opt = parse_type("rust", "Option<i64>");
        assert_eq!(r_opt.kind, HirTypeKind::SignedInt(64));
        assert!(r_opt.is_nullable);
        assert_eq!(r_opt.bit_width(), Some(64));

        let ts_null = parse_type("typescript", "number | null");
        assert_eq!(ts_null.kind, HirTypeKind::Float(64));
        assert!(ts_null.is_nullable);

        let php_null = parse_type("php", "?int");
        assert_eq!(php_null.kind, HirTypeKind::SignedInt(64));
        assert!(php_null.is_nullable);

        let go_arr = parse_type("go", "[16]byte");
        assert_eq!(go_arr.kind, HirTypeKind::UnsignedInt(8));
        assert_eq!(go_arr.array_dims, vec![Some(16)]);

        let kt_null = parse_type("kotlin", "Int?");
        assert_eq!(kt_null.kind, HirTypeKind::SignedInt(32));
        assert!(kt_null.is_nullable);

        assert_eq!(
            language_semantics("c").signed_int_overflow,
            IntOverflowBehavior::UndefinedBehavior
        );
        assert_eq!(
            language_semantics("python").signed_int_overflow,
            IntOverflowBehavior::ArbitraryPrecision
        );
        assert!(language_semantics("cpp").raii_scope_drop);
        assert!(!language_semantics("c").bounds_checked_indexing);
    }
}
