# Rowly DSL Grammar Reference

This document is the **canonical reference (Japanese original; this is its English translation)** for looking up the currently implemented Rowly DSL 1.0 syntax. Conformance checking and specification freeze for all syntax are handled separately in #55. It describes implemented semantics only and does not mix in unimplemented future syntax.

The canonical sources for declarations and bindings are [DSL_BINDINGS.md](DSL_BINDINGS.md), and for the standard predicate functions [DSL_STANDARD_LIBRARY.md](DSL_STANDARD_LIBRARY.md). This document is an index into them and a pointer to the other implemented syntax.

## Index

- [Lines, comments, and identifiers](#source), [Literals and value types](#values), [Explicit conversions](#conversions)
- [VAR / CONST and reassignment](#bindings), [Scope](#scope)
- [Operators and precedence](#operators), [Comparison and logical conditions](#conditions)
- [If / Else](#if), [For / Next](#for)
- [Function definition and calls](#functions), [Return](#return)
- [Class / Field / Method / New](#classes), [Self / Init](#self-init), [Inheritance / Super](#inheritance)
- [Standard namespaces](#standard-functions)
- [A1 cells and ranges](#cells), [Row/column counts and dynamic coordinates](#dimensions), [Header names](#headers), [Column checks](#column-checks), [Validation rules](#validation-rules)
- [Transactions](#transactions), [Values written to CSV and limits](#limits), [Boundary with unimplemented syntax](#unsupported)

The explicit anchor IDs are for references from the in-app Help. Keep the IDs even if the heading text changes.

The `rowly` code blocks in this document are minimal examples, each runnable independently, with the following CSV open. The CSV is the canonical source, and DSL variables and objects are values that exist only during execution. The Rust entry point for running code is `rowly_dsl::run(source, &mut document)`. Do not assume the CLI has a DSL execution command.

```csv
名前,状態,得点,備考
田中,未着手,10,
Alice,完了,20,
```

<a id="source"></a>
## Lines, comments, and identifiers

As a rule, write one statement per line, and put the start and end of a block on separate lines. Blank lines and leading/trailing whitespace are skipped. A line beginning with `'`, a lone `Rem`, or a line beginning with `Rem ` is a comment. General line continuation, end-of-line comments, and multiple statements separated by semicolons are not provided. Only the AllowedValues list of a validation rule and an unfinished Expression logical expression can continue onto the next line.

```rowly
' 名前は実行ごとの変数
Rem 大小文字を区別しない英字キーワード
VAR 名前 = "田中"
```

The alphabetic parts of keywords and identifiers are case-insensitive for ASCII. An identifier starts with a letter or `_` and continues with letters, digits, or `_`, and Japanese can also be used. `Self` / `Super` / `true` / `false` / `VAR` / `CONST` / `LET` / `DIM` / `Text` / `Number` / `Boolean` cannot be used for variables, parameters, or loop variables. Match the whitespace in the syntax to the examples below. This is not a grammar that allows whitespace or line breaks to be inserted anywhere.

Main errors: invalid or reserved binding names, unclosed blocks, unmatched end statements. Because the whole source is parsed before execution, syntax errors in branches or functions that are not executed are also detected.

<a id="values"></a>
## Literals and value types

| Value type | How to create | Properties |
| --- | --- | --- |
| String | `"001"`, `""`, unquoted `8` / `true` / `false` | Literals and CSV reads are strings |
| Integer | `Integer("8")`, return values of row/column counts and column numbers | Signed 64-bit integer |
| Decimal | `Decimal("1.5")`, division | `f64`; conversion and binary arithmetic results must be finite |
| Boolean | `Boolean("true")`, standard predicate functions | Typed truth value |
| Object | `New ClassName(...)` | Object reference during execution |

```rowly
CONST code = "001"
VAR bareNumber = 8
VAR bareBoolean = true
VAR count = Integer("8")
VAR enabled = Boolean("true")
VAR message = "1行目\n2行目\t\"引用\"\\"
```

`8` and `true` are not Integer / Boolean literals. An unquoted identifier is a variable reference, so enclose ordinary strings in double quotes. Inside a string, `\n` / `\t` / `\"` / `\\` are interpreted. Any other `\x` becomes `x` with the backslash removed in the current parser. The CSV quote escape `""` and the DSL `\"` are separate rules.

Main errors: unclosed quotes, extra characters after a closing quote, unknown variables. A string itself is not split across multiple lines in the source; write a line break as `\n`.

<a id="conversions"></a>
## Explicit conversions

| Syntax (one argument each) | Accepted values | Minimal example |
| --- | --- | --- |
| `Integer(value)` | Integer, or a String interpretable as `i64` | `Integer("10")` |
| `Decimal(value)` | Decimal, Integer, or a String interpretable as a finite `f64` | `Decimal("1.5")` |
| `Boolean(value)` | Boolean, or a String of `true` / `false` ignoring ASCII case | `Boolean("TRUE")` |
| `String(value)` | Any value other than Object | `String(Integer("10"))` |

```rowly
VAR score = Integer(CellValue("C2"))
VAR half = Decimal(score) / Integer("2")
VAR output = String(half)
```

No implicit string-to-number conversion is performed. Rounding via `Integer(Decimal(...))` and truth tests via `Boolean(Integer(...))` are also not provided.

Main errors: argument-count mismatch, source type or string that does not fit the conversion, out-of-range integers, non-finite Decimals, stringifying an Object.

<a id="bindings"></a>
## VAR / CONST and reassignment

Syntax: `VAR name = expression`, `CONST name = expression`, `name = expression`. A declaration requires an initial value. VAR can be reassigned, and CONST prohibits rebinding the name.

```rowly
VAR count = Integer("0")
CONST increment = Integer("2")
count = count + increment
```

Main errors: assigning to an undeclared name, assigning to a CONST, redeclaring in the same scope, no initial value, the old `LET` / `DIM`. Existence, mutability, and redeclaration are checked before the right-hand side is evaluated, so CSV-editing functions on the right-hand side of a rejected assignment are not executed. See [Declaration and reassignment](DSL_BINDINGS.md#declaration-and-reassignment) and [Errors and side effects](DSL_BINDINGS.md#errors-and-side-effects) for details.

<a id="scope"></a>
## Scope

| Place | Binding lifetime and reference |
| --- | --- |
| Top level | The global scope during that DSL execution |
| Function, method, Init | A local scope per call. Parameters are mutable bindings |
| If / Else | Creates no new scope; declarations in the executed branch are shared |
| For / Next | A scope per iteration. The loop variable and declarations inside the iteration are discarded at the end of the iteration |

References and reassignments are looked up starting from the innermost binding visible at call time. An outer VAR can be assigned to explicitly, and declaring the same name in an inner scope shadows the outer one. Resolution is not by closures or by static definition position alone. The call scope is also removed on Return or an execution error.

```rowly
VAR total = Integer("0")
For row = Integer("2") To RowCount()
    CONST score = Integer(CellValueByHeader(row, "得点"))
    total = total + score
Next row
```

Main errors: referencing a discarded local, redeclaring a name the same as a parameter, assigning to an outer CONST. See [Scope](DSL_BINDINGS.md#scope) for details.

<a id="operators"></a>
## Operators and precedence

| Strongest first | Syntax | Meaning |
| --- | --- | --- |
| 1 | `(expression)`, calls and member references | Parenthesized part is evaluated first |
| 2 | `-expression` | Sign inversion of a typed number |
| 3 | `left * right`, `left / right` | Multiplication and division |
| 4 | `left + right`, `left - right` | Addition and subtraction |

Binary arithmetic of the same precedence is left-associative. `+` / `-` / `*` between Integers yields Integer, combinations that include a Decimal yield Decimal, and `/` yields Decimal even between Integers. String concatenation with `+` and unary `+` are not provided.

```rowly
VAR result = Integer("2") + Integer("3") * Integer("4")
VAR grouped = (Integer("2") + Integer("3")) * Integer("4")
VAR negative = -Integer("2")
VAR quotient = Integer("5") / Integer("2")
```

Main errors: arithmetic on String / Boolean / Object, division by zero, Integer overflow, non-finite results of binary arithmetic.

<a id="conditions"></a>
## Comparison and logical conditions

Conditions are written in `If ... Then`. The comparison operators are `=` / `!=` / `<` / `<=` / `>` / `>=`. The logical connectives, strongest first, are `Not`, `And`, `Or`, and parentheses can change the order. `And` does not evaluate the right side if the left is false, and `Or` does not if the left is true. Comparisons and logical connectives are condition syntax, not currently general value expressions.

```rowly
If Integer(CellValue("C2")) >= Integer("10") And Not Boolean("false") Then
    SetCellValueAt(Integer("2"), Integer("4"), "対象")
End If
```

Strings are compared with each other as strings, and Integer / Decimal are compared as numbers. `=` / `!=` can also be used for Boolean pairs and Object identity, and equality between different types is false (a combination of Integer / Decimal is a numeric comparison). Ordering comparisons of Boolean / Object, and ordering comparisons between a String and a number, are errors. `==` / `<>` are not used as comparison syntax.

A condition without a comparison needs an expression that returns a Boolean. An unquoted `true` is also a String, so write `If Boolean("true") Then`. Do not chain comparisons; split the condition, as in `a < b And b < c`.

<a id="if"></a>
## If / Else / End If

The syntax is `If condition Then`, an optional `Else`, and `End If`. They can be nested. `EndIf` is also accepted as the end notation.

```rowly
If Text.IsJapanese(CellValue("A2")) Then
    This.Worksheet.Editor.Cell(D2).Value.Set = "日本語あり"
Else
    This.Worksheet.Editor.Cell(D2).Value.Set = "日本語なし"
End If
```

Main errors: missing `Then` / `End If`, duplicate Else, unmatched end statements, non-Boolean conditions. There is no dedicated `Else If` syntax; nest another If inside the Else.

<a id="for"></a>
## For / To / Step / Next

Syntax: `For name = start To end [Step step]` ... `Next [name]`. The start, end, and Step are Integer values and are evaluated once before the loop begins. The end value is included, Step defaults to 1 when omitted, and a negative Step counts down. If the range is already exceeded at the start, the loop runs 0 times.

```rowly
For row = RowCount() To Integer("2") Step -Integer("1")
    SetCellValueByHeader(row, "備考", "確認済み")
Next row
```

Reassigning the loop variable changes only that iteration's binding and does not change the internal counter that determines the next iteration. See [Scope](#scope) for the per-iteration scope.

Main errors: non-Integer bounds or Step, Step=0, overflow of the internal counter, mismatched name on `Next`, missing `Next`.

<a id="functions"></a>
## Function definition and calls

Syntax: a top-level `Def name(parameter, ...)` ... `End Def`. The end notation `EndDef` is also accepted. A call is `name(argument, ...)`, and arguments are evaluated from left to right. Definitions are collected when the whole source is parsed and can be called from before their position in the source.

```rowly
Def Double(value)
    Return value * Integer("2")
End Def
VAR answer = Double(Integer("10"))
```

Calling a function as a standalone statement discards its return value. A call inside an expression needs a return value. Built-in functions are resolved before user functions of the same name. Standard-namespace predicates are used as expressions that return a Boolean value.

Main errors: unknown function, argument-count mismatch, duplicate definitions, duplicate or reserved parameters, function or class definitions inside a function, a function used as an expression having no return value, call depth exceeded.

<a id="return"></a>
## Return

Syntax: `Return expression` or `Return` with no value. It ends the function or method and returns to the caller, including from inside nested If / For.

```rowly
Def Stop()
    Return
End Def
Stop()
```

Main errors: a Return executed at the top level, using a function or method that ends without a value as an expression. A call with a value-less Return or one that runs to the end can be used as a standalone statement.

<a id="classes"></a>
## Class / Field / Method / New

Syntax: `Class name` ... `End Class`, with `Field name = expression` and `Def method(...)` ... `End Def` inside. `Def` is also used for method definitions. Creation is `New ClassName(arguments...)`, and member operations start from a binding name, written `object.field` / `object.field = expression` / `object.Method(...)`. The end notation `EndClass` is also accepted.

```rowly
Class Box
    Field value = "initial"
    Def Read()
        Return Self.value
    End Def
End Class
CONST box = New Box()
VAR alias = box
alias.value = "updated"
VAR result = box.Read()
```

Assigning an Object creates another reference to the same instance, and field changes are shared. CONST protects the binding but does not freeze the fields. Field default values are evaluated at New time.

Main errors: unknown class, field, or method, member operations on a non-Object, duplicate definitions within the same class, a Field without a default value, ordinary statements inside a Class. Use the binding-based forms above rather than arbitrary member chains.

<a id="self-init"></a>
## Self / Init

`Self` is a non-reassignable binding that points to the target instance inside methods and constructors. Defining `Def Init(...)` makes it be called automatically at New time. Without Init, New takes 0 arguments.

```rowly
Class Label
    Field text = ""
    Def Init(value)
        Self.text = value
    End Def
End Class
VAR label = New Label("完了")
```

Main errors: constructor argument-count mismatch, referencing Self outside a call scope, reassigning Self, unknown field. The result of New is the instance, and the return value of Init is not used as the creation result.

<a id="inheritance"></a>
## Single inheritance / Super

Syntax: `Class Child Extends Parent`. Fields are initialized in the order parent then child, and a child takes precedence for fields and methods of the same name. If the child has no Init, it inherits the parent's Init. If the child defines Init and needs the parent's Init, call `Super.Init(...)` explicitly.

```rowly
Class Base
    Field value = ""
    Def Init(value)
        Self.value = value
    End Def
    Def Read()
        Return Self.value
    End Def
End Class
Class Child Extends Base
    Def Init(value)
        Super.Init(value)
    End Def
    Def Read()
        Return Super.Read()
    End Def
End Class
VAR child = New Child("継承")
VAR result = child.Read()
```

The lookup for `Super.Method(...)` starts from the **parent of the class that defined** the currently running method, and Self keeps pointing to the original instance.

Main errors: missing parent class, circular inheritance, Super outside a method, Super in a class with no parent, target method not found in the parent hierarchy, argument-count mismatch.

<a id="standard-functions"></a>
## Standard functions and namespaces

| Function | Arguments | Meaning |
| --- | --- | --- |
| `Text.Contains(value, needle)` | String×2 | Substring match |
| `Text.StartsWith(value, prefix)` | String×2 | Prefix match |
| `Text.EndsWith(value, suffix)` | String×2 | Suffix match |
| `Text.IsJapanese(value)` | String | Contains at least one character of the covered Japanese ranges |
| `Number.IsInteger(value)` | Any value | Integer, or a String interpretable as an integer |
| `Number.IsDecimal(value)` | Any value | Integer / Decimal, or a String interpretable as a finite number |
| `Boolean.IsValid(value)` | Any value | Boolean, or a String of true / false |

All return a Boolean and do not change the CSV. A non-conforming value for Number / Boolean yields false, and a non-String for Text is a type error.

```rowly
VAR hasName = Text.Contains(CellValue("A2"), "田")
VAR numeric = Number.IsInteger(CellValue("C2"))
VAR validBoolean = Boolean.IsValid("false")
```

Main errors: unknown standard function, argument-count mismatch, non-String for Text. The former global `Contains(...)` / `IsJapanese(...)` and similar are not provided as builtins. See [DSL_STANDARD_LIBRARY.md](DSL_STANDARD_LIBRARY.md) for name resolution and the scope of each check.

<a id="cells"></a>
## Reading A1 cells and writing ranges

Syntax: `CellValue("A2")` (one argument, returns a String) and `This.Worksheet.Editor.Cell(range).Value.Set = expression`. For range you can use `A2`, `A2:B3`, an unquoted `A2 To B3`, or a quoted `"A2:B3"`. The same value is written to every cell in the range, and the whole range is one Undo unit. Changes are made after verifying that every cell exists.

```rowly
VAR previous = CellValue("A2")
This.Worksheet.Editor.Cell(D2 To D3).Value.Set = "確認済み"
```

A1 is a coordinate in the actual CSV including the header. It is not a display row number. Main errors: invalid A1 or range, row number 0, cells outside the existing range, nonexistent cells in a ragged row, writing an Object. A range selection does not automatically create blank rows or cells.

<a id="dimensions"></a>
## Getting row/column counts and dynamic coordinates

| Function | Arguments | Return value and behavior |
| --- | --- | --- |
| `RowCount()` | 0 | Number of actual CSV records including the header (Integer) |
| `ColumnCount()` | 0 | Number of columns in the widest row (Integer) |
| `CellValueAt(row, column)` | 2 | The cell's String |
| `SetCellValueAt(row, column, value)` | 3 | The String after the cell edit |

Pass Integer values of 1 or more for row / column. Every cell up to ColumnCount does not necessarily exist in each row.

```rowly
VAR rows = RowCount()
VAR columns = ColumnCount()
VAR name = CellValueAt(Integer("2"), Integer("1"))
SetCellValueAt(Integer("2"), Integer("4"), name)
```

Main errors: argument-count mismatch, non-Integer or 0-or-less coordinates, cells outside the existing range. Validation of the write target is done in the process layer.

<a id="headers"></a>
## Header-name-based operations

| Function | Arguments | Return value and behavior |
| --- | --- | --- |
| `ColumnIndex(header)` | 1 | 1-based column number (Integer) |
| `CellValueByHeader(row, header)` | 2 | The cell's String |
| `SetCellValueByHeader(row, header, value)` | 3 | The String after the cell edit |

header is a String, searched for an **exact match** in the first row. row is a 1-based Integer that includes the header.

```rowly
VAR column = ColumnIndex("状態")
VAR status = CellValueByHeader(Integer("2"), "状態")
SetCellValueByHeader(Integer("2"), "備考", status)
```

Main errors: missing or duplicate header, non-String header, non-Integer or 0-or-less row, missing cell in a ragged row, argument-count mismatch. Reads refer to the edited CSV contents at that point.

<a id="column-checks"></a>
## Column existence, title, and value checks

The selector is a fixed 1-based column number or a quoted header name. Do not pass dynamic variables or expressions as the selector.

| Syntax | Meaning |
| --- | --- |
| `If This.Worksheet.Column(selector).Exists Then` | Column existence condition |
| `If This.Worksheet.Column(selector).Title = expression Then` | String comparison of the column title |
| `This.Worksheet.Column(selector).Type = String` | Non-destructive check of the column values excluding the first row |
| `This.Worksheet.Column(selector).Check.Japanese` | Report of values that contain and do not contain Japanese characters |

The Type can be `String` / `Integer` / `Decimal` / `Boolean`. This DSL statement validates data; it neither converts values nor persists Viewer settings. The result is recorded in the execution report.

```rowly
If This.Worksheet.Column("得点").Exists Then
    This.Worksheet.Column("得点").Type = Integer
End If
If This.Worksheet.Column(1).Title = "名前" Then
    This.Worksheet.Column(1).Check.Japanese
End If
```

Main errors: invalid selector format or 0, duplicate headers, checking a nonexistent column, unknown Type, non-String in a title comparison. Value type violations and Japanese mismatches themselves are treated as report results.

<a id="transactions"></a>
## Transaction operations

Syntax: `BeginTransaction()` / `CommitTransaction()` / `RollbackTransaction()` as standalone statements (0 arguments each). Committing CSV edits made after the start makes them one Undo unit, and rollback restores in reverse order without adding history.

```rowly
BeginTransaction()
SetCellValueByHeader(Integer("2"), "状態", "進行中")
SetCellValueByHeader(Integer("2"), "備考", "更新")
CommitTransaction()
BeginTransaction()
This.Worksheet.Editor.Cell(D3).Value.Set = "一時変更"
RollbackTransaction()
```

Main errors: with arguments, nested begin, commit / rollback without an active transaction. While a transaction is active, the process side's Undo / Redo / Save / SaveAs are prohibited.

There is no mechanism that automatically rolls back a transaction on a DSL execution error. The caller should check the transaction state and, if needed, restore with the process's `rollback_transaction()`. Likewise, an execution error alone does not roll back ordinary edits that succeeded before it.

<a id="validation-rules"></a>
## Declaring validation rules

`SET` can be used only on a column's `.Validation.AllowedValues` or `.Validation.Expression`. The column selector is the 1-based number of an existing column or a unique header name. AllowedValues is a list of string literals, and Expression is a Boolean expression that includes the candidate value `Value` in each comparison and combines only string literals. Comparisons, `Not`, `And`, and `Or` can be used. Function calls, other variables, cell references, and so on cannot be used.

```rowly
SET This.Worksheet.Editor.Column("状態").Validation.AllowedValues = [
    "未着手",
    "進行中",
    "完了"
]

SET This.Worksheet.Editor.Column("状態").Validation.Expression =
    Value = "未着手" OR Value = "進行中" OR Value = "完了"
```

At DSL execution time, the existence and uniqueness of the column are checked, and the setting declarations are returned in source order through `ExecutionReport.validation_rules()` and the `ValidationRuleSet` event. `ValidationRule::matches(candidate)` can evaluate both AllowedValues and Expression. This declaration processing itself does not change the CSV. ProjectSession can save and restore rules as init DSL with a source ID and a unique header attached. The validation engine for saving and editing is applied by the process layer.

<a id="calculation-bindings"></a>
## Declaring Calculation Bindings

A Calculation Binding takes CSV cells as input and assigns a display calculation result to another cell. The expression and result are not written into the CSV body. The target can be a single cell or a rectangular range. A range expression is replicated to each output cell based on the top-left cell, and the cell references in the expression are shifted by the same amount in the row and column directions.

```rowly
SET This.Worksheet.Editor.Cell("D2").Calculation.Expression =
    CellValue("B2") * CellValue("C2")
SET This.Worksheet.Editor.Cell("D2").Calculation.Trigger = DependencyChange
```

```rowly
SET This.Worksheet.Editor.Range("D2:D3").Calculation.Expression =
    CellValue("B2") * CellValue("C2")
SET This.Worksheet.Editor.Range("D2:D3").Calculation.Trigger = DependencyChange
```

The range declaration above assigns `B2*C2` to D2 and `B3*C3` to D3. For a table with more rows, aligning the end of the range with the table's last row expands the same rule down to the last row. This example matches the CSV at the top (two data rows). The target range must exist in the current CSV. If a reference cell after relative shifting does not exist, that target's calculation result is in an error state.

`Calculation.Expression` accepts numeric literals, `CellValue("A1")`, `Integer("12")`, `Decimal("1.5")`, `String("text")`, arithmetic operations, `Abs`, `Min`, `Max`, `Round`, `Floor`, `Ceil`, `Mod`, `Len`, `Concat`, `Left`, `Right`, `Mid`, `Trim`, `Upper`, `Lower`, `Date`, `Year`, `Month`, and `Day`. Conditions are written with `If(condition, true-value, false-value)`, `And`, `Or`, `Not`, the comparison functions `Equals`, `Less`, etc., and `Boolean("true")` (see the section on conditions, comparison, and logic in `CALCULATION_LIBRARY.md`). Aggregation passes a range to `Sum`, `Count`, `CountA`, `Average`, `Min`, or `Max`, as in `Sum(CellRange("B2:B9"))` (see the section on aggregate functions in `CALCULATION_LIBRARY.md`). Conditional aggregation uses `SumIf(CellRange("A2:A9"), ">", Integer("5"), CellRange("B2:B9"))` and `CountIf(CellRange("A2:A9"), "=", String("a"))`; the comparison symbols are `=`, `<>`, `<`, `<=`, `>`, `>=`, and the sum-target range can be omitted (see "Rules for SUMIF and COUNTIF" in `CALCULATION_LIBRARY.md`). An exact-match lookup is `Lookup(CellRange("A2:A9"), "=", CellValue("D2"), CellRange("B2:B9"))`; if there is no match it is a LookupNotFound error, and if there are several it is a LookupDuplicate error ("Rules for Lookup"). Dates are Text in ISO 8601 `YYYY-MM-DD`, and other formats are errors rather than being interpreted implicitly. String functions work per character (Unicode scalar value), the start position of `Mid` is 1-based, and invalid positions or character counts are errors. See `CALCULATION_LIBRARY.md` for details. `Round` (rounds half away from zero), `Floor`, and `Ceil` take one argument and return an Integer value, and if the result is outside the Integer range it is an overflow error. `Mod(a, b)` returns a remainder with the same sign as the divisor, and if `b` is 0 it is a division-by-zero error. Ordinary functions, variables, object references, and file operations are not accepted. Adding `$` as in `CellValue("$A$1")` fixes that axis when the range declaration is filled (see `CALCULATION_REFERENCES.md` for details). `Calculation.Trigger` specifies `DependencyChange` or `Manual`. If only the expression is declared, it is `DependencyChange`.

To register with the engine from DSL source, call the Rust API `run_with_calculation_engine(source, document, engine)`. This API registers the Binding but does not recalculate immediately after registration. If an initial result is needed, call `engine.recalculate_all(document)`. `DependencyChange` is re-evaluated when the changed cells after an edit are passed to `recalculate_for_changes`, and `Manual` stays stale until an explicit recalculation.

In a Project, cell / range declarations that the user writes by hand can be written in `data/scripts/rowlydsl/init/user.rly`. For example, `SET This.Project.Source("sales").Worksheet.Editor.Range("D2:D10").Calculation.Expression = CellValue("B2") * CellValue("C2")` assigns the expression to the specified range of the `sales` source. The GUI saves its own changes to `generated.rly` and does not overwrite `user.rly`.

ProjectSession restores the CSV and Bindings from the project settings with `open_source_with_calculations(source_id)` and evaluates through to the initial result. In the GUI, open a `.rwprj` or `.rowlyx` from the path field and switch the file source in the source field. In the Calculation field of the Table Editor, specify the expression and trigger of the selected cell or selected range, then register with Apply, update results with Recalculate, and delete the rule with Remove. A range expression is based on the expression of the top-left cell, and its references are shifted relatively to each output cell. Dependency cells are shown in the Calculation field. The Formulas menu can also show the editor, apply, recalculate, and delete. The keyboard operations are Ctrl+Enter to register, F9 to recalculate, Ctrl+Shift+K to unbind, and Ctrl+Shift+F to show the editor. The GUI command IDs are `calculation.bind`, `calculation.unbind`, `calculation.recalculate`, and `calculation.show`. The Viewer shows the derived result and the stale/error state, and the Text Editor shows the raw text of the canonical CSV. Save saves the source CSV first and then saves the Bindings to `generated.rly`. Even if saving the Bindings fails, the CSV saved first is not reverted. This save does not rewrite `user.rly`. Opening a bare CSV does not go through ProjectSession, so no sidecar is created and Bindings cannot be saved.

To copy CSV values, select a cell or range in the Table Editor and press Ctrl+C. Rowly copies the CSV values of the selection to the clipboard in TSV format, and applies quoting rules to cell values that contain tabs, line breaks, or quotes. Even when you copy a cell with a Calculation Binding, Rowly copies the raw CSV value.

To paste CSV values, select the top-left cell of the destination in the Table Editor and press Ctrl+V. Rowly validates the paste range and all values, and updates the existing CSV cells in one batch only on success. If the paste range exceeds the CSV's row or column count, or violates a validation rule, Rowly changes neither the CSV values nor the Undo/Redo history. Pasting a blank into a missing trailing cell of a short row does not extend that row. The whole paste can be undone with a single Undo.

Rowly's ordinary Copy/Paste handles only CSV values and does not duplicate Calculation Bindings. Rowly does not yet provide a dedicated operation to duplicate a Binding to another cell.

<a id="limits"></a>
## Values writable to CSV and main limits

The values that can be written to a cell are String / Integer / Decimal / Boolean. A String is stored as is, and a typed value is converted to a string to become the storage target. An Object cannot be written. Types inside the DSL are not persistent types of the CSV.

```rowly
This.Worksheet.Editor.Cell(D2).Value.Set = Boolean("true")
```

The maximum simultaneous call depth of functions, methods, and Init is 64. Exceeding it is `CallDepthExceeded`. There is currently no dedicated limit on the total number of For iterations or on the DSL's total execution time, and the Luau sandbox limits are not treated as applied to the DSL.

Syntax errors are reported as a ParseError with a line number, and execution errors as an ExecutionError carrying a cause such as variable, type, call, or CSV/process. On normal completion, variables, Object fields, and operation/check events are returned in the ExecutionReport. CSV edits are recorded in the process history, and saving is an explicit operation by the caller.

<a id="unsupported"></a>
## Boundary between current syntax and future specification

The execution examples in this document use the current parser/runtime format. General `SET target = value`, `CHECK ... IS ...`, `WITH`, `FOR EACH`, `WHERE`, and `SAVE`, other than validation rules, are not supported. Write standard functions, cells, columns, and transactions using the corresponding syntax in this document.

Where to cross-check against the implementation: [parser](../../src/rowly_dsl/parser.rs), [runtime](../../src/rowly_dsl/runtime.rs), [AST](../../src/rowly_dsl/ast.rs). `tests/dsl_reference_examples.rs` parses and runs the independent minimal examples in this document on the common CSV and confirms consistency with the implementation.
