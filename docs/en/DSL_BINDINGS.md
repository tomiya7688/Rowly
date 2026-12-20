# Rowly DSL Variables, Constants, and Reassignment

The Japanese version of this document is the canonical source for the declaration, binding, and scope specification of Issue #53. Freezing the whole DSL 1.0 specification is a separate implementation unit under Issue #55 and is not considered complete by this change.

## Declaration and reassignment

```text
VAR count = Integer("0")
CONST increment = Integer("2")
count = count + increment
```

`VAR name = expression` declares a name that can be reassigned. `CONST name = expression` declares a name that cannot be reassigned after initialization. Both require an initial value, and the initializer expression is evaluated once when execution reaches the declaration. `CONST` does not require a compile-time constant and can also receive function return values and objects.

Reassignment is written `name = expression`. Undeclared names are never created implicitly. As before, keywords and the alphabetic parts of identifiers are case-insensitive for ASCII, and spaces or tabs are allowed right after `VAR` / `CONST`. Identifiers follow the existing rule: the first character is a letter or `_`, and later characters are letters, digits, or `_`. Japanese identifiers can also be used.

`Self`, `Super`, `true`, `false`, `VAR`, `CONST`, `LET`, `DIM`, `Text`, `Number`, and `Boolean` cannot be used as names of variables, parameters, or loop variables. `Text` / `Number` / `Boolean` are reserved as the namespaces of the 1.0 standard functions. Replacing `Self` by assignment is also a syntax error. Editing an existing field, such as `Self.value = ...`, is a separate operation.

## Value types

This change adds mutability to declarations and does not change literals or CSV type inference. As before, use the explicit conversions `Integer(...)` / `Decimal(...)` for numeric operations and `Boolean(...)` for Booleans.

For example, the `0` in `VAR count = 0` is kept as an existing string literal. To perform integer addition, write `VAR count = Integer("0")`. `CONST code = "001"` preserves the leading zeros. Reassigning a `VAR` also performs no implicit conversion and takes the runtime value obtained from the right-hand side as it is.

## Scope

A declaration creates a new binding in the current scope. Redeclaring the same name in the same scope is an error for any combination of `VAR` / `CONST`. This prevents a loophole where a `CONST` is redeclared to change its mutability.

A declaration in an inner scope may shadow a binding of the same name in an outer scope. Even then, the outer value and mutability are unchanged. While the initializer is being evaluated, the new binding is not yet registered, so an outer value of the same name can be referenced if one is visible. If no value is visible, a self-reference is also an undeclared-name error.

Reassignment looks up the innermost binding that is currently visible and updates it. If there is no declaration of the same name in the inner scope, an explicit reassignment to an outer `VAR` is also possible, but it is an error if the outer binding is a `CONST`. The existing call-time scope lookup is kept, and neither closures nor a new static scope resolution scheme are introduced.

### Functions, methods, and constructors

A new local scope is created for each call of a function, a method, or `Init`. Parameters are mutable local bindings, and to put a new value in them, write `value = ...`. Do not redeclare a parameter of the same name with `VAR` / `CONST`.

Local declarations are discarded at the end and do not leak outward. The scope is also removed when exiting through `Return` or an execution error. The same rules apply to inheritance and `Super` calls. The implicit `Self` during method execution is a non-reassignable binding and keeps pointing to the original object.

### If / Else

`If` / `Else` share the existing scope and do not create a new one. A variable declared in the branch that was executed is visible to the rest of that scope. Declarations and initialization are not performed in a branch that is not executed. However, syntax errors such as removed syntax are detected at parse time even inside functions or branches that are never executed.

### For / Next

A new scope is created for each iteration, and the loop variable and any `VAR` / `CONST` inside the iteration are placed there. Because it is discarded at the end of each iteration, writing `CONST current = row` in the loop every time is not a redeclaration in the same scope. Local values are not carried over between iterations and do not leak outward after the loop ends. Nested loops follow the same rules.

```text
VAR total = Integer("0")
For row = Integer("2") To RowCount()
    CONST score = Integer(CellValueByHeader(row, "Score"))
    total = total + score
Next row
```

Declare values that must persist across iterations, such as totals, before the loop. Processing that depended on local values remaining between iterations in the old implementation should be migrated to this form. The number of times the start value, end value, and Step are evaluated, and the progression rules of numeric loops, are unchanged. Assigning to the exposed loop variable changes only the value within that iteration and does not change the internal counter that determines the next iteration.

## CONST and objects

`CONST` only prohibits rebinding the name and does not recursively freeze the fields of the referenced object. Existing object identity and aliasing are preserved.

```text
Class Box
    Field value = "initial"
End Class

CONST box = New Box()
VAR alias = box
alias.value = "updated"
VAR current = box.value
```

In this example, `current` becomes `updated`. `box = New Box()` is a constant-reassignment error, but `box.value = ...` and changes through methods are not prohibited. Writing an object itself into a CSV cell remains prohibited as before.

## Errors and side effects

Reassigning an undeclared name is reported as `ExecutionError::UnknownVariable`, reassigning a constant as `ConstantAssignment`, and redeclaring in the same scope as `DuplicateVariable`. The existence, mutability, and redeclaration of the target are verified before the right-hand side is evaluated.

Therefore, for a prohibited `fixed = TouchCsv()`, `TouchCsv()` is not called. However, this change does not automatically roll back a CSV edit if the right-hand side itself fails midway, or a CSV edit completed by an earlier statement. CSV edits and history use the existing process API, and starting, committing, and rolling back a transaction also follow the existing explicit operations. Variable declarations and reassignments by themselves do not change the CSV contents, the save format, or the dirty state.

## Migrating from the old syntax

Old `LET` / `DIM` declarations are syntax errors regardless of case. The same text inside strings or comments is not changed.

Replace the creation of a new name with `VAR name = value`, or with `CONST name = value` if reassignment is not needed. For values that were re-set repeatedly in the same scope, make the second and later ones `name = value`. Do not attach a declaration keyword when putting a new value into an existing parameter either.

In the Rust API, the old `Statement::Let` is removed and split into `Statement::Declare { kind, name, value }` and `Statement::Assign { name, value }`. `DeclarationKind` is exported from the DSL module. `ExecutionEvent::VariableSet` is generated for both declarations and reassignments, as before.

## Verification targets

The dedicated test `src/rowly_dsl/tests_bindings.rs` verifies the AST, case and whitespace, reassignment, constant protection, prevention of right-hand-side side effects, duplicate declarations, locals and parameters, outer bindings, iteration and Return, inheritance and constructors, aliasing, rejection of the old syntax, reserved names, and references to uninitialized names. All existing DSL tests have also been migrated to the new declaration syntax, and regressions in arithmetic, conditions, cell operations, history, and so on continue to be checked.

Migration to namespaced standard functions, freezing the whole language specification, and the GUI are not included in this implementation unit.
