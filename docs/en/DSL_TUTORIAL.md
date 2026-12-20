# Rowly DSL Tutorial

This is the canonical Japanese tutorial for people using Rowly DSL for the first time; this is its English translation. You read it from the top while running short CSV operations. For exact syntax, see the [Grammar Reference](DSL_REFERENCE.md); for details on variables, see [DSL_BINDINGS](DSL_BINDINGS.md); and for details on standard functions, see [DSL_STANDARD_LIBRARY](DSL_STANDARD_LIBRARY.md).

<a id="tutorial-getting-started"></a>
## Before you start

Save the following CSV as `lesson.csv` and open it in Rowly. The CSV is the canonical source of the data. DSL variables and classes exist only during execution, and no separate database or sidecar is created.

```csv
名前,状態,得点,備考
田中,未着手,10,
佐藤,進行中,25,
Alice,完了,20,
```

The code blocks use currently implemented syntax. If the GUI has no DSL input field, pass the code to the DSL execution entry point provided by the project, such as the Rust API `rowly_dsl::run(source, &mut document)`. Saving the CSV is a separate, explicit operation from running the DSL.

<a id="tutorial-read-cell"></a>
## 1. Reading a cell

`CellValue("A2")` reads a String from the actual CSV using A1 coordinates. A1 row numbers include the header row.

```rowly
VAR name = CellValue("A2")
```

In the execution report, `name` is `田中`. An empty cell is also read as an empty String.

See [Cell operations](DSL_REFERENCE.md#cells) for details.

<a id="tutorial-write-cell"></a>
## 2. Rewriting a cell

`SetCellValueAt` takes a 1-based row and column. Range edits can be written with `This.Worksheet.Editor.Cell(...).Value.Set`.

```rowly
SetCellValueAt(Integer("2"), Integer("4"), "確認")
This.Worksheet.Editor.Cell(D3).Value.Set = "確認"
```

Writes are recorded in the process's edit history. To save, explicitly run Rowly's Save operation after the DSL runs.

<a id="tutorial-bindings"></a>
## 3. Using VAR / CONST

`VAR` can be reassigned, and `CONST` prohibits reassigning the name. Use explicit conversions when doing numeric calculations.

```rowly
VAR score = Integer(CellValue("C2"))
CONST bonus = Integer("5")
score = score + bonus
```

`LET` / `DIM` are not used. Redeclaring in the same scope, assigning to an undeclared name, and assigning to a CONST are errors.

<a id="tutorial-conditions"></a>
## 4. Branching on conditions

Branch with `If ... Then`, `Else`, and `End If`. Standard functions that return a Boolean can be used directly as conditions.

```rowly
If Text.IsJapanese(CellValue("A2")) Then
    This.Worksheet.Editor.Cell(D2).Value.Set = "日本語あり"
Else
    This.Worksheet.Editor.Cell(D2).Value.Set = "日本語なし"
End If
```

`And` / `Or` are short-circuit evaluated, and `Not` binds most tightly. A condition that is not a Boolean is an execution error.

<a id="tutorial-for-loop"></a>
## 5. Processing every row with For

`For` is an integer loop that includes the end value. To process the data rows excluding the header, start from row 2.

A dynamic name such as `Drow` cannot be written in a cell reference. Use `SetCellValueAt` for dynamic coordinates.

```rowly
For row = Integer("2") To RowCount()
    SetCellValueAt(row, Integer("4"), "確認")
Next row
```

The loop variable and declarations inside the loop are placed in a per-iteration scope. See [For / Next](DSL_REFERENCE.md#for) for details.

<a id="tutorial-headers"></a>
## 6. Working with columns by header name

When column numbers might change, use header names. A header must match the first row exactly, and duplicates are an error.

```rowly
VAR status = CellValueByHeader(Integer("2"), "状態")
SetCellValueByHeader(Integer("2"), "備考", status)
VAR scoreColumn = ColumnIndex("得点")
```

The return value of `ColumnIndex` is 1-based. Because you read and write by column name, scripts are easier to keep working even if the column order changes.

<a id="tutorial-standard-functions"></a>
## 7. Checking values with standard functions

Standard functions live in the `Text`, `Number`, and `Boolean` namespaces. They only perform checks and do not convert CSV values.

```rowly
VAR hasJapanese = Text.IsJapanese(CellValue("A2"))
VAR isScore = Number.IsInteger(CellValueByHeader(Integer("2"), "得点"))
VAR isState = Text.Contains(CellValueByHeader(Integer("2"), "状態"), "未")
```

Text functions require a String. For Number / Boolean functions, a non-conforming value yields false. See also [Standard functions](DSL_REFERENCE.md#standard-functions).

<a id="tutorial-functions"></a>
## 8. Writing functions

Group processing with `Def` and return a value with `Return`. Parameters are mutable local bindings for each call.

```rowly
Def AddBonus(value)
    Return value + Integer("5")
End Def
VAR result = AddBonus(Integer(CellValue("C2")))
```

Variables inside a function are discarded when the call ends. A function used in an expression must Return a value.

<a id="tutorial-transactions"></a>
## 9. Batch editing with a transaction

To combine multiple edits into a single Undo unit, explicitly begin and commit a transaction.

```rowly
BeginTransaction()
SetCellValueByHeader(Integer("2"), "状態", "進行中")
SetCellValueByHeader(Integer("2"), "備考", "確認待ち")
CommitTransaction()
```

To cancel midway, use `RollbackTransaction()`. Nesting transactions, and committing or rolling back a transaction that is not active, are errors. Whether Save and Undo are allowed follows the rules of the process layer.

<a id="tutorial-classes"></a>
## 10. Organizing logic with classes and methods

A class groups values and processing used during execution. `Self` is the current instance.

```rowly
Class Label
    Field text = ""
    Def Init(value)
        Self.text = value
    End Def
    Def Write(row)
        SetCellValueByHeader(row, "備考", Self.text)
    End Def
End Class
VAR label = New Label("確認済み")
label.Write(Integer("2"))
```

Even with `CONST label`, only reassigning the binding is prohibited, and fields can still be updated. See [Class / Field / Method](DSL_REFERENCE.md#classes) for class details.

<a id="tutorial-example"></a>
## 11. Completing a practical example

Finally, write a status and a note into rows whose score is 10 or more. It does not depend on column numbers and combines a transaction with a function.

```rowly
Def Mark(row)
    VAR score = Integer(CellValueByHeader(row, "得点"))
    If score >= Integer("10") Then
        SetCellValueByHeader(row, "状態", "確認済み")
        SetCellValueByHeader(row, "備考", "自動判定")
    End If
End Def

BeginTransaction()
For row = Integer("2") To RowCount()
    Mark(row)
Next row
CommitTransaction()
```

After running it, check the table and, if needed, save to the CSV with Rowly's Save. The DSL does not replace the canonical CSV; it creates changes and history through the process's edit API. For detailed error conditions and limitations, go back to the [Grammar Reference](DSL_REFERENCE.md).

<a id="tutorial-troubleshooting"></a>
## When an error occurs

First check the error's line number and the syntax. The header in `CellValueByHeader` must match exactly, coordinates are 1-based, and arguments to `Text` functions are Strings. For syntax, see the [Grammar Reference](DSL_REFERENCE.md); for the behavior of declarations and scope, see [DSL_BINDINGS](DSL_BINDINGS.md).

A DSL execution error does not automatically roll back ordinary edits that succeeded before it. For processing that you want to be able to undo safely as a whole, use a transaction, check the state on the calling side, and roll back.
