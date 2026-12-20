# Rowly DSL 1.0 Standard Functions

The Japanese version of this document is the canonical source for the standard predicate functions and namespaces of Rowly DSL 1.0.

## Policy

Domain-specific predicate functions are not placed in the global scope. They are called from standard namespaces grouped by purpose.

```text
Text.Contains(value, needle)
Text.StartsWith(value, prefix)
Text.EndsWith(value, suffix)
Text.IsJapanese(value)

Number.IsInteger(value)
Number.IsDecimal(value)

Boolean.IsValid(value)
```

Function names and namespace names are case-insensitive for ASCII letters. Every function returns a Boolean, so it can be used directly in a condition, as in `If Text.IsJapanese(value) Then`.

## Text

### Text.Contains(value, needle)

Requires String for both arguments and returns true when `value` contains `needle`. No implicit number-to-string conversion is performed.

### Text.StartsWith(value, prefix)

Requires String for both arguments and tests for a prefix match.

### Text.EndsWith(value, suffix)

Requires String for both arguments and tests for a suffix match.

### Text.IsJapanese(value)

Requires a String and returns true when it contains at least one character in the covered ranges: hiragana, katakana, half-width katakana, and CJK Unified and Compatibility Ideographs. The CSV value is not changed.

## Number

### Number.IsInteger(value)

An Integer runtime value returns true. A String returns true when it can be explicitly interpreted as an `i64`. Anything else returns false. The value is not converted to Integer and the CSV is not rewritten.

### Number.IsDecimal(value)

An Integer or Decimal runtime value returns true. A String returns true when it can be interpreted as a finite `f64`. Anything else returns false.

## Boolean

### Boolean.IsValid(value)

A Boolean runtime value returns true. A String returns true only when it is `true` or `false`, ignoring ASCII case. Anything else returns false.

`Boolean(...)` is the existing explicit conversion function, whereas `Boolean.IsValid(...)` is a non-destructive check. Their responsibilities differ.

## Name resolution

`Text`, `Number`, and `Boolean` are reserved binding names for variables, function parameters, and For loop variables.

The parser generates `Text.Contains(...)` and similar calls as a dedicated standard-namespace AST, not as a `MethodCall` on a user object. The runtime also resolves them through a dedicated standard function table, so they are never mixed with method lookup on user class instances.

Defining a class with the same name is allowed. For example, if an instance of `Class Text` is bound to `tool`, then `tool.Contains(...)` is a user method, while `Text.Contains(...)` is always treated as a standard function.

## Former global functions

The following former global predicate builtins are not provided in Rowly DSL 1.0.

```text
Contains(...)
StartsWith(...)
EndsWith(...)
IsJapanese(...)
IsInteger(...)
IsDecimal(...)
IsBoolean(...)
```

Creating a user-defined function with the same name is not prevented. However, it is resolved as an ordinary user function, not as a standard function.

## Errors

An unknown standard function produces an explicit error that includes the namespace and function name, such as `Text.Unknown`. An argument-count error also reports the full name, such as `Text.Contains`.

Passing a non-String to a Text function produces a type error without implicit conversion. The Number and Boolean predicate functions return false according to the rules above.

## Source of truth

Standard predicate functions only inspect the meaning of a value and never change the canonical CSV strings. Any operation that needs to act on the CSV continues to go through the process API.
